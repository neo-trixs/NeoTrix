//! nt_output_distill — 工具输出的 errors-first 可逆蒸馏
//!
//! 2026-10-06 从 `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs`
//! 搬移而来（吸收源 repowise「压缩再给模型读」，见该处 `P2 可逆命令输出蒸馏`）。
//!
//! ## 为什么搬
//!
//! `AgentLoop::trim_tool_output` 用的是 `distill_output`，而 `AgentLoop`
//! 经实测零生产实例化 ⇒ 真实执行环 `nt_agent.rs` 只能用
//! `truncate_history`，后者是**砍尾留头**：`output[..4096] + …[truncated]`。
//!
//! ⛔ 砍尾留头的两个具体损失（这是本模块存在的理由，不是「更精细」这种修辞）：
//!   ① **exit code 与尾部摘要被丢掉** —— 而那正是命令成败的最终结论。
//!   ② **错误行可能被一起砍掉** —— 4096 字节之后若有 `error:`/`FAIL:`/
//!      `exit code 1`，模型看到的是一段正常的前缀，**得到「成功」的错觉**。
//!
//! ## 本模块的算法
//!
//! 三段式，按优先级装入**行级硬预算**：
//!   ① `## errors` —— 全部错误/警告/失败行，集中前置
//!   ② `## tail`   —— 尾部 3 行的普通行（exit code / 摘要），享 20% 预留
//!   ③ `## body`   —— 其余普通行，用剩余预算，省略处打 `[ref#1]` 标记
//!
//! 标记开销在装入行**之前**预留 ⇒ 省略标记不会被最后的兜底截断切掉。
//! 极端情况下逐字符裁剪兜底，保证**任何情况下都不超预算**。
//!
//! ## 为什么放在 neobot
//!
//! `neotrix-core/Cargo.toml:106` 依赖 `neotrix-neobot`（core → neobot），
//! 反向依赖会造成循环 crate 依赖，Cargo 直接拒绝。
//!
//! ## 与 core 的同步义务
//!
//! ⚠️ 算法逐行搬自 core，两边应视为同一份。改动前请确认另一侧是否也需要改，
//!   否则会出现「core 蒸馏得更好、neobot 蒸馏得更差」的不对称。

/// 非空输入至少 1 token；空串同样为 1（保守上界，预算侧不为空串开口子）。
///
/// 与 core 侧 `nt_core_llm::estimate_tokens` **同口径**（2026-09-27 定为
/// 「单一事实源」）：ASCII 段 4 字符 = 1 token（向下取整，11 字符 = 2
/// token，与 tiktoken cl100k 一致），CJK 每字 1 token。
fn estimate_tokens(text: &str) -> usize {
    let mut cjk = 0usize;
    let mut rest = 0usize;
    for c in text.chars() {
        if neotrix_types::core::nt_cjk::is_cjk_wide(c) {
            cjk += 1;
        } else {
            rest += 1;
        }
    }
    (cjk + rest / 4).max(1)
}

/// 预算小到连省略标记都装不下时的兜底。
///
/// 选短标记而非长标记，是因为长标记（`…[output exceeds budget…]` ≈ 7 token）
/// 在小预算下**本身就超预算** ⇒ 违反「任何输入都不超预算」这条硬不变量。
const SHORT_FALLBACK: &str = "…";

/// 该输出是否属于**降级**：预算装不下标记本身时蒸馏会塌成 [`SHORT_FALLBACK`]，
/// 正文内容被整体丢弃。
///
/// 为什么需要这个判据（N6.2）：「被砍了一刀」与「**内容没了**」是两种事，
/// 前者正常压缩、后者降级；账本要能分清，否则「这轮为什么什么都没拿到」
/// 永远查不出来。
pub fn is_degraded(output: &str) -> bool {
    output.trim() == SHORT_FALLBACK
}

