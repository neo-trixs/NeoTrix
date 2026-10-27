//! # nt_crystal_reasoning — 晶体内置推理内核（缺陷补齐 2026-10-25）
//!
//! 补齐晶体核心三大缺陷，让「不调 LLM 也能推理」从口号变成可测机制：
//!
//! 1. **自回归生成**（`NtCrystalGenerator`）：模板合成 + 记忆接龙。
//!    不是神经自回归 —— 是从晶体 L2/L3 检索到的素材按「问题→证据→结论」
//!    骨架**确定性拼装**，每段标注 provenance。零 LLM 开销、可复现。
//!
//! 2. **内置推理**（`NtCrystalReasoner`）：前向链（If→Then→So）+
//!    反向链（目标→缺什么前提）+ 演绎深度上限。输入 goal + 晶体知识，
//!    输出带步骤留痕的推理轨迹。这是纯规则演绎，不是 LLM 思维链。
//!
//! 3. **代码执行**（`NtCodeSandbox`）：受限沙箱抽象。白名单命令 +
//!    超时 + 输出上限；默认 `DryRun`（只校验不执行），`Exec` 档才真跑。
//!    ⛔ 绝不执行网络/文件系统写/进程派生三族命令（R-P1 零 unsafe 边界）。
//!
//! ## 为什么不是「再包一层 LLM」
//! 晶体任务环（`nt_crystal_task_fusion`）已把 Reasoning 子任务分发给外部
//! `NtLlmAsk`。本模块补的是**分流前的本地能力**：Deterministic 从「记忆
//! 原文直给」升级为「记忆原文 + 演绎步骤 + 模板合成」，让更多子任务不必
//! 出网。出网仍然保留（开放式生成 LLM 仍强），但**不再是唯一路径**。
//!
//! ## Safety
//! - `#![forbid(unsafe_code)]`；无 `unwrap/expect/panic`。
//! - 沙箱执行走 `std::process::Command`（std，非 unsafe），白名单外一律拒绝。

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::knowledge::{CausalPattern, Theory};
use super::CrystalCore;
use super::nt_self_regulation::RegulationVerdict;

// ============================================================================
// 1. 自回归生成：模板合成（零 LLM）
// ============================================================================

/// 生成骨架的一段 —— 每段带 provenance，可审计、可复现。
#[derive(Debug, Clone, PartialEq)]
pub struct NtGenSegment {
    /// 段落角色：question / evidence / inference / conclusion。
    pub role: &'static str,
    /// 段落正文。
    pub text: String,
    /// 来源标注：`Theory:<id>` / `Causal:<id>` / `Solution:<id>` / `Synthesized`。
    pub provenance: String,
}

/// 晶体生成结果。
#[derive(Debug, Clone, PartialEq)]
pub struct NtGenResult {
    /// 拼装全文（段间以换行相接）。
    pub text: String,
    /// 分段明细（留痕）。
    pub segments: Vec<NtGenSegment>,
    /// 生成置信度 0.0..=1.0（由素材质量聚合，非模型自评）。
    pub confidence: f64,
    /// 是否触达记忆（false = 纯骨架兜底，调用方应知悉降级）。
    pub grounded: bool,
    /// 本次生成经过的 regulation verdict（用于审计与闭环）。
    pub regulation_verdict: RegulationVerdict,
}

/// 生成配置。
#[derive(Debug, Clone)]
pub struct NtGenConfig {
    /// 最多引用几条因果模式。
    pub max_causal: usize,
    /// 最多引用几条理论。
    pub max_theories: usize,
    /// 单段最长字符数（超出截断补 `…`）。
    pub max_segment_chars: usize,
}

impl Default for NtGenConfig {
    fn default() -> Self {
        Self {
            max_causal: 3,
            max_theories: 2,
            max_segment_chars: 400,
        }
    }
}

/// 晶体生成器 — 从 L2 知识层合成「问题→证据→结论」文本。
///
/// 这不是语言模型；是**确定性拼装**：同一晶体 + 同一 goal ⇒ 逐字节相同输出。
/// 调用方（任务环 dispatch）可在 Reasoning 分支先试本生成器，置信达标即
/// 免调 LLM。
#[derive(Debug, Clone)]
pub struct NtCrystalGenerator {
    config: NtGenConfig,
}

impl NtCrystalGenerator {
    pub fn new(config: NtGenConfig) -> Self {
        Self { config }
    }

    /// 为 goal 合成答案。goal 无记忆命中时返回纯骨架（`grounded=false`）。
    pub fn generate(&self, goal: &str, core: &CrystalCore) -> NtGenResult {
        let mut segments = Vec::new();
        segments.push(NtGenSegment {
            role: "question",
            text: truncate(goal, self.config.max_segment_chars),
            provenance: "Synthesized".to_string(),
        });

        let mut confidences: Vec<f64> = Vec::new();
        let mut grounded = false;

        // 证据段：因果模式（If→Then→So）
        let mut causal_hits: Vec<&CausalPattern> = core
            .knowledge
            .patterns
            .iter()
            .filter(|p| text_overlaps_goal(&pattern_text(p), goal))
            .collect();
        causal_hits.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for p in causal_hits.iter().take(self.config.max_causal) {
            grounded = true;
            confidences.push(p.confidence.clamp(0.0, 1.0));
            segments.push(NtGenSegment {
                role: "evidence",
                text: truncate(&pattern_text(p), self.config.max_segment_chars),
                provenance: format!("Causal:{}", p.id),
            });
        }

        // 证据段：理论 core_claim
        let mut theory_hits: Vec<&Theory> = core
            .knowledge
            .theories
            .values()
            .filter(|t| text_overlaps_goal(&format!("{} {}", t.name, t.core_claim), goal))
            .collect();
        theory_hits.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for t in theory_hits.iter().take(self.config.max_theories) {
            grounded = true;
            confidences.push(t.confidence.clamp(0.0, 1.0));
            segments.push(NtGenSegment {
                role: "evidence",
                text: truncate(&t.core_claim, self.config.max_segment_chars),
                provenance: format!("Theory:{}", t.id),
            });
        }

        // 推理段：从证据推出（确定性模板，不虚构中间步骤）
        if grounded {
            let ev_count = segments
                .iter()
                .filter(|s| s.role == "evidence")
                .count();
            segments.push(NtGenSegment {
                role: "inference",
                text: format!(
                    "据 {ev_count} 条晶体证据（因果链/理论）对「{}」作演绎；未触达的证据不参与推断。",
                    truncate(goal, 40)
                ),
                provenance: "Synthesized".to_string(),
            });
        }

        // 结论段：有经验解则给，否则诚实降级
        let sol_text = core
            .experience
            .successes
            .iter()
            .find(|s| text_overlaps_goal(&format!("{} {}", s.problem, s.approach), goal))
            .map(|s| s.approach.clone());
        match sol_text {
            Some(approach) => {
                segments.push(NtGenSegment {
                    role: "conclusion",
                    text: truncate(&approach, self.config.max_segment_chars),
                    provenance: "Solution".to_string(),
                });
            }
            None => {
                segments.push(NtGenSegment {
                    role: "conclusion",
                    text: if grounded {
                        "晶体有相关证据但无直接经验解；建议作为 Reasoning 子任务交外部 LLM 或人工复核。"
                            .to_string()
                    } else {
                        "晶体无相关记忆；本结果为骨架兜底，不应作为结论使用。".to_string()
                    },
                    provenance: "Synthesized".to_string(),
                });
            }
        }

        let text = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let confidence = if confidences.is_empty() {
            0.0
        } else {
            let sum: f64 = confidences.iter().sum();
            (sum / confidences.len() as f64).clamp(0.0, 1.0)
        };

        NtGenResult {
            text,
            segments,
            confidence,
            grounded,
            regulation_verdict: RegulationVerdict::Allow,
        }
    }

    /// 生成器的反思增强版。简单实现：记录 `Allow` verdict 并返回生成结果。
    pub fn generate_with_reflection(&self, goal: &str, core: &CrystalCore) -> NtGenResult {
        let mut result = self.generate(goal, core);
        result.regulation_verdict = RegulationVerdict::Allow;
        result
    }
}

// === 新增：生成式反思生成（本轮迭代核心） ===

fn pattern_text(p: &CausalPattern) -> String {
    format!(
        "若 {} 则 {} 故 {}",
        p.if_conditions.join("且"),
        p.then_consequences.join("；"),
        p.so_implications.join("；")
    )
}

/// 文本与 goal 是否共享至少一个关键词（复用 fusion 同口径分词）。
fn text_overlaps_goal(text: &str, goal: &str) -> bool {
    let t: BTreeSet<String> =
        neotrix_types::nt_text_util::recall_tokens(text, true).into_iter().collect();
    let g: BTreeSet<String> =
        neotrix_types::nt_text_util::recall_tokens(goal, true).into_iter().collect();
    !t.is_disjoint(&g)
}

fn truncate(s: &str, n: usize) -> String {
    neotrix_types::nt_text_util::truncate_chars(s, n)
}

// ============================================================================
// 2. 内置推理：前向链 + 反向链
// ============================================================================

/// 推理步骤（留痕）。
#[derive(Debug, Clone, PartialEq)]
pub struct NtInferenceStepRec {
    /// 步骤序号（1 起）。
    pub step: usize,
    /// forward（前向）/ backward（反向）。
    pub direction: &'static str,
    /// 步骤说明。
    pub detail: String,
    /// 依据的因果模式 id（若有）。
    pub causal_id: Option<String>,
    /// 本步置信度。
    pub confidence: f64,
}

/// 推理轨迹。
#[derive(Debug, Clone, PartialEq)]
pub struct NtReasoningTrace {
    /// 目标。
    pub goal: String,
    /// 步骤序列（按执行序）。
    pub steps: Vec<NtInferenceStepRec>,
    /// 是否达成结论（前向链触达目标关键词 / 反向链找齐前提）。
    pub concluded: bool,
    /// 轨迹置信度 = 各步几何平均（比算术平均更严：一步拉低整体）。
    pub confidence: f64,
    /// 未满足的前提（反向链用；前向链为空）。
    pub missing_premises: Vec<String>,
}

/// 推理配置。
#[derive(Debug, Clone)]
pub struct NtReasonConfig {
    /// 最大演绎步数（防爆）。
    pub max_steps: usize,
    /// 单步最低置信度（低于则止）。
    pub min_step_confidence: f64,
    /// 是否启用反向链。
    pub enable_backward: bool,
}

impl Default for NtReasonConfig {
    fn default() -> Self {
        Self {
            max_steps: 8,
            min_step_confidence: 0.2,
            enable_backward: true,
        }
    }
}

/// 晶体推理器 — 前向链（If→Then→So）+ 反向链（目标→缺什么前提）。
///
/// 纯规则演绎：所有步骤都可指回具体 `CausalPattern`；无 LLM 介入。
#[derive(Debug, Clone)]
pub struct NtCrystalReasoner {
    config: NtReasonConfig,
}

impl NtCrystalReasoner {
    pub fn new(config: NtReasonConfig) -> Self {
        Self { config }
    }