/// 把超长工具输出蒸馏为 errors-first 摘要（`max_tokens` 为硬预算）。
///
/// ⛔ **不超预算**：任何极端 token 估算情形下都靠末尾的逐字符裁剪兜底。
/// ⛔ **可逆**：省略处以 `REF_MARK` 标明，全量原文在 `tool_log` / `steps` 表里。
pub fn distill_output(content: &str, max_tokens: usize) -> String {
    if estimate_tokens(content) <= max_tokens {
        return content.to_owned();
    }

    let lines: Vec<&str> = content.lines().collect();
    if lines.is_empty() {
        return content.to_owned();
    }

    /// 尾部保留行数（exit code / 摘要常在这里）。
    const TAIL_LINES: usize = 3;
    let tail_start = lines.len().saturating_sub(TAIL_LINES);
    let tail = &lines[tail_start..];

    let is_errorish = |l: &str| {
        let low = l.to_ascii_lowercase();
        low.contains("error")
            || low.contains("fail")
            || low.contains("denied")
            || low.contains("warning")
            || low.contains("exception")
            || low.contains("panic")
            || low.contains("traceback")
            || low.contains("exit code")
            || low.contains("fatal")
    };
    let mut error_lines: Vec<&str> = Vec::new();
    let mut plain_lines: Vec<&str> = Vec::new();
    for l in lines.iter() {
        if is_errorish(l) {
            error_lines.push(l);
        } else {
            plain_lines.push(l);
        }
    }
    let tail_plain: Vec<&str> = tail.iter().copied().filter(|l| !is_errorish(l)).collect();

    let mut out = String::new();
    let mut spent = 0usize;

    // 尾部状态行享固定预算，保证 exit code / 摘要不丢。
    let tail_reserve = if tail_plain.is_empty() {
        0
    } else {
        (max_tokens as f64 * 0.20).floor() as usize
    };

    // ① errors 段：优先装入全部错误行。
    if !error_lines.is_empty() {
        out.push_str("## errors\n");
        spent += estimate_tokens("## errors\n");
        for l in &error_lines {
            let line_cost = estimate_tokens(l) + 1;
            if spent + line_cost + tail_reserve > max_tokens {
                break;
            }
            out.push_str(l);
            out.push('\n');
            spent += line_cost;
        }
    }

    // ② tail 段：尽预留预算装入。
    if !tail_plain.is_empty() {
        if !out.is_empty() {
            out.push('\n');
            spent += 1;
        }
        out.push_str("## tail\n");
        spent += estimate_tokens("## tail\n");
        for l in &tail_plain {
            let line_cost = estimate_tokens(l) + 1;
            if spent + line_cost > max_tokens {
                break;
            }
            out.push_str(l);
            out.push('\n');
            spent += line_cost;
        }
    }

    // ③ body 段：剩余预算装入，省略处打 `[ref#N]` 标记。
    const REF_MARK: &str = "[ref#1] body 中段省略 (原文见 tool_log)";
    let body_plain: Vec<&str> = plain_lines
        .iter()
        .copied()
        .filter(|l| !tail_plain.contains(l))
        .collect();
    if !body_plain.is_empty() && spent < max_tokens {
        if !out.is_empty() {
            out.push('\n');
            spent += 1;
        }
        out.push_str("## body\n");
        spent += estimate_tokens("## body\n");
        // 预留省略标记（仅当 body 行未全装时）。
        let mark_cost = estimate_tokens(REF_MARK) + 1;
        let mut placed = 0usize;
        for l in &body_plain {
            let line_cost = estimate_tokens(l) + 1;
            let will_truncate = placed + 1 < body_plain.len();
            let reserve = if will_truncate { mark_cost } else { 0 };
            if spent + line_cost + reserve > max_tokens {
                break;
            }
            out.push_str(l);
            out.push('\n');
            spent += line_cost;
            placed += 1;
        }
        if placed < body_plain.len() {
            out.push_str(REF_MARK);
            out.push('\n');
        }
    }

    // 不变量兜底：任何极端情形仍强制截到预算。
    if estimate_tokens(&out) > max_tokens {
        // ⛔⛔⛔ **搬移时发现 core 侧同段的死循环**（2026-10-06 实测）⛔⛔⛔
        //
        // 原写法（core `nt_loop_step.rs:156-161` 逐字相同）：
        //     while 超预算 && clipped.len() > 8 {
        //         let cut = (clipped.len() as f64 * 0.7).max(1.0) as usize;
        //         clipped.truncate(keep);              // keep ≈ 0.7 * len
        //         clipped.push_str("\n…[truncated]…"); // +11 字符
        //     }
        // 当 `len` 落在 9..~15 时：`cut = floor(0.7*len)`，`keep < len`，
        // 但 push 固定 11 字符 ⇒ **长度可能不降反升** ⇒ `while` 永不退出
        // ⇒ 单测 `任何输入都不超预算`（budget=8）**把测试进程挂死**。
        //
        // ⇒ 修法：**按「上次长度」判断收敛**，且每轮强制缩短，
        //   不用「乘 0.7」这种可能不降的启发式。
        const TAIL_MARK: &str = "…[truncated]…";
        // ⛔ 标记本身可能就超预算（`…[truncated]…` ≈ 3 token）：
        //   预算 8 时正文装得下，标记装不下 ⇒ 必须提前退到更短的兜底。
        if estimate_tokens(TAIL_MARK) > max_tokens {
            return SHORT_FALLBACK.to_owned();
        }
        let mut clipped = out;
        // 每轮至少砍掉 1 个字符 ⇒ 必然收敛。
        let mut guard = clipped.len() + 16;
        while estimate_tokens(&clipped) > max_tokens {
            let budget_bytes = max_tokens.saturating_mul(4).max(8);
            if clipped.len() <= budget_bytes && estimate_tokens(&clipped) <= max_tokens {
                break;
            }
            if guard == 0 {
                break;
            }
            guard -= 1;
            let keep = clipped
                .char_indices()
                .nth(clipped.len() * 3 / 4)
                .map(|(i, _)| i)
                .unwrap_or(0);
            if keep == 0 {
                break;
            }
            clipped.truncate(keep);
            clipped.push_str(TAIL_MARK);
        }
        if estimate_tokens(&clipped) > max_tokens {
            return SHORT_FALLBACK.to_owned();
        }
        clipped
    } else {
        out
    }
}