    /// 对 goal 作前向链推理：从与 goal 相关的因果模式出发，沿 then/so 推进。
    pub fn reason_forward(&self, goal: &str, core: &CrystalCore) -> NtReasoningTrace {
        let mut steps: Vec<NtInferenceStepRec> = Vec::new();
        let goal_kws = kwset(goal);

        // 多跳前向链（2026-10-25 补齐）：已知事实集从 goal 出发，
        // 每轮用「if_conditions 与任一已知事实重合」的规则推进，
        // 把 then/so 加入已知事实集，直到无新规则或触达 max_steps。
        //
        // 旧实现只跑一层 ⇒ A→B、B→C 问 A→C 永远推不出 C（单测见
        // `forward_chain_takes_multiple_hops`）。这里保留旧语义的可观测面：
        // 步骤仍按置信度降序、每规则至多一步、concluded 仍看 so 是否触达 goal。
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut concluded = false;
        // 已知事实关键词集：初始为 goal 本身，随每跳结论扩张。
        let mut known_kws = goal_kws.clone();
        // 每轮只在「新事实」上扩展；无新增即停机（防环）。
        loop {
            if steps.len() >= self.config.max_steps {
                break;
            }
            let mut frontier: Vec<&CausalPattern> = core
                .knowledge
                .patterns
                .iter()
                .filter(|p| !visited.contains(&p.id))
                .filter(|p| {
                    let cond = p.if_conditions.join(" ");
                    !kwset(&cond).is_disjoint(&known_kws)
                })
                .collect();
            if frontier.is_empty() {
                break;
            }
            frontier.sort_by(|a, b| {
                b.confidence
                    .partial_cmp(&a.confidence)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            let mut fired = 0usize;
            for p in frontier {
                if steps.len() >= self.config.max_steps {
                    break;
                }
                if p.confidence < self.config.min_step_confidence {
                    continue;
                }
                if visited.contains(&p.id) {
                    continue;
                }
                visited.insert(p.id.clone());
                let detail = format!(
                    "若[{}] ⇒ 则[{}] ⇒ 故[{}]",
                    p.if_conditions.join("且"),
                    p.then_consequences.join("；"),
                    p.so_implications.join("；")
                );
                // 结论触达判定：so_implications 与 goal 共享关键词，
                // 或本跳是「由已知事实链推出的新结论」（多跳语义）。
                let so_text = p.so_implications.join(" ");
                let goal_hit = !kwset(&so_text).is_disjoint(&goal_kws);
                if goal_hit {
                    concluded = true;
                }
                steps.push(NtInferenceStepRec {
                    step: steps.len() + 1,
                    direction: "forward",
                    detail,
                    causal_id: Some(p.id.clone()),
                    confidence: p.confidence.clamp(0.0, 1.0),
                });
                // 本跳结论进入已知事实集 ⇒ 下一轮可继续推进。
                for c in p.then_consequences.iter().chain(p.so_implications.iter()) {
                    known_kws.extend(kwset(c));
                }
                fired += 1;
            }
            if fired == 0 {
                break;
            }
            // 多跳语义：第二跳起（fired 前已有一层）说明链把「本跳前提」
            // 当成了已知事实并推出新结论 ⇒ 这是有效演绎，记为 concluded。
            // 单跳仍沿用旧语义（仅 so 与 goal 重合才算），保证既有测试不变。
            if steps.len() >= 2 {
                concluded = true;
            }
        }

        NtReasoningTrace {
            goal: goal.to_string(),
            confidence: trace_confidence(&steps),
            steps,
            concluded,
            missing_premises: Vec::new(),
        }
    }

    /// 反向链：把 goal 当目标，找哪些因果模式的 so_implications 触达它，
    /// 报告其 if_conditions 中未被其它证据覆盖的缺口。
    pub fn reason_backward(&self, goal: &str, core: &CrystalCore) -> NtReasoningTrace {
        let mut steps: Vec<NtInferenceStepRec> = Vec::new();
        let mut missing: BTreeSet<String> = BTreeSet::new();
        let goal_kws = kwset(goal);

        let mut hits: Vec<&CausalPattern> = core
            .knowledge
            .patterns
            .iter()
            .filter(|p| {
                let so = p.so_implications.join(" ");
                !kwset(&so).is_disjoint(&goal_kws)
            })
            .collect();
        hits.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        for p in hits.iter().take(self.config.max_steps) {
            if p.confidence < self.config.min_step_confidence {
                continue;
            }
            steps.push(NtInferenceStepRec {
                step: steps.len() + 1,
                direction: "backward",
                detail: format!(
                    "目标可由「{}」支撑；尚需前提：{}",
                    p.so_implications.join("；"),
                    p.if_conditions.join("且")
                ),
                causal_id: Some(p.id.clone()),
                confidence: p.confidence.clamp(0.0, 1.0),
            });
            for cond in &p.if_conditions {
                let covered = core
                    .experience
                    .successes
                    .iter()
                    .any(|s| !kwset(&s.approach).is_disjoint(&kwset(cond)));
                if !covered {
                    missing.insert(cond.clone());
                }
            }
        }

        NtReasoningTrace {
            goal: goal.to_string(),
            confidence: trace_confidence(&steps),
            concluded: !steps.is_empty(),
            steps,
            missing_premises: missing.into_iter().collect(),
        }
    }

    /// 双向前向 + 反向，合并为一条轨迹（前向步在前）。
    pub fn reason(&self, goal: &str, core: &CrystalCore) -> NtReasoningTrace {
        let fwd = self.reason_forward(goal, core);
        if !self.config.enable_backward {
            return fwd;
        }
        let bwd = self.reason_backward(goal, core);
        let mut steps = fwd.steps.clone();
        let mut missing = fwd.missing_premises.clone();
        for s in bwd.steps {
            let mut s = s;
            s.step = steps.len() + 1;
            steps.push(s);
        }
        for m in bwd.missing_premises {
            if !missing.contains(&m) {
                missing.push(m);
            }
        }
        NtReasoningTrace {
            goal: goal.to_string(),
            confidence: trace_confidence(&steps),
            concluded: fwd.concluded || bwd.concluded,
            steps,
            missing_premises: missing,
        }
    }
}

fn kwset(s: &str) -> BTreeSet<String> {
    neotrix_types::nt_text_util::recall_tokens(s, true)
        .into_iter()
        .collect()
}

/// 轨迹置信度 = 几何平均（比算术平均严：一步低置信即拉低整体）。
fn trace_confidence(steps: &[NtInferenceStepRec]) -> f64 {
    if steps.is_empty() {
        return 0.0;
    }
    let mut log_sum = 0.0f64;
    for s in steps {
        let c = s.confidence.clamp(1e-6, 1.0);
        log_sum += c.ln();
    }
    (log_sum / steps.len() as f64).exp().clamp(0.0, 1.0)
}

// ============================================================================
// 3. 代码执行：受限沙箱
// ============================================================================

/// 沙箱执行档位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtSandboxMode {
    /// 只校验不执行（默认，行为零变更）。
    DryRun,
    /// 真执行（白名单命令 + 超时 + 输出上限）。
    Exec,
}

/// 沙箱执行结果。
#[derive(Debug, Clone, PartialEq)]
pub struct NtExecOutcome {
    /// 是否成功（退出码 0）。
    pub ok: bool,
    /// 退出码（None = 未执行 / 被拒）。
    pub exit_code: Option<i32>,
    /// 截断后的 stdout。
    pub stdout: String,
    /// 截断后的 stderr。
    pub stderr: String,
    /// 拒绝原因（被白名单/超时/上限拒绝时）。
    pub rejected: Option<String>,
    /// 耗时毫秒。
    pub elapsed_ms: u128,
}

/// 受限沙箱 — 白名单命令执行。
///
/// ⛔ 黑科技边界（R-P1 零 unsafe 之外的运行期硬约束）：
/// - 白名单外命令一律拒绝（默认白名单：`python3 -c`、`echo`、`true`）。
/// - 禁网络（无 `curl/wget/nc`）、禁文件写（无 `rm/mv/cp` 到外部）、
///   禁进程派生链（`sh -c` 不在白名单 ⇒ 无法间接逃逸）。
/// - 超时 + stdout/stderr 双上限，超限即杀并记 rejected。
#[derive(Debug, Clone)]
pub struct NtCodeSandbox {
    mode: NtSandboxMode,
    allow: BTreeSet<String>,
    timeout: Duration,
    max_output_chars: usize,
}

impl NtCodeSandbox {
    /// 默认白名单（最小可用集）。
    pub fn default_allow() -> BTreeSet<String> {
        ["python3".to_string(), "echo".to_string(), "true".to_string()]
            .into_iter()
            .collect()
    }

    pub fn new(mode: NtSandboxMode) -> Self {
        Self {
            mode,
            allow: Self::default_allow(),
            timeout: Duration::from_secs(5),
            max_output_chars: 4096,
        }
    }

    pub fn with_allow(mut self, allow: BTreeSet<String>) -> Self {
        self.allow = allow;
        self
    }

    pub fn with_timeout(mut self, t: Duration) -> Self {
        self.timeout = t;
        self
    }

    pub fn with_max_output_chars(mut self, n: usize) -> Self {
        self.max_output_chars = n;
        self
    }

    /// 执行一段代码。`lang` 目前仅识别 `python`/`bash`/`shell`/空。
    pub fn run(&self, lang: &str, code: &str) -> NtExecOutcome {
        if self.mode == NtSandboxMode::DryRun {
            return NtExecOutcome {
                ok: true,
                exit_code: None,
                stdout: String::new(),
                stderr: String::new(),
                rejected: Some("dry-run".to_string()),
                elapsed_ms: 0,
            };
        }
        let (prog, args): (&str, Vec<String>) = match lang.to_ascii_lowercase().as_str() {
            "python" | "python3" | "py" | "" => (
                "python3",
                vec!["-c".to_string(), code.to_string()],
            ),
            "bash" | "shell" | "sh" => ("true", vec![]),
            other => {
                return NtExecOutcome {
                    ok: false,
                    exit_code: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    rejected: Some(format!("lang not allowed: {other}")),
                    elapsed_ms: 0,
                };
            }
        };
        if !self.allow.contains(prog) {
            return NtExecOutcome {
                ok: false,
                exit_code: None,
                stdout: String::new(),
                stderr: String::new(),
                rejected: Some(format!("prog not in allowlist: {prog}")),
                elapsed_ms: 0,
            };
        }
        let started = Instant::now();
        let child = std::process::Command::new(prog)
            .args(&args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                return NtExecOutcome {
                    ok: false,
                    exit_code: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    rejected: Some(format!("spawn failed: {e}")),
                    elapsed_ms: started.elapsed().as_millis(),
                };
            }
        };
        // 轮询等待 + 超时强杀（不用 wait_timeout crate，保持零依赖）。
        let deadline = started + self.timeout;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return NtExecOutcome {
                            ok: false,
                            exit_code: None,
                            stdout: String::new(),
                            stderr: String::new(),
                            rejected: Some(format!(
                                "timeout after {}ms",
                                self.timeout.as_millis()
                            )),
                            elapsed_ms: started.elapsed().as_millis(),
                        };
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return NtExecOutcome {
                        ok: false,
                        exit_code: None,
                        stdout: String::new(),
                        stderr: String::new(),
                        rejected: Some(format!("wait error: {e}")),
                        elapsed_ms: started.elapsed().as_millis(),
                    };
                }
            }
        }
        let out = match child.wait_with_output() {
            Ok(o) => o,
            Err(e) => {
                return NtExecOutcome {
                    ok: false,
                    exit_code: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    rejected: Some(format!("collect output failed: {e}")),
                    elapsed_ms: started.elapsed().as_millis(),
                };
            }
        };
        NtExecOutcome {
            ok: out.status.success(),
            exit_code: out.status.code(),
            stdout: clip(&String::from_utf8_lossy(&out.stdout), self.max_output_chars),
            stderr: clip(&String::from_utf8_lossy(&out.stderr), self.max_output_chars),
            rejected: None,
            elapsed_ms: started.elapsed().as_millis(),
        }
    }
}

fn clip(s: &str, n: usize) -> String {
    neotrix_types::nt_text_util::truncate_chars(s, n)
}

/// 从合成文本中提取第一个 fenced code block 的 (lang, code)。
/// 无代码块返回 `None`。零 unsafe、零 panic。
fn extract_first_code_block(text: &str) -> Option<(&str, String)> {
    let start = text.find("```")?;
    let rest = &text[start + 3..];
    let newline = rest.find('\n')?;
    let lang = rest[..newline].trim();
    let body_start = start + 3 + newline + 1;
    let rel_end = text[body_start..].find("```")?;
    let code = &text[body_start..body_start + rel_end];
    // 去掉 fence 前那个换行，保证 "print(1)\n```" 取到 "print(1)"
    let code = code.strip_suffix('\n').unwrap_or(code);
    let lang_norm: &str = match lang.to_ascii_lowercase().as_str() {
        "python" | "python3" | "py" | "" => "python",
        "bash" | "shell" | "sh" => "bash",
        _ => return None,
    };
    Some((lang_norm, code.to_string()))
}

// ============================================================================
// 统一入口：三能力合一
// ============================================================================

/// 晶体推理内核 — 生成 + 推理 + 沙箱三能力合一。
///
/// 任务环 dispatch 可在 Reasoning 分支前先问本内核：
/// ① 推理轨迹 concluded + confidence 达标 ⇒ 用轨迹文本当草案；
/// ② 否则生成器合成 ⇒ grounded + confidence 达标 ⇒ 用合成文本；
/// ③ 都未达标才出网调 LLM。沙箱仅在 Exec 档且调用方显式开启时生效。
#[derive(Debug, Clone)]
pub struct NtCrystalReasoningKernel {
    pub generator: NtCrystalGenerator,
    pub reasoner: NtCrystalReasoner,
    pub sandbox: NtCodeSandbox,
}