// ===========================================================================
// 工具感知预重写（our-free-model RTK 熔炼，2026-10-13）：
// generic `distill_output` 之前的按工具类型重写，只删"模型用不上的字节"。
// 调度接线（请求发出前调用）不在本项：`nt_agent.rs` 他窗脏，记 P1-RTK2。
// ⛔ 许可：Ebony-Vinyl/dsh-our-free-model 为 MIT，本处只取规则形状，未取逐字代码。
// ===========================================================================

/// 预重写统计（用量看板同一批数字：压缩前后字节、节省比例、命中规则）。
#[derive(Debug, Clone, Default)]
pub struct RewriteStats {
    pub bytes_before: usize,
    pub bytes_after: usize,
    pub rules_applied: Vec<&'static str>,
}

impl RewriteStats {
    /// 省下字节（饱和减，永不下溢）。
    pub fn saved(&self) -> usize {
        self.bytes_before.saturating_sub(self.bytes_after)
    }

    /// 节省比例 [0,1]；空输入为 0（不除零）。
    ///
    /// ⛔ 诚实口径（上游 rtk 熔炼，2026-10-13）：这是 **bash 输出字节** 的削减比，
    /// 不是账单削减比 —— 稀释链：输出字节只是输入 token 的一部分，
    /// 输入 token 又只是账单的一部分（另有输出 token）。百分比可信，绝对 token 数为估算。
    pub fn saved_ratio(&self) -> f64 {
        if self.bytes_before == 0 {
            0.0
        } else {
            self.saved() as f64 / self.bytes_before as f64
        }
    }
}

/// 规则 R1：3+ 连续空行压成 1 行（全工具通用；1-2 个空行原样保留）。
fn squeeze_blanks(lines: Vec<&str>) -> (Vec<&str>, bool) {
    let mut out: Vec<&str> = Vec::with_capacity(lines.len());
    let mut blank_run = 0usize;
    let mut changed = false;
    for l in lines {
        if l.trim().is_empty() {
            blank_run += 1;
            match blank_run {
                // 1-2 个空行原样保留
                1 | 2 => out.push(l),
                // 第 3 个起：弹掉第 2 个、此后全丢 ⇒ 3+ 连空恰好剩 1 个
                3 => {
                    out.pop();
                    changed = true;
                }
                _ => {
                    changed = true;
                }
            }
        } else {
            blank_run = 0;
            out.push(l);
        }
    }
    (out, changed)
}