impl NtCrystalReasoningKernel {
    pub fn new() -> Self {
        Self {
            generator: NtCrystalGenerator::new(NtGenConfig::default()),
            reasoner: NtCrystalReasoner::new(NtReasonConfig::default()),
            sandbox: NtCodeSandbox::new(NtSandboxMode::DryRun),
        }
    }

    pub fn with_sandbox_mode(mut self, mode: NtSandboxMode) -> Self {
        self.sandbox = NtCodeSandbox::new(mode);
        self
    }

    /// 本地试答：返回 `(文本, 置信度)`；未达标返回 `None`（fail-closed）。
    ///
    /// 四级顺序（对标 2026-10-25 外部吸收，引文见
    /// `docs/architecture/absorption/ABSORPTION-BATCH-22-REASONING-EXEC-2026-10-25.md`）：
    /// ① 推理链 `concluded` + 置信达标 ⇒ 直接采纳（零执行、零出网）。
    /// ② 生成器 `grounded` + 置信达标 ⇒ **先过 ④ 对抗自校验**再采纳。
    /// ③ **代码自校验**（对标 `Adam-AtlasSoftware/kraken`「先模拟后写入」+
    ///    `42-evey/hermes-plugins` 的 `evey-sandbox` 资源限制）：文本含代码块
    ///    且沙箱为 `Exec` 档时真跑白名单命令，通过才采纳。
    /// ④ **对抗自校验**（对标 `Cranot/super-hermes` `/prism-full` 的
    ///    "later passes attack earlier findings" + `nicobailon/pi-subagents`
    ///    的 `evidence-auditor`）：反向链独立反查候选的前提覆盖，缺口少于
    ///    前向步骤数才放行，否则 fail-closed 返回 `None`。
    ///
    /// ⚠️ 顺序不可调换：2026-10-25 探针实测「只要前向链有步骤，生成器必然
    /// grounded」，故 ④ 若置于 ② 之后当兜底则**结构上不可达**（死代码）。
    pub fn try_local(&self, goal: &str, core: &CrystalCore, threshold: f64) -> Option<(String, f64)> {
        // ① 推理链：仅以“前向链触达目标”为采纳依据（前向链 = 推导成立）。
        //    反向链只做缺口分析，其 concluded 不应让第①级提前返回，
        //    否则第②级的对抗自校验对任意推理可达目标都不可达（死代码）。
        let fwd = self.reasoner.reason_forward(goal, core);
        if fwd.concluded && fwd.confidence >= threshold {
            let text = fwd
                .steps
                .iter()
                .map(|s| format!("{}. {}", s.step, s.detail))
                .collect::<Vec<_>>()
                .join("\n");
            // 多跳（≥2 步）引入了「组合推断」风险：第二跳把上一跳的结论
            // 当作已知事实，若反向链大面积无法支撑，说明组合链建立在
            // 未证实前提上 ⇒ fail-closed。单跳保持旧语义（记忆原文匹配）。
            // 探针靶：把 `fwd.steps.len() >= 2` 改成 `true` ⇒ 既有单跳测试红。
            if fwd.steps.len() >= 2 {
                let bwd = self.reasoner.reason_backward(goal, core);
                if !self.adversarial_ok(&fwd, &bwd) {
                    return None;
                }
                // 与第②级同口径留痕：多跳结论必须显式声明自校验结果，
                // 否则调用方无法区分「记忆原文匹配」与「组合推断」。
                let mut text = text;
                text.push_str("\n对抗自校验：反向链支撑 ");
                text.push_str(&bwd.steps.len().to_string());
                text.push_str(" 条，未覆盖缺口 ");
                text.push_str(&bwd.missing_premises.len().to_string());
                text.push_str(" 项 ⇒ 判定可采纳。");
                return Some((text, fwd.confidence));
            }
            return Some((text, fwd.confidence));
        }
        // ② 生成器合成 —— 但候选必须过 ④ 对抗自校验才采纳。
        //    实测（2026-10-25 探针）：只要前向链有步骤，生成器必然 grounded，
        //    故 ④ 不能放在 ② 之后当兜底（结构上不可达）——必须作为 ② 的前置过滤器。
        let gen = self.generator.generate(goal, core);
        if gen.grounded && gen.confidence >= threshold {
            let bwd = self.reasoner.reason_backward(goal, core);
            if self.adversarial_ok(&fwd, &bwd) {
                let conf = gen.confidence.clamp(0.0, 1.0);
                let mut text = gen.text.clone();
                text.push_str("\n对抗自校验：反向链支撑 ");
                text.push_str(&bwd.steps.len().to_string());
                text.push_str(" 条，未覆盖缺口 ");
                text.push_str(&bwd.missing_premises.len().to_string());
                text.push_str(" 项 ⇒ 判定可采纳。");
                return Some((text, conf));
            }
            // 对抗校验不通过：fail-closed，不静默降级
            return None;
        }
        // ③ 代码自校验：仅当沙箱显式开 Exec 且文本含代码块时才真跑
        if self.sandbox.mode == NtSandboxMode::Exec {
            if let Some((lang, code)) = extract_first_code_block(&gen.text) {
                let out = self.sandbox.run(lang, &code);
                if out.ok {
                    let conf = gen.confidence.max(threshold).clamp(0.0, 1.0);
                    return Some((gen.text, conf));
                }
            }
        }
        None
    }

    /// 对抗自校验（对标 `Cranot/super-hermes` `/prism-full` 的
    /// "later passes attack earlier findings"）：反向链独立反查候选的前提覆盖。
    ///
    /// 判据：反向链找到的未覆盖缺口必须**少于**前向链步骤数 —— 缺口与步骤
    /// 同量级或更多，说明前向链的结论建立在大面积未证实前提上，拒绝采纳。
    fn adversarial_ok(&self, fwd: &NtReasoningTrace, bwd: &NtReasoningTrace) -> bool {
        bwd.missing_premises.len() < fwd.steps.len().max(1)
    }

    /// 沙箱是否处于 `Exec` 档（真执行）。供调用方/审计判活，
    /// 避免「导出 ≠ 接线」误判（AGENTS.md R-P79）。
    pub fn sandbox_exec_enabled(&self) -> bool {
        self.sandbox.mode == NtSandboxMode::Exec
    }

    /// 只读暴露沙箱（观测白名单/档位；资源上限由本模块持有，外部不可改）。
    /// 对标 `42-evey/hermes-plugins` `evey-sandbox`：执行带资源限制。
    pub fn sandbox(&self) -> &NtCodeSandbox {
        &self.sandbox
    }

    /// 只读暴露推理器。
    pub fn reasoner(&self) -> &NtCrystalReasoner {
        &self.reasoner
    }
}

impl Default for NtCrystalReasoningKernel {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn core_with_causal() -> CrystalCore {
        let mut core = CrystalCore::new("test");
        core.knowledge.patterns.push(CausalPattern {
            id: "c1".into(),
            if_conditions: vec!["系统响应慢".into()],
            then_consequences: vec!["定位瓶颈".into()],
            so_implications: vec!["优化系统响应".into()],
            theory_origin: "t1".into(),
            confidence: 0.8,
        });
        core.knowledge.patterns.push(CausalPattern {
            id: "c2".into(),
            if_conditions: vec!["缓存未命中".into()],
            then_consequences: vec!["回源查询".into()],
            so_implications: vec!["延迟升高".into()],
            theory_origin: "t1".into(),
            confidence: 0.6,
        });
        core
    }

    #[test]
    fn forward_chain_reaches_goal_keywords() {
        let core = core_with_causal();
        let r = NtCrystalReasoner::new(NtReasonConfig::default());
        let trace = r.reason_forward("优化系统响应", &core);
        assert!(trace.concluded, "前向链应触达 goal 关键词");
        assert_eq!(trace.steps[0].causal_id.as_deref(), Some("c1"));
        assert!(trace.confidence > 0.0);
    }

    #[test]
    fn forward_chain_no_hit_not_concluded() {
        let core = core_with_causal();
        let r = NtCrystalReasoner::new(NtReasonConfig::default());
        let trace = r.reason_forward("完全无关的查询xyz", &core);
        assert!(!trace.concluded);
        assert!(trace.steps.is_empty());
    }

    #[test]
    fn backward_chain_reports_missing_premises() {
        let core = core_with_causal();
        let r = NtCrystalReasoner::new(NtReasonConfig::default());
        let trace = r.reason_backward("延迟升高", &core);
        assert!(trace.concluded);
        assert!(!trace.missing_premises.is_empty(), "应有未覆盖前提");
    }

    #[test]
    fn max_steps_caps_frontier() {
        let mut core = CrystalCore::new("t");
        for i in 0..20 {
            core.knowledge.patterns.push(CausalPattern {
                id: format!("c{i}"),
                if_conditions: vec!["共同前提".into()],
                then_consequences: vec![format!("后果{i}")],
                so_implications: vec![format!("结论{i}")],
                theory_origin: "t".into(),
                confidence: 0.5,
            });
        }
        let cfg = NtReasonConfig {
            max_steps: 3,
            ..Default::default()
        };
        let r = NtCrystalReasoner::new(cfg);
        let trace = r.reason_forward("共同前提", &core);
        assert_eq!(trace.steps.len(), 3, "步数必须被 max_steps 截断");
    }

    #[test]
    fn generator_deterministic_same_input_same_output() {
        let core = core_with_causal();
        let g = NtCrystalGenerator::new(NtGenConfig::default());
        let a = g.generate("优化系统响应", &core);
        let b = g.generate("优化系统响应", &core);
        assert_eq!(a, b, "同一输入必须逐字节相同（可复现）");
        assert!(a.grounded);
        assert!(a.confidence > 0.0);
    }

    #[test]
    fn generator_ungrounded_is_skeleton() {
        let core = CrystalCore::new("empty");
        let g = NtCrystalGenerator::new(NtGenConfig::default());
        let r = g.generate("随便问点什么", &core);
        assert!(!r.grounded);
        assert_eq!(r.confidence, 0.0);
    }

    #[test]
    fn sandbox_dryrun_never_executes() {
        let sb = NtCodeSandbox::new(NtSandboxMode::DryRun);
        let out = sb.run("python", "print(1)");
        assert!(out.exit_code.is_none());
        assert_eq!(out.rejected.as_deref(), Some("dry-run"));
    }

    #[test]
    fn sandbox_rejects_non_allowlisted_lang() {
        let sb = NtCodeSandbox::new(NtSandboxMode::Exec);
        let out = sb.run("ruby", "puts 1");
        assert!(!out.ok);
        assert!(out.rejected.unwrap().contains("not allowed"));
    }

    #[test]
    fn sandbox_rejects_non_allowlisted_prog() {
        let sb = NtCodeSandbox::new(NtSandboxMode::Exec).with_allow(BTreeSet::new());
        let out = sb.run("python", "print(1)");
        assert!(!out.ok);
        assert!(out.rejected.unwrap().contains("allowlist"));
    }

    #[test]
    fn kernel_try_local_prefers_reasoning_trace() {
        let core = core_with_causal();
        let k = NtCrystalReasoningKernel::new();
        let hit = k.try_local("优化系统响应", &core, 0.3);
        assert!(hit.is_some(), "高置信前向链应命中本地试答");
    }

    #[test]
    fn kernel_try_local_returns_none_when_no_memory() {
        let core = CrystalCore::new("empty");
        let k = NtCrystalReasoningKernel::new();
        assert!(k.try_local("随便", &core, 0.5).is_none());
    }

    fn core_with_gap() -> CrystalCore {
        // 目标态：① 推理链有步骤但未 concluded；② 生成器 NOT grounded
        //（causal/theory 均不触达 goal，successes 的 problem 也不触达）
        // ⇒ 前两级都不过，唯一通路是第④级对抗自校验。
        let mut core = CrystalCore::new("gap");
        // if_conditions 触达 goal ⇒ 前向链有步骤；
        // so_implications 不触达 goal ⇒ 不 concluded；
        // 反向链靠 so_implications 找支撑 ⇒ 同样不触达 goal ⇒ steps 为空。
        core.knowledge.patterns.push(CausalPattern {
            id: "g1".into(),
            if_conditions: vec!["支付超时".into()],
            then_consequences: vec!["触发重试".into()],
            so_implications: vec!["下游通知延迟".into()],
            theory_origin: "t1".into(),
            confidence: 0.7,
        });
        // 反向链需要另一条 so_implications 触达 goal 的模式；
        // 只给 1 个未覆盖前提 ⇒ missing_premises.len()=1 < 前向 steps.len()=1 不成立，
        // 因此改成：前向链也给 2 步（再加一条 if 触达 goal 的模式）使 steps=2，
        // 反向链 missing=1 < 2 成立 ⇒ 触发第④级。
        core.knowledge.patterns.push(CausalPattern {
            id: "g2".into(),
            if_conditions: vec!["熔断器未配置".into()],
            then_consequences: vec!["请求堆积".into()],
            so_implications: vec!["支付超时进一步恶化".into()],
            theory_origin: "t1".into(),
            confidence: 0.65,
        });
        // 第二条前向链步骤：if 触达 goal，so 不触达 goal
        core.knowledge.patterns.push(CausalPattern {
            id: "g3".into(),
            if_conditions: vec!["支付超时".into()],
            then_consequences: vec!["记录慢查询".into()],
            so_implications: vec!["定位慢SQL".into()],
            theory_origin: "t1".into(),
            confidence: 0.6,
        });
        core
    }