/// 规则 R2：git 类工具输出里以 `index ` 开头的哈希行整行丢弃
/// （纯哈希，模型用不上；`@@`/`diff --git` 等定位行全部保留）。
/// 仅当 `tool` 含 "diff" 时生效 —— 其他工具里以 index 开头的行可能是正文。
fn drop_diff_index<'a>(lines: Vec<&'a str>, tool: &str) -> (Vec<&'a str>, bool) {
    if !tool.contains("diff") {
        return (lines, false);
    }
    let before = lines.len();
    let out: Vec<&str> = lines
        .into_iter()
        .filter(|l| !l.trim_start().starts_with("index "))
        .collect();
    let changed = out.len() != before;
    (out, changed)
}

/// 规则 R4：git status 按状态分组压成计数行（上游 `rtk git status` 熔炼）。
/// 仅处理短格式状态行（前 2 字节为状态码 + 第 3 字节空格 + 路径）；
/// 状态码字符集保守取 porcelain v1（` MADC RUT?!` 含空格），其他行原样透过
/// （fail-open 显示：不认识的不碰）。
/// 形状：`M(3): a.rs, b.rs`（分组按首次出现序）；非状态行跟在分组行之后、原序保留。
/// 仅当 `tool` 含 "status" 时由 [`prewrite_tool_output`] 调用。
/// 一行都不匹配 ⇒ 原样返回 + 未命中（不谎报压缩）。
fn compact_git_status_text(lines: Vec<&str>) -> (Vec<String>, bool) {
    const CODES: &[u8] = b" MADC RUT?!";
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    for l in lines {
        let b = l.as_bytes();
        if b.len() > 3 && b[2] == b' ' && CODES.contains(&b[0]) && CODES.contains(&b[1]) {
            let code = format!("{}{}", b[0] as char, b[1] as char);
            let path = l[3..].trim().to_owned();
            match groups.iter_mut().find(|(c, _)| *c == code) {
                Some((_, v)) => v.push(path),
                None => groups.push((code, vec![path])),
            }
        } else {
            rest.push(l.to_owned());
        }
    }
    if groups.is_empty() {
        return (rest, false);
    }
    let mut out: Vec<String> = groups
        .into_iter()
        .map(|(code, paths)| format!("{}({}): {}", code.trim(), paths.len(), paths.join(", ")))
        .collect();
    out.extend(rest);
    (out, true)
}

/// 规则 R3：3+ 连续完全相同的行 ⇒ 首行 + `[xN repeated]` 标记（N=整轮长度）；
/// 恰好 2 连原样（防误伤 intentional 重复）。
fn dedupe_runs(lines: Vec<&str>) -> (Vec<String>, bool) {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut changed = false;
    let mut i = 0usize;
    while i < lines.len() {
        let mut j = i + 1;
        while j < lines.len() && lines[j] == lines[i] {
            j += 1;
        }
        let run = j - i;
        if run >= 3 {
            out.push(lines[i].to_owned());
            out.push(format!("[x{run} repeated]"));
            changed = true;
        } else {
            for k in i..j {
                out.push(lines[k].to_owned());
            }
        }
        i = j;
    }
    (out, changed)
}

/// 已知测试 runner 标签（显式表，拒绝子串猜测：如 "latest" 含 "test"
/// 但不是测试命令 ⇒ 不用 `tool.contains("test")` 这种宽门）。
const TEST_RUNNERS: &[&str] = &[
    "cargo test", "pytest", "go test", "npm test", "jest", "vitest", "deno test", "bun test",
    "rspec", "phpunit",
];

fn is_test_runner(tool: &str) -> bool {
    TEST_RUNNERS.iter().any(|r| tool.contains(r))
}

fn is_failure_line(l: &str) -> bool {
    l.contains("FAILED")
        || l.contains("failures:")
        || l.contains("panicked at")
        || l.contains("assertion failed")
        || l.contains("error[")
}