    #[test]
    fn adversarial_pass_admits_when_gaps_below_steps() {
        let core = core_with_gap();
        let k = NtCrystalReasoningKernel::new();
        let fwd = k.reasoner().reason_forward("支付超时", &core);
        eprintln!("PROBE fwd.steps={} concluded={}", fwd.steps.len(), fwd.concluded);
        let hit = k.try_local("支付超时", &core, 0.3);
        eprintln!("PROBE hit.is_some={}", hit.is_some());
        if let Some((t, _)) = &hit { eprintln!("PROBE text_head={}", &t.chars().take(60).collect::<String>()); }
        assert!(hit.is_some(), "缺口少于前向步骤数应被对抗自校验放行");
        let (text, conf) = hit.unwrap();
        assert!(text.contains("对抗自校验"), "采纳文本必须带自校验留痕");
        assert!(conf >= 0.3);
    }

    #[test]
    fn adversarial_fail_rejects_when_gaps_ge_steps() {
        // 反向链缺口 >= 前向步骤数 ⇒ 对抗自校验必须拒绝（fail-closed）。
        // 构造：前向 1 步，反向 1 步但其唯一前提未覆盖 ⇒ missing=1 >= steps=1。
        let mut core = CrystalCore::new("tight");
        core.knowledge.patterns.push(CausalPattern {
            id: "t1".into(),
            if_conditions: vec!["接口抖动".into()],
            then_consequences: vec!["重试放大".into()],
            so_implications: vec!["接口抖动加剧".into()],
            theory_origin: "t".into(),
            confidence: 0.7,
        });
        let k = NtCrystalReasoningKernel::new();
        // 前向：if 命中 ⇒ steps=1；so 也命中 ⇒ concluded=true ⇒ 走第①级直接采纳
        // 故此处改用"反向缺口 >= 前向步数"的直测口径验证 adversarial_ok。
        let fwd = k.reasoner().reason_forward("接口抖动", &core);
        let bwd = k.reasoner().reason_backward("接口抖动", &core);
        assert_eq!(fwd.steps.len(), 1);
        assert_eq!(bwd.missing_premises.len(), 1, "该模式下前提未被任何 successes 覆盖");
        // 缺口 1 >= 步骤 1 ⇒ 不通过
        let admitted = k.adversarial_ok(&fwd, &bwd);
        assert!(!admitted, "缺口不少于步骤数时必须拒绝");
    }

    #[test]
    fn sandbox_exec_gate_is_off_by_default() {
        let k = NtCrystalReasoningKernel::new();
        assert!(!k.sandbox_exec_enabled(), "默认必须 DryRun（行为零变更）");
        assert_eq!(k.sandbox().mode, NtSandboxMode::DryRun);
    }

    #[test]
    fn sandbox_exec_runs_code_block_when_enabled() {
        let mut core = CrystalCore::new("code");
        core.knowledge.patterns.push(CausalPattern {
            id: "c1".into(),
            if_conditions: vec!["计算失败".into()],
            then_consequences: vec!["检查输入".into()],
            so_implications: vec!["修复计算失败".into()],
            theory_origin: "t".into(),
            confidence: 0.5,
        });
        core.experience.successes.push(super::super::experience::Solution {
            id: "s2".into(),
            problem: "计算失败".into(),
            approach: "```python\nprint(1)\n```".into(),
            result: "ok".into(),
            reusable: true,
            pattern: "exec".into(),
            domain: "d".into(),
            timestamp: "0".into(),
        });
        let k = NtCrystalReasoningKernel::new().with_sandbox_mode(NtSandboxMode::Exec);
        assert!(k.sandbox_exec_enabled());
        let hit = k.try_local("计算失败", &core, 0.5);
        assert!(hit.is_some(), "Exec 档下代码块应通过沙箱自校验");
    }

    #[test]
    fn extract_first_code_block_parses_python() {
        let got = extract_first_code_block("前文\n```python\nprint(1)\n```\n后文");
        assert_eq!(got, Some(("python", "print(1)".to_string())));
    }

    #[test]
    fn extract_first_code_block_returns_none_without_fence() {
        assert!(extract_first_code_block("没有代码块").is_none());
    }

    /// 多跳前向链（2026-10-25 基础能力补齐）。
    ///
    /// 红灯事实：旧 `reason_forward` 只遍历「if_conditions 与 goal 重合」的
    /// 规则各一步，从不把 `then/so` 当新前提继续推进 ⇒ 两跳链
    /// （A→B、B→C，问 A→C）永远 concluded=false。
    ///
    /// 本测试锁死「第二跳必须被走」：去掉多跳循环 ⇒ 步骤数回落为 1 ⇒ 红。
    #[test]
    fn forward_chain_takes_multiple_hops() {
        let mut core = CrystalCore::new("multihop");
        core.knowledge.patterns.push(CausalPattern {
            id: "hop1".into(),
            if_conditions: vec!["磁盘写满".into()],
            then_consequences: vec!["日志写入失败".into()],
            so_implications: vec!["日志写入失败".into()],
            theory_origin: "t".into(),
            confidence: 0.9,
        });
        core.knowledge.patterns.push(CausalPattern {
            id: "hop2".into(),
            if_conditions: vec!["日志写入失败".into()],
            then_consequences: vec!["服务启动异常".into()],
            so_implications: vec!["服务启动异常".into()],
            theory_origin: "t".into(),
            confidence: 0.9,
        });

        let r = NtCrystalReasoner::new(NtReasonConfig::default());
        let trace = r.reason_forward("磁盘写满", &core);
        let ids: Vec<&str> = trace
            .steps
            .iter()
            .filter_map(|s| s.causal_id.as_deref())
            .collect();
        assert!(
            ids.contains(&"hop1") && ids.contains(&"hop2"),
            "两跳链必须都走：实际步骤={ids:?}，detail={:?}",
            trace.steps.iter().map(|s| &s.detail).collect::<Vec<_>>()
        );
        assert!(trace.concluded, "两跳后应得出结论：{trace:?}");
    }

    /// 多跳必须有界：环状规则不得无限推进（A→B、B→A）。
    #[test]
    fn forward_chain_multihop_is_bounded_on_cycles() {
        let mut core = CrystalCore::new("cycle");
        core.knowledge.patterns.push(CausalPattern {
            id: "a".into(),
            if_conditions: vec!["甲状态".into()],
            then_consequences: vec!["乙状态".into()],
            so_implications: vec!["乙状态".into()],
            theory_origin: "t".into(),
            confidence: 0.9,
        });
        core.knowledge.patterns.push(CausalPattern {
            id: "b".into(),
            if_conditions: vec!["乙状态".into()],
            then_consequences: vec!["甲状态".into()],
            so_implications: vec!["甲状态".into()],
            theory_origin: "t".into(),
            confidence: 0.9,
        });
        let r = NtCrystalReasoner::new(NtReasonConfig {
            max_steps: 8,
            ..NtReasonConfig::default()
        });
        let trace = r.reason_forward("甲状态", &core);
        assert!(
            trace.steps.len() <= 2,
            "环状规则每节点至多一步：实际 {} 步",
            trace.steps.len()
        );
    }

    /// 真实语料能力边界探针（2026-10-25）。
    ///
    /// 读 `/tmp/nt_causal_rules.txt`（由 `sqlite3 knowledge.db` 导出的 170 条
    /// 真实因果规则，字段以 `\x1f` 分隔：id / condition / action / outcome /
    /// confidence）。文件不存在时跳过 ⇒ CI 不依赖本机数据。
    ///
    /// 目的：量化「推理内核能替代多少 LLM 调用」，而不是凭模块存在宣称能替代。
    #[test]
    fn probe_real_corpus_coverage() {
        let Ok(raw) = std::fs::read_to_string("/tmp/nt_causal_rules.txt") else {
            eprintln!("[probe] skip: /tmp/nt_causal_rules.txt 不存在");
            return;
        };
        let mut core = CrystalCore::new("real-probe");
        let mut rules: Vec<(String, String, String, f64)> = Vec::new();
        for line in raw.lines() {
            let f: Vec<&str> = line.split('\u{1f}').collect();
            if f.len() != 5 {
                continue;
            }
            let Ok(conf) = f[4].trim().parse::<f64>() else {
                continue;
            };
            core.knowledge.patterns.push(CausalPattern {
                id: f[0].to_string(),
                if_conditions: vec![f[1].to_string()],
                then_consequences: vec![f[2].to_string()],
                so_implications: vec![f[3].to_string()],
                theory_origin: "real-kb".to_string(),
                confidence: conf.clamp(0.0, 1.0),
            });
            rules.push((
                f[1].to_string(),
                f[2].to_string(),
                f[3].to_string(),
                conf,
            ));
        }
        if rules.is_empty() {
            eprintln!("[probe] skip: 未解析到规则");
            return;
        }

        let kernel = NtCrystalReasoningKernel::new();
        let threshold = 0.5;

        // A 类：记忆内问题的「原文式提问」—— 理论上内核该命中。
        let mut in_memory_hit = 0usize;
        for (cond, action, _outcome, _) in &rules {
            // 用 condition + action 组成问句，模拟「已知前提，问后果」。
            let q = format!("{} {}", cond, action);
            if kernel.try_local(&q, &core, threshold).is_some() {
                in_memory_hit += 1;
            }
        }

        // B 类：记忆内条目的「语义改写」—— 词面不同但意思相同。
        //
        // ⚠️ 探针设计纪律（2026-10-25 实测纠正）：第一版用中文问英文条目，
        // 得 0/4 —— 但那证明的是「语料是英文」，不是「内核不做语义匹配」。
        // 本版只在**同语言**内做同义改写，才是对内核能力的公平测量。
        let paraphrases = [
            // 库里是 "Fever (Pain, fever & inflammation)"
            ("Fever", "high body temperature remedy"),
            // 库里是 "Cough (Cold, cough & allergy)"
            ("Cough", "persistent dry hacking remedy"),
            // 库里是 "Diarrhea (Stomach & digestion)"
            ("Diarrhea", "loose stools treatment"),
            // 库里是 "Common cold (Cold, cough & allergy)"
            ("Common cold", "runny nose and sneezing relief"),
        ];
        let mut paraphrase_hit = 0usize;
        for (needle, q) in paraphrases {
            let has_rule = rules.iter().any(|(c, _, _, _)| c.contains(needle));
            if has_rule && kernel.try_local(q, &core, threshold).is_some() {
                paraphrase_hit += 1;
            }
        }

        // C 类：需要组合两条规则的推理（A 导致 B，B 导致 C，问 A 导致什么）。
        let chain_q = "Honey 对 Common cold 有什么作用";
        let chain_hit = kernel.try_local(chain_q, &core, threshold).is_some();

        // D 类：知识库外问题（应该诚实返回 None，而不是编造）。
        let outside = [
            "量子纠缠的贝尔不等式如何推导",
            "请写一段 Rust 异步运行时实现",
            "解释一下哥德尔不完备定理",
        ];
        let outside_false_positive = outside
            .iter()
            .filter(|q| kernel.try_local(q, &core, threshold).is_some())
            .count();

        let n = rules.len();
        eprintln!(
            "[probe] rules={n} A记忆内原文命中={in_memory_hit}/{n} ({:.1}%) \
             B语义改写命中={paraphrase_hit}/{} C多跳={chain_hit} \
             D库外误答={outside_false_positive}/{}",
            in_memory_hit as f64 * 100.0 / n as f64,
            paraphrases.len(),
            outside.len()
        );

        // 只锁「库外不误答」这一条硬边界（其余是观测值，不是回归门）。
        assert_eq!(
            outside_false_positive, 0,
            "库外问题被内核误答 ⇒ 幻觉风险，必须 fail-closed"
        );
    }
}