/// 规则 R5：测试输出只留失败（上游 `rtk cargo test` 熔炼）。
/// 丢弃 `^test <name> ... ok$` 通过行，当且仅当存在失败证据；
/// 无失败 ⇒ 原样返回 + 未命中（不谎报"全过"，只是不压缩）。
/// 汇总行（`test result:` / `running` / `failures:` 段）永远保留。
fn test_failures_only(lines: Vec<String>) -> (Vec<String>, bool) {
    if !lines.iter().any(|l| is_failure_line(l)) {
        return (lines, false);
    }
    let before = lines.len();
    let out: Vec<String> = lines
        .into_iter()
        .filter(|l| {
            let t = l.trim();
            !(t.starts_with("test ") && t.ends_with(" ok"))
        })
        .collect();
    let changed = out.len() != before;
    (out, changed)
}

/// 工具感知预重写主入口（pure，无 I/O）。
/// 规则应用顺序：R2（diff 哈希行）→ R4（status 分组）→ R5（测试失败只留）
/// → R1（空行压缩）→ R3（重复折叠）；语义压缩在前，通用卫生在后。
/// `rules_applied` 只记**真的改了文本**的规则（没命中的不记，避免"报了没干"）。
/// 尾换行归一：原串以换行结尾 ⇒ 结果同样以单个换行结尾。
pub fn prewrite_tool_output(tool: &str, output: &str) -> (String, RewriteStats) {
    let before = output.len();
    let mut rules = Vec::new();

    // R2（borrowed 域）
    let lines: Vec<&str> = output.lines().collect();
    let (lines, changed) = drop_diff_index(lines, tool);
    if changed {
        rules.push("drop_diff_index");
    }
    // R4/R5（owned 域：计数行与过滤产生新文本）
    let mut owned: Vec<String> = lines.into_iter().map(str::to_owned).collect();
    if tool.contains("status") {
        let view: Vec<&str> = owned.iter().map(|s| s.as_str()).collect();
        let (rewrote, changed) = compact_git_status_text(view);
        if changed {
            rules.push("compact_git_status");
        }
        owned = rewrote;
    }
    if is_test_runner(tool) {
        let (rewrote, changed) = test_failures_only(owned);
        if changed {
            rules.push("test_failures_only");
        }
        owned = rewrote;
    }
    // R1/R3（borrowed 视图上的通用卫生）
    let view: Vec<&str> = owned.iter().map(|s| s.as_str()).collect();
    let (view, changed) = squeeze_blanks(view);
    if changed {
        rules.push("squeeze_blanks");
    }
    let (out_lines, changed) = dedupe_runs(view);
    if changed {
        rules.push("dedupe_runs");
    }

    let mut text = out_lines.join("\n");
    if output.ends_with('\n') && !text.is_empty() {
        text.push('\n');
    }
    let stats = RewriteStats {
        bytes_before: before,
        bytes_after: text.len(),
        rules_applied: rules,
    };
    (text, stats)
}

/// 预重写 + 蒸馏组合：先 RTK 重写，再走 `distill_output` 硬预算。
/// 预算不变量由 `distill_output` 兜底（组合后仍满足"任何输入都不超预算"）。
pub fn prewrite_then_distill(tool: &str, output: &str, budget: usize) -> (String, RewriteStats) {
    let (pre, stats) = prewrite_tool_output(tool, output);
    (distill_output(&pre, budget), stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **不超预算**是硬不变量 —— 这条对所有输入都必须成立。
    #[test]
    fn 任何输入都不超预算() {
        let long: String = (0..500)
            .map(|i| format!("line {i} with some padding text to burn budget\n"))
            .collect();
        for budget in [8usize, 32, 128, 512, 2048] {
            let out = distill_output(&long, budget);
            assert!(
                estimate_tokens(&out) <= budget,
                "预算 {budget} 被超出：实际 {}",
                estimate_tokens(&out)
            );
        }
    }

    /// **本模块存在的核心理由**：错误行与 exit code 不得被砍掉。
    ///
    /// `truncate_history` 的砍尾留头在这两条上都会丢 —— 本测试就是它的对照。
    #[test]
    fn 错误行与退出码必须保留() {
        let mut body = String::new();
        for i in 0..400 {
            body.push_str(&format!("ordinary log line {i} padding padding padding\n"));
        }
        body.push_str("error: something broke at the very end\n");
        body.push_str("warning: and a warning too\n");
        body.push_str("exit code 1\n");

        let out = distill_output(&body, 256);
        assert!(
            out.contains("error: something broke"),
            "错误行被丢弃：\n{out}"
        );
        assert!(
            out.contains("exit code 1"),
            "退出码被丢弃（★ 这正是砍尾留头的核心损失）：\n{out}"
        );
        // 错误段必须排在最前 ⇒ 模型先看到问题
        let err_pos = out.find("## errors").unwrap_or_else(|| {
            let p = out.find("error: something broke").unwrap();
            p
        });
        let body_pos = out.find("## body").unwrap_or(out.len());
        assert!(err_pos <= body_pos, "errors 段必须在 body 之前");
    }

    /// ⛔ 短输出**原样透传**，不得加任何结构头（加了就是无谓扰动）。
    #[test]
    fn 短输出原样透传() {
        let s = "all good\nexit code 0";
        assert_eq!(distill_output(s, 1024), s);
    }

    /// ⛔ 可逆性：省略处必须留标记，且标记不被兜底截断切掉。
    #[test]
    fn 省略标记完整保留() {
        let long: String = (0..300).map(|i| format!("filler {i}\n")).collect();
        let out = distill_output(&long, 64);
        assert!(
            out.contains("[ref#1] body 中段省略"),
            "省略标记丢失：\n{out}"
        );
    }

    /// ⛔ CJK 计费：与 core 同口径（11 ASCII = 2 token；每 CJK 字 1 token）。
    #[test]
    fn token估算与core同口径() {
        assert_eq!(estimate_tokens(""), 1, "空串按保守上界算 1");
        assert_eq!(estimate_tokens("abc"), 1);
        assert_eq!(estimate_tokens("abcdefghijk"), 2, "11 ASCII = 2 token");
        assert_eq!(estimate_tokens("你好"), 2, "每 CJK 字 1 token");
    }

    // ========================================================================
    // 工具感知预重写 RTK（our-free-model 熔炼，2026-10-13）回归
    // ========================================================================

    /// R1：3+ 连空压成 1 个；1-2 个原样保留。
    #[test]
    fn squeeze_压三保二() {
        let (t, s) = prewrite_tool_output("bash", "a\n\n\n\nb\n");
        assert_eq!(t, "a\n\nb\n", "3 空行 ⇒ 1 个：{t:?}");
        assert!(s.rules_applied.contains(&"squeeze_blanks"));
        let (t2, s2) = prewrite_tool_output("bash", "a\n\nb\n");
        assert_eq!(t2, "a\n\nb\n", "2 空行原样：{t2:?}");
        assert!(!s2.rules_applied.contains(&"squeeze_blanks"), "没干的规则不许报名");
    }

    /// R2：diff 工具丢 `index ` 哈希行，定位行全留；非 diff 工具不动。
    #[test]
    fn diff哈希行丢弃定位行保留() {
        let diff = "diff --git a/f b/f\nindex abc123..def456 100644\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n-old\n+new\n";
        let (t, s) = prewrite_tool_output("git diff", diff);
        assert!(t.contains("diff --git"), "{t:?}");
        assert!(t.contains("@@ -1 +1 @@"), "{t:?}");
        assert!(!t.contains("index "), "哈希行必须丢：{t:?}");
        assert!(s.rules_applied.contains(&"drop_diff_index"));
        // 非 diff 工具：同名行可能是正文，一律不动
        let (t2, _) = prewrite_tool_output("bash", "index page\n");
        assert!(t2.contains("index page"), "{t2:?}");
    }

    /// R3：3+ 连同 ⇒ 首行 + 标记；恰好 2 连原样（防误伤 intentional 重复）。
    #[test]
    fn 重复行折叠带计数() {
        let (t, s) = prewrite_tool_output("bash", "ok\nok\nok\nok\ndone\n");
        assert!(t.contains("[x4 repeated]"), "{t:?}");
        assert_eq!(t.matches("ok\n").count(), 1, "只留首行：{t:?}");
        assert!(s.rules_applied.contains(&"dedupe_runs"));
        let (t2, _) = prewrite_tool_output("bash", "ok\nok\ndone\n");
        assert!(!t2.contains("repeated"), "2 连不折叠：{t2:?}");
    }

    /// 统计诚实：前后字节 + 比例 ∈[0,1]；空输入不除零。
    #[test]
    fn 统计空输入不除零() {
        let (_, s) = prewrite_tool_output("bash", "");
        assert_eq!(s.bytes_before, 0);
        assert_eq!(s.saved(), 0);
        assert_eq!(s.saved_ratio(), 0.0);
        let big = "x\n".repeat(100);
        let (_, s2) = prewrite_tool_output("bash", &big);
        assert!(s2.saved_ratio() >= 0.0 && s2.saved_ratio() <= 1.0);
        assert_eq!(s2.saved(), s2.bytes_before - s2.bytes_after);
    }

    /// 组合不变量：预重写 + 蒸馏后仍满足硬预算（预算门由 distill 兜底）。
    #[test]
    fn 组合后仍不超预算() {
        let mut diff = String::from("diff --git a/big b/big\nindex 111..222 100644\n");
        for i in 0..300 {
            diff.push_str(&format!("+added line {i} with padding padding\n"));
            if i % 50 == 0 {
                diff.push_str("\n\n\n");
            }
        }
        let (out, stats) = prewrite_then_distill("git diff", &diff, 64);
        assert!(estimate_tokens(&out) <= 64, "组合超预算：{}", estimate_tokens(&out));
        assert!(!stats.rules_applied.is_empty(), "大输入至少命中一条规则");
    }

    // ========================================================================
    // R4/R5 语义压缩（上游 rtk 熔炼，2026-10-13）回归
    // ========================================================================

    /// R4：status 短格式按码分组计数，非状态行透过跟后。
    #[test]
    fn status按码分组非状态行透过() {
        let input = "## main\n M a.rs\n M b.rs\nA  c.rs\n?? d.rs\n?? e.rs\nplain prose\n";
        let (t, s) = prewrite_tool_output("git status", input);
        assert!(t.contains("M(2): a.rs, b.rs"), "{t:?}");
        assert!(t.contains("A(1): c.rs"), "{t:?}");
        assert!(t.contains("??(2): d.rs, e.rs"), "{t:?}");
        assert!(t.contains("plain prose"), "非状态行必须透过：{t:?}");
        assert!(t.contains("## main"), "分支头必须透过：{t:?}");
        assert!(s.rules_applied.contains(&"compact_git_status"));
        // 非 status 工具：一字不动（fail-open 显示）
        let (t2, s2) = prewrite_tool_output("bash", input);
        assert_eq!(t2, input);
        assert!(!s2.rules_applied.contains(&"compact_git_status"));
    }

    /// R4：无一行匹配 ⇒ 原样 + 未命中（不谎报压缩）。
    #[test]
    fn status无匹配不动() {
        let input = "nothing to commit, working tree clean\n";
        let (t, s) = prewrite_tool_output("git status", input);
        assert_eq!(t, input);
        assert!(!s.rules_applied.contains(&"compact_git_status"));
    }

    /// R5：有失败 ⇒ ok 行全丢、失败与汇总全留。
    #[test]
    fn 测试失败只留失败() {
        let input = "running 3 tests\ntest a ... ok\ntest b ... FAILED\ntest c ... ok\nfailures:\n    b\ntest result: FAILED. 2 passed; 1 failed\n";
        let (t, s) = prewrite_tool_output("cargo test", input);
        assert!(!t.contains("test a ... ok"), "通过行必须丢：{t:?}");
        assert!(!t.contains("test c ... ok"), "{t:?}");
        assert!(t.contains("test b ... FAILED"), "{t:?}");
        assert!(t.contains("test result: FAILED"), "汇总必须留：{t:?}");
        assert!(t.contains("running 3 tests"), "运行头必须留：{t:?}");
        assert!(s.rules_applied.contains(&"test_failures_only"));
    }

    /// R5：无失败 ⇒ 原样 + 未命中；宽门不误伤（"latest" 不是 runner）。
    #[test]
    fn 测试全过不动宽门不误伤() {
        let input = "running 2 tests\ntest a ... ok\ntest b ... ok\ntest result: ok. 2 passed\n";
        let (t, s) = prewrite_tool_output("cargo test", input);
        assert_eq!(t, input, "无失败不得压缩（不谎报全过，只是省无可省）");
        assert!(!s.rules_applied.contains(&"test_failures_only"));
        let (t2, _) = prewrite_tool_output("latest", input);
        assert_eq!(t2, input, "latest 含 test 子串但不是 runner");
    }
}
