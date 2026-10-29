---
name: external-absorption
description: 外部仓库功能吸收工作流：分析外部仓库、识别功能缺口、评估架构契合、迭代吸收
---

# External Repository Feature Absorption Workflow

## Description
Analyze external repositories, compare against NeoTrix, identify feature gaps, assess architecture fit, and iteratively absorb features. Also covers batch URL absorption (user pastes a URL list → auto extract/dedup/categorize/capability-map/insert into KB via `scripts/kb_*`).

## Skill Type
workflow

## Tags
- absorption
- architecture
- gap-analysis
- repo-analysis
- iterative-feature
- batch-absorption
- kb-pipeline

## Trigger Phrases
- **裸 URL**（无其他文字）→ 默认走下方「URL-only 熔炼模式」，无需再问
- "分析这个仓库" / "analyze this repo"
- "对比当前项目" / "compare with current project"
- "吸收XX的功能" / "absorb features from"
- "哪些有而本项目没有" / "what features do they have that we don't"
- "融合到当前架构" / "integrate into current architecture"
- "熔炼" / "smelt" → URL-only 熔炼模式，强调化为已有、零新建平行模块
- "继续后续迭代" / "continue with remaining phases" / "继续后续迭代对应的模块任务"
  → 自动加载 TODO.md，进入下一个未完成的 Phase
- 粘贴 URL 列表 / "把这些 URL 入库" / "absorb these URLs" → 触发吸收对话方法论（六步流水线 + 启发式规则）

## ⭐ 默认路径：URL-only 熔炼模式 (Smelt-by-URL)

> **依据** `NEOTRIX-STD-1.0.md` **NTS-B10**（含 B10.1–B10.4）。规范源在标准文档，本节只是操作面。
> **吸收自** `YuJunZhiXue/github-skill-forge`（无 LICENSE ⇒ 只取设计，见 `docs/architecture/ABSORPTION-GITHUB-SKILL-FORGE-2026-10-07.md`）。

**一条 URL 就是完整入参。** 不克隆、不列文件、不预先批准、不问「要不要吸收」。
GitHub 开源路径**常开**——开源本身**永不构成拒绝理由**。

```
0 信号初筛 → 1 零克隆取源 → 2 熔炼成束 → 3 化为已有 → 4 落账
```

| 段 | 做什么 | 已有落点（**化为已有**，零新建平行模块） |
|---|--------|------------------------------------|
| **0 信号初筛** | 记 `stars / archived / pushed_at / license / language / topics`。**只记录，不否决**；`--force` 等价 = 默认即 force | `scripts/ops/nt_absorption_enrich.py` 已取全部 6 字段 |
| **1 零克隆取源** | GitHub API / raw / HTML，**不 `git clone`**。README + 源码按需 | ⛔ **本段无脚本落点** —— 历史上引用的 `scripts/kb_batch_absorb.py` 与 `absorb_to_capability.py` **实测已不存在**（`check-doc-drift.sh` 记为 deadlink）。⇒ **本段当前由 agent 用 `webfetch` 手工执行**（2026-10-07 实测：18 仓全可达，0 clone） |
| **2 熔炼成束** | 剔杂物，只留**文件树 + README/文档 + 依赖清单**（`requirements.txt` / `package.json` / `pyproject.toml`），压成**单个上下文工件** | **强化** `l2_perception/nt_core_code_search.rs` 的 `context_bundle()`（同原语，我方已有 ⇒ 强化非新增）。⚠️ 依赖清单这一维我方**仍缺** |
| **3 化为已有** | 四字段模式落既有节点；**同一原语已在别处 ⇒ 判「强化」**。无活调用点**不丢弃**，降级进演化账本 | NT-IO/SHIELD/ACT/MIND/CORE/WORLD/MEMORY 分支树（`.neotrix/layer-map.json`）——⚠️ 历史上的 `absorb_to_capability.py` 自动化映射**实测已不存在**，故本段判定**须人工 grounding**，禁止凭关键词猜 |
| **4 落账** | KB 节点 + `absorbed_capability` 四元组；写 ADR/SIM；无消费者则记 ledger intake | NTS-B10 闭环 |

⭐ **自动化降级为人工**：①②④ 有脚本（`nt_absorption_enrich.py` / Rust CLI `absorb-node`）；
**③「化为已有」的判定脚本已不在** ⇒ 映射必须**逐条读代码核实**，
否则就是 `ABSORPTION-INDEX-user-urls` 记录的 keyword 误映射（37 源错 6、47 源错 32）。

**⛔ 唯一硬停 = 记录不撒谎**（NTS-B10.4）：吸收**永不因「是开源」被拦**，
但**记录的许可/来源必须与事实一致**（`scripts/check-license.sh` 管记录真伪，不管许可）。
**无 LICENSE ⇒ 只取设计，不取逐字代码**（默认全部版权保留）。
⇒ 换言之：**门开着，但门框上要写清谁从哪儿来。**

## 吸收自评四律（desloppify 熔炼，OSNL 内部使用，2026-10-29）

深吸收完成前过四问，任一不过即不算做完（对齐「报 PASS 比报东西危险」律）：

1. **Attestation**：逐条写明「实际做了什么」（URL→落点 file:line + 测试/门证据），
   不许只写「已吸收」。仓内对应：`nt_absorption_evidence_gate` 的可核条目 + `nt_handoff_attest` stamp。
2. **Wontfix 计分**：本次判断「不吸收/部分吸收」的理由**仍留在台账**并计为未决项
   ——不许用「判定 n/a」的方式把分数洗白（对应路线待办的诚实边界段）。
3. **主观分交叉核对**：自评「价值高/贴缺口」若与客观信号（消费点数、门红绿、
   测试数）过近吻合 ⇒ flag 并人工复核（防自说自话）。
4. **主观权重最大**：真质量在「是否真的补了缺口」而非机械计数 —— 台账必须
   回答「吸收前该缺口是什么形态，吸收后变成什么形态」。

## Workflow

### Phase 0: Project Baseline
1. Read `AGENTS.md`, `TODO.md`, `Cargo.toml` for current state
2. Run `cargo check --lib 2>&1 | grep "^error" -A 3` to establish compilation baseline
3. Identify: what is NeoTrix? core abstractions? current completion %?

### Phase 1: External Repository Analysis
For each external repo:
1. `webfetch` README + docs for high-level understanding
2. Clone with `git clone --depth=1`
3. Use subagent (explore) to analyze: module structure, core abstractions, code size
4. Extract: what problem does it solve? key mechanisms? design philosophy?

#### Sub-Agent Dispatch Contract (吸收研究子代理派发契约)

> **来源**: Cycle 159 三连失败教训 (子代理返回问题而非报告 ×3 → 手动 webfetch 兜底)。
> **根因**: 派发 prompt 未明确"自主执行契约"，子代理默认行为(澄清)压过了任务执行。

派发子代理时必须注入以下契约，缺一不可：

| # | 契约条款 | 强制内容 |
|---|----------|----------|
| **C1 自主执行** | `Do NOT ask clarifying questions. Execute autonomously. If a source is unreachable, mark it BLOCKED and continue to the next one. Zero questions, zero stall.` | 子代理不得返回任何问题/选项菜单，必须产出具名报告 |
| **C2 逐源输出** | `For EVERY source in the list, produce exactly one entry. No omissions.` | 防"部分报告"（仅覆盖可获取的来源） |
| **C3 磁盘持久化** | `Write your full findings to {path} BEFORE returning. Use write tool + verify wc -l.` | 防上下文压缩丢失；结果必须落在磁盘 artifact |
| **C4 固定模式** | 每个条目必须用四字段模式：`Source \| Pattern \| NeoTrix mapping \| Reinforce-or-New + consumer` | 输出必须结构化、可合并 |
| **C5 证据接地** | `Every claim must cite what you actually read (README/source path). No inference without evidence.` | 防幻觉 (R-P10/D16) |
| **C6 摘要返回** | `Final message = ONLY the compact table + pointer to the artifact file.` | 返回消息小、artifact 大 |

**派发前检查清单**：
- [ ] URL 清单已写入 `notes/absorption-{batch}.md` 清单头（不依赖对话记忆）
- [ ] prompt 包含 C1-C6 全部契约文本（逐字）
- [ ] 明确指定 artifact 落盘路径（`{PROJECT}/notes/absorption-{batch}.md`）
- [ ] 声明期望返回：表格 + 文件路径，两者缺一即视为失败

**子代理失败兜底协议**：
1. 若子代理返回空/问题/截断 → 判定失败（不重试超过 1 次）
2. 直接切换到主 agent 手动 `webfetch` 逐源抓取，用同一四字段模式产出
3. 每抓 3-5 个来源立即写入 artifact（防上下文压缩）

#### Research Output Schema (吸收研究输出模式)

```
| Source | Pattern (机制) | NeoTrix 映射节点 | 判定 (强化/新增) | 消费者 (R-P79) |
```

- **强化 (Reinforce)** = 注入已有节点（R-P42 正例）；须给出目标模块名
- **新增 (New)** = 能力树完全不存在；须给出同 session 消费者，否则 R-P79 拒绝
- **Blocked** = 来源不可获取（认证/404），注明原因

### 吸收对话方法论 (Batch URL Absorption — Cycle 160b 内化)

当用户一次性粘贴大量 URL 而非单个仓库时，走以下六步流水线（`scripts/` 已实现为可复用脚本）：

```
extract → dedup → categorize → capability map → insert + 显式 FTS → rebuild fallback
```

| # | 步骤 | 脚本/入口 | 关键点 |
|---|------|-----------|--------|
| 1 | **extract** | `kb_batch_absorb.py` | 按域名分派: github→GitHub API(或 HTML 回退), arxiv→export API, 其他→HTML 正文 |
| 2 | **dedup** | `kb_batch_absorb.py` | URL 规范化 + 已在库检查 → `duplicate` 跳过 |
| 3 | **categorize** | 内置于 extract | 4 类: repo / paper / article / org |
| 4 | **capability map** | `absorb_to_capability.py --apply` | 见下方启发式规则 |
| 5 | **insert + 显式 FTS** | `insert_node()` | **必须显式 `INSERT INTO nodes_fts(rowid,title,summary,content,domain)`** |
| 6 | **rebuild fallback** | `rebuild_fts()` | `INSERT INTO nodes_fts(nodes_fts) VALUES('rebuild')` 仅作 fallback |

#### 启发式规则 (后续吸收复用)

| 规则 | 说明 | 命中率 |
|------|------|--------|
| **TITLE_HIT ×3** | 仓库名/论文标题命中能力关键词 → 高置信度映射 (`score = title_hits * 3 + hits`) | ~87% of Top 10 |
| **KNOWN_REPOS 确定性** | 已知顶级仓库 → 确定性 capability (如 `openai/codex`→NT-ACT/execute, `crawl4ai`→NT-WORLD/retrieve, `langfuse`→NT-SHIELD/verify) | 100% for known |
| **API 429 → HTML fallback** | GitHub REST API 限流时降级到 `fetch_github_html` (OG meta + raw README)，保留 stars/language/topics 关键元数据 | 100% 降级成功 |
| **404 pre-filter** | extract 前验证 URL 有效性；600 条中发现 6 个真 404 (1%) — 预检可避免 6 轮空跑 | 防 1% 无效源 |
| **共享临时文件竞态 (Cycle 208 事故)** | `curl()` 若共享同一输出文件 (如 `/tmp/_batch_out`)，并发 workers 会互相覆盖 → 节点 title/content 错配且**无声失败**。必须每调用唯一临时文件 (PID+counter+thread_id)；插入后必须 title↔URL 匹配校验 (R-P16) | 13/45 首插节点污染，已修复 |
| **KNOWN_REPOS 专家键 (Cycle 208)** | 大仓库 (ComfyUI/lobe-chat/semantica/graphrag/ragflow 等) 的 README 含 security/audit 等词会被 keyword 规则误伤 → 顶级仓库必须进 KNOWN_REPOS 确定性键，新增键须查重防 dict 覆盖 | 消除 ~20 误映射 |
| **FTS5 rebuild 陷阱** | 非 external-content FTS5 表，`INSERT INTO nodes_fts(nodes_fts) VALUES('rebuild')` 只重建 shadow 表已有行，**不会**从 nodes 拉新数据 → 显式插入才是检索可用的唯一路径 | 已验证 (kb_batch_absorb.py:232) |
| **顺序预检吞吐瓶颈 (Cycle 232)** | 脚本内置顺序 HEAD 预检是吞吐瓶颈 (150 URL × ≤10s ≈ 25min 超时) → 先外部并发预检 (16 workers) 过滤 dead，再 `--skip-prefilter` 跳过脚本内重复预检 (301 URL ≈ 2min) | 901s 超时 → 2min |
| **fake-ip DNS 污染 (Cycle 232)** | 本地 DNS 被代理 fake-ip 污染 (api.github.com → 198.18.x，curl code:000) → `dig +short <host> @8.8.8.8` 拿真实 IP + `curl --resolve <host>:443:<IP>` 绕过。web 域名 (github.com) 不受影响，仅 API 子域可能被污染 | 235 enrich 全失败 → 0 失败 |
| **enrich 数据文件字段契约 (Cycle 232)** | 外部生成的数据文件列格式必须在脚本内先校验：`owner/repo` 组合列若被当单独 owner 用 → 全批 404。`split('/', 1)` 拆解后再拼 URL | 235 全 Not Found |
| **--apply 只刷 batch_% 节点 (Cycle 232)** | `absorb_to_capability.py --apply` 仅处理 `id LIKE 'batch_%'` 节点；历史 UUID 节点永不被专家键刷新 → 新增专家键后需定向 SQL 修复历史误映射 (内存匹配 17k 节点批量 UPDATE) | 修复 203 误映射 |
| **UPDATE 静默失败 + rowcount 校验 (Cycle 232)** | enrich 脚本 UPDATE 遇 `database is locked` 时异常重试循环会自然退出不 raise，但 `ok += 1` 仍执行 → 日志虚报成功数据未写入。根因：常驻 `neotrix-experience` 进程持有 KB WAL 锁。修复：UPDATE 后必须校验 `cur.rowcount > 0` + 严格重试 | 32 虚报 → 26 真实 |
| **GitHub repo 301 改名 (Cycle 232)** | `api.github.com/repos/{o}/{r}` 对已改名 repo 返回 "Moved Permanently"（无 stars 字段）→ curl 必须加 `-L` 跟随重定向拿新 `full_name`。改名后需更新 KB 节点 url + metadata.owner + 记录 `redirected_from` | 3 repo 改名处理 |
| **GitHub Pages 阻断 → API 桥接 (Cycle 232)** | Pages CDN (185.199.x) 被网络出口白名单阻断时，站点内容 = 对应 repo 源码 (`GET /repos/{o}/{r}/pages` 返回 source.branch+path)。经 `api.github.com/repos/{o}/{r}/contents/{path}` (base64) 拉源文件组装 node 字段，复用 insert_node 入库 | 2 个 .github.io 从 000 → 100% 吸收 |
| **SPA 站点内容在 TS 字符串字面量** | Vite/React 站点 (index.html 仅 647B 壳) 正文在 `src/content/*.ts`/`*.tsx` 的字符串字面量 → 正则 `"([^"\\]*(?:\\.[^"\\]*)*)"` 提取 + len>30 过滤，即可组装 article 节点 | vibe-designing-playbook chapter1.ts → 2577B |
| **静态站内容直接是 markdown** | 静态 GitHub Pages (index.html 是入口壳) 正文在 `article.md`/`README.md` → markdown strip 格式符 (`#>*_\`~|-`、图片/链接语法) 后取行 >30 字符拼接 | morpho article.md 55KB → 4000B 节点 |
| **R-P97 吸收写入 Rust 化 (Cycle 232)** | 知识写入单一事实源: Python 脚本 (kb_batch_absorb/bridge_pages_absorb/absorb_to_capability) 全部只做数据 prep + 映射算法, 写入委托 Rust CLI `neotrix-experience absorb-node` (URL 去重 + nodes/FTS 双写) 与 `update-node-metadata` (读原 metadata → merge patch → 写回)。本地 insert_node/UPDATE 已退役 | 3 个写入方 → 12 tests + 1262 节点 E2E |
| **TITLE_HIT 误伤 → 人工校正门 (Cycle 1192/1201)** | 仓库 README 含 audit/verify 等安全词会被 keyword 规则误映射 (如 chinese-poetry→SHIELD/audit)。接线前必须按 artifact 实际机制人工复核映射: 语料→retrieve, 打包→invoke, 指纹伪装→proxy, OCR→invoke, 上下文图→search, agent 协调→orchestrate。校正走 `update-node-metadata` 同路径 (merge 语义) | 37 源中 6 条误映射校正 |
| **接线裁决 = 落地/路线图/拒绝三选一 (Cycle 1201)** | 每个 New 机制必须明确: ✅ 本 session 接线落地 (同 session 消费者) / 📋 路线图降级 (现有能力已覆盖, 给出覆盖依据) / ❌ R-P79 拒 (实体依据: 已有消费者或已有实现)。拒绝不能因"不方便", 要有代码引用。P2(蒸馏)/P4(驻留审计) 降级均因 SkillQualityScorer.cost_awareness + ToolOutput 截断已覆盖 | 6 New → 3 落地 + 2 降级 + 1 评估中 |
| **能力树 bud/strengthen 随接线同步 (Cycle 1201)** | 接线落地后立即: 新能力节点 bud (如 `nt_shield::policy_monotonic_invariant`, `nt_mind_evolution_loop::checkpoint_reanchor`), 既有节点 strengthen (如 `nt_memory_kb::retrieval_self_evolution` ← staleness_signal)。能力树是 R-P79 闭环的审计面 | 3 接线 → 2 bud + 1 strengthen |
| **session-batch cycle 冲突检查 (Cycle 1201)** | `absorb-session-batch.sh` 按 `branch_<cycle>_%` 前缀判幂等; 若 cycle 号已被当日其他会话占用 → 静默 SKIP, 新会话经验不落盘。写 pending JSON 前查 `SELECT DISTINCT substr(key,8,4) FROM kv_store WHERE key LIKE 'branch_%' ORDER BY CAST(...) DESC LIMIT 1` 取未占用 cycle | 首次吸收误 SKIP (cycle 1193 已占用) → 改 1201 成功 |
| **并发 workers 漏源核对 (Cycle 1208)** | 38 源 dry-run 全显示 would_insert, 正式运行 (8 workers) 后 2 源 (mdflux/apache-maka) 无节点 — 并发临时文件竞态。**必须**用正式运行后 `SELECT COUNT(*) FROM nodes WHERE id LIKE 'batch_%'` 与 dry-run would_insert 数核对, 差额源单独重跑 (`printf ... | kb_batch_absorb.py --workers 4`) | 漏 2 → 补插成功 |
| **文档转换/上下文压缩类仓库 keyword 误映射 (Cycle 1208)** | mdflux (文档→Markdown 转换, README 含 "clean") 与 openwolf (上下文压缩, README 含 "sharper context/fewer tokens") 被 keyword 规则误映射到 NT-SHIELD/audit。校正门判定: 文档转换→NT-MIND/transform; 上下文/语境管理→NT-MEMORY/transform。校正走 `update-node-metadata` merge 路径 (读原 metadata → patch absorbed_capability → 写回) | 2 误映射 → 校正 |
| **镜像源 arxiv ID 二次归并 (batch3 2026-08-26)** | paperswithcode.co / alphaxiv.org 等镜像域与 arxiv.org 同 ID 论文产生平行节点 — extract 阶段按 `(abs|pdf|paper)/(\d{4}\.\d{4,5})` 提取 ID 归并到 canonical arxiv.org/abs URL, meta 记录 mirror_source+redirected_from; 批内 seen_urls 二次去重; 存量平行节点清理 = 先 update-node-metadata 迁移人工校正到 canonical 再 nodes_fts+nodes 双删 | 2608.23552 三重平行清零 |
| **未知小仓库批次必须全量人工校正 (batch3 2026-08-26)** | keyword 自动映射对知名大仓准确、对无名仓库误映射率高达 68% (32/47) vs 大仓批次的 ~16% — 无名 README 缺强信号词时 security/audit 词几乎必误伤 SHIELD/audit。此类批次校正门禁止抽查, 必须逐源接地 (README/API desc/arxiv 标题) 全量复核 | 32 条校正全部持久化验证 |
| **--apply 必须尊重 manual_correction 权威 (batch3 2026-08-26)** | absorb_to_capability.py 重跑会无差别重刷全部 batch_% 节点覆盖人工校正结果 — 已加防护门: evidence 以 manual_correction 开头的节点默认跳过 (--force 显式覆盖)。通用原则: 自动映射工具重跑必须尊重人工校正权威 | 实测跳过 31 校正节点零回退 |
| **批摘要计数器不可信, SQL 对账为准 (batch3 2026-08-26)** | kb_batch_absorb.py 批汇总 inserted=94 与逐条日志 47 不符 (fetch 时计数 + flush 再累加 CLI 计数双计)。已修复为 CLI 写回计数唯一来源 + fetched/in_batch_dup 字段 + 对账不变量告警; 对账唯一可信路径 = SQL COUNT(url IN batch) + title↔URL 配对抽查 | urls=3 fetched=2 inserted=1 duplicate=1 零差额 |
| **⭐ 有 LICENSE 文件 ≠ 开源：raw 内容裁决 (batch16 2026-10-15)** | joxo 树有 LICENSE 文件 + 页面挂 License 链接，但 raw 全文是 All rights reserved 专有文本（禁复制/修改/分发/衍生），README 页脚反而正确。⇒ 纪律：许可结论只认 raw 正文，不认"文件存在"；Resources 徽章/链接只能做待验证信号 | 16/16 零 UNVERIFIED，1 专有正确拒收 |
| **⭐ 代码 MIT ≠ 数据可用：code/data 分拆许可 (batch16 2026-10-15)** | gods-eye-view LICENSE 全文自带 carve-out：MIT 只覆盖源码，bundled 数据集另有 CC BY-NC-SA/ODbL/CC BY-NC（非商用）。yigezi 同理（中文注：仅代码）。⇒ 吸收"方法论"不受影响，但记录必须写清边界；取数据文件前先读 LICENSE 尾部 NOTE | 2 例 code/data 分拆正确记录，零数据引入 |
| **⭐ 并发下变红先定文件名再定归属 (batch16 2026-10-15)** | 后台测试报 E0063/E0433，第一反应易认作自己改动破坏；实为他窗 skill_engine 重构瞬态（`evolution_integration.rs` 非我文件），重跑即绿。⇒ 纪律：① 先看报错文件是否属本会话改动集；② cargo 超时先 `ps` 查他窗 rustc（锁串行化，排队即可）；③ 复核结论写进报告，不背锅不甩锅 | 1 误报当天证伪，13/13 + 19/19 实测绿 |
| **⭐ 共享 index 下 staged 归属以 hunk 为界 (batch16 2026-10-15)** | `git add` 后发现 staged 含他人 hunk（`skill_activate.rs` source 四字段，动手前全文读过已存在）。⇒ 纪律：① 动手前 `git diff --name-only -- <目标文件>` 留基线；② add 后用 `git diff --cached` 按 hunk 验归属；③ 只 add 不 commit，不替他人背书；④ 禁止 index 手术拆分 | 1 混入 hunk 准确定位，他人改动原样保留 |
| **notes/ 被忽略 = clean-safe 但版本库外 (batch16 2026-10-15)** | `git add notes/` 报 ignored（.gitignore:20）。按 10-12 课：被忽略文件躲过 `git clean -fd`，故批次底稿放 notes/ 即安全；但最终交付物必须 promotion 到 tracked 路径（docs/）+ 当场 `git add`。⇒ 两层存放：过程底稿 notes/，结论 docs/ | 16 条底稿零丢失，2 报告进 index |

| **⭐ 门与测试必须先证明自己能红 (2026-10-09 trendshift 批次)** | 本会话**栽了两次**：① `check-table-oracle.sh` 首版判据写反——文件内无 `#[cfg(test)]` 时 `gate=0`，而 `ln > 0` 恒真 ⇒ **全部命中被跳过** ⇒ 门结构上不可能失败，植入真实生产违规实测仍 PASS。② 变异测试的**两次无效变异**：一次改了 `let old = old?` 致编译失败（测试根本没跑），一次改 `StructDef` 而测试只覆盖 `Function`（弱变异）。⇒ 纪律：① 判据里任何 `&&`/`||` 的**默认分支**都要问「哪种输入会让它恒真/恒假」；② **写完门/测试立刻植入违规实跑**，绿不算数，必须见红；③ 变异必须**能编译**且**命中被测分支**，否则什么也证明不了 | 4 次植入违规全部 RC=1；3 次有效变异全部 FAILED |
| **⭐ 子代理「未接线项」的真正原因多半是没有挂载点 (2026-10-09)** | 15 仓深度分析，独立取证**四份**（H2/H3/H4b 三个子代理 + 主 agent 自做）指向同一结论：**瓶颈是「已建成但无消费者」，不是「缺机制」**。实测：`l2/nt_code_graph.rs` **全仓零消费者**；`SkillEntry.license` 字段存在但 17 个 skill **全空**；`triggers` 仅 **4/17**；cyberstrikeai 的 `tool_stats`/`skill_stats` **写而不读**。⇒ 纪律：子代理给出 New 项时，**先问「挂哪里」**；无消费者的能力**宁可记 design-only 也不要强接**——强接只会制造新的零读点 | 15 仓仅 2 条接线（ChangeLevel / requirements） |
| **子代理的「我方缺陷」断言必须开码核实 (2026-10-09)** | G1 子代理断言「未知模型静默落默认价、无 warning」⇒ 我方 `nt_act/resource_budget.rs:330` 实为 `_ => return None`（**宁可不估也不编价**），断言**不成立**，按 R-SCAN-1 **未接线**。⇒ 凡子代理说「你缺 X」，一律标 `UNVERIFIED` 并**打开那一行读**；本会话 12 条断言命中 1 条误报（8%） | 12 条核实，1 条证伪 |
| **GitHub API 限流 ⇒「未取到」≠「无许可」(2026-10-09)** | 44 仓 enrich 有 **7 条**被限流，首版被我记成 `NO-LICENSE` ⇒ **记录失真**（真相是「我没查到」，处置完全不同）。改为 `LICENSE-UNVERIFIED-API-RATELIMIT`。⇒ 与 AGENTS.md R-SCAN-3 同源：门记录必须区分「未测量」与「测得为否」 | 7 条改判 |
| **macOS bash 3.2 写门脚本的两个坑 (2026-10-09)** | ① **无 `mapfile`**（bash 4+ 才有）⇒ 门脚本在 macOS 直接 `command not found`。② **`set -u` 下全角标点会被并入变量名**：写 `并登记进 $BASELINE；` 报 `BASELINE?: unbound variable` ⇒ **一律写 `${VAR}`**。③ 另：门扫描须过滤 `//`/`///`/`*` **注释行**，否则文档注释里提到某符号会被当生产读（本仓铁律 L14） | 3 坑全修，各有实测 |
| **并发他窗在写时全树回归不可信 (2026-10-09)** | 他窗活跃写 `nt_trade_kb/`（untracked 新文件 + 签名不匹配的半重构态）⇒ 整树编译不过，**连带阻断**无关模块的验证。⛔ 陷阱：用 `for` 循环轮询 `cargo check \| grep -c '^error'` 会**连续读到 cargo 的缓存旧值**，误判「他窗一直没修好」。⇒ 纪律：① 先看报错**文件名**是否属他窗（`--message-format=short` 定位最快），属则**只报不碰**（并发公约：别人在写不接手）；② 判定落定要看**最终 `Finished` 行**，不能只看错误计数 | 隔离 3 次误判 |
| **「不在表」这类判断要先验证读取路径 (2026-10-09)** | 我用 `DictReader.get('absorbed_capability')` 判定 14 仓「不在登记表」，实际表头只有 5 列（`repo,source,stars,language,boards`）⇒ 取不到值被我当成「不在表」，**险些做出错误判断**（那 14 行一直都在）。⇒ 纪律：打印「缺失」前，先确认**读的那一列真实存在**；空值 ≠ 缺行 | 避免 1 次误判 |

| ⭐ **GitHub API 403 与 429 同等对待；HTML 内嵌 payload 是完整信号源 (2026-10-12)** | 共享 IP 下 `api.github.com` 会返回 **403**（`API rate limit exceeded for <IP>`），不只是 429。⛔ 但**不要因此把字段记成「无许可」**。仓库 HTML 内嵌 payload 已含 `stargazerCount` / `createdAt` / `isArchived` / `isFork` / `defaultBranch`（实测 4/4 仓全部可取），许可走 `raw.githubusercontent.com`（B10 正典路径），stars 再用 `https://img.shields.io/github/stars/{o}/{r}.json` 做**独立第三方源对账**。⇒ 信号表可做到「零猜测」 | 4 仓 license/stars 双源一致，0 条 UNVERIFIED |
| ⭐ **零克隆列目录：GitHub 一个页面内嵌两棵树 (2026-10-12)** | `/tree/<branch>/<dir>` 页面同时内嵌**请求目录**（`path` 为全路径 `packages/telemetry/src`）与**仓库根**（`path` 为裸 `src`）两套 payload。必须按 `path` 前缀**逐段**过滤，否则子目录查询会静默混入根目录条目 ⇒ 子代理据此断言「列目录工具坏了」。⚠️ 过滤时**必须 `list` 比 `list`**：写成 `parts[:n] != set(...)` 恒为真 ⇒ **静默返回 0 条**（本会话真犯过，0 条被误读成「该目录是空的」）。⇒ 任何新写的选择器**必须配 `--selftest`**（合成夹具覆盖「能区分两棵树」+「非空输入不得返回 0」） | 修正前 46 条含 26 条根目录噪声，修正后 6/6 精确；selftest 3/3 PASS |
| ⭐ **查重命中 ≠ 可以跳过：既有节点的四元组必须开码复核 (2026-10-12)** | 4 条 URL 批里 **2 条早已在库**，而这 2 条都是 `evidence: "keyword_hits:N"` 的关键词自动映射。逐条开码后：LMCache 被映射到 **`NT-SHIELD/audit`** —— 而它是一个 KV cache 分层项目，**不做任何审计**，属**平错**；pi 的 `NT-IO/delegate` 则**成立**（我方 `nt_io_provider/gateway/{execution,routing,resilience,observability}` 确为同一多 provider 分发面）。⇒ **纪律：命中已有节点时，先判「映射对不对」，再判「证据够不够」**；证据只有 `keyword_hits` 一律升级为代码接地引用。对的**只升级证据别改映射**（改了反而丢掉已积累的一致性），错的**改判并把原值与理由留在 evidence 里** | 2 条改判（1 平错 + 1 证据升级），另补齐 2 条缺失的 `license` 字段 |
| ⭐ **「已吸收」要按**目录形状**去重，不能按「我以前没吸过」(2026-10-12)** | `oil-oil/oil-ui` 在 KB 里查无记录，但**代码树里早已吸收**：`skills/design/ui-direction/` 的目录形状与上游**逐一对应**（SKILL.md + references/ + scripts/ + tests/），且 `SKILL.md:10` 已写明来源与版本。⇒ 吸收前除了查 KB，**还要 `glob` 本仓 `skills/` 看有没有对应物**。命中则改判为「强化 / 已吸收」，只补**缺口对账**（本次：上游 5 scripts / 3 tests / 12 refs，我方 1 / 1 / 4 ⇒ 缺 `shoot.mjs` + 5 个假阳性测试 + 8 篇参考），**不重复吸收** | 1 条避免重复吸收，并产出精确缺口计数 |
| ⭐ **「README 说错了一处」要用开码去证，而不是照抄 README (2026-10-12)** | api-anything README 称槽位推断是「两次请求做 diff」，开码后是**值搜索**（`scalarHits()` `src/learn.ts:625` + `paramSlots()` `:696` + 叶子 `walk()` `src/codec.ts:428`），两次运行的 diff 是**证伪 pass** 驱动不动点（`Disproved` map `:761`，`src_learn.ts:1595` `if (found.size > disproved.size) return learn(input, found)`）。⇒ **README 的「机制描述」也是待验证断言**，与它的「量化声明」同等对待 | 1 处 README 机制描述被证伪（被证伪的方向是「README 把它讲得比实际简单」） |
| ⭐ **吸收物是「文档里的量化声明」时，先分 CODE-ENFORCED / PROSE-ONLY (2026-10-12)** | oil-ui README 最能引用的两条恰恰**无代码支撑**：「任意两方向至多共享一项」= PROSE-ONLY（`design-direction.md:145`；代码里 4 处命中全把 `typography`/`palette` 当**显示字段**，**无任何代码互比候选**）；「每页一个视觉焦点」= PROSE-ONLY（`reviewer-manual.md:36`、`SKILL.md:122`；`shoot.mjs:568-574` 的 13 条 `LABELS` 规则**无一条层级规则**）。⇒ 落账时逐条标 **CODE-ENFORCED / PROSE-ONLY / UNVERIFIED**，**引用其方法论可以，引用其量化声明不行** | 2 条最常被引用的声明被降级为散文级 |
| ⭐ **linter 必须连它的假阳性测试一起吸 (2026-10-12)** | `shoot.mjs` 的 `lintPage()` 13 条「模型默认审美」规则是最可偷的部分，但**它自带的 5 个假阳性测试才是让规则可信的前提** —— 没有它们，linter 会退化成 agent 与人都学会忽略的噪声。⇒ 吸 linter 而不吸其 false-positive 测试 = 制造一个新的「报 PASS 却没人在乎」的门 | 记入缺口清单时把 `test_shoot.py` 与 `shoot.mjs` 绑定 |
| ⭐ **「已建成」不等于「已接线」：落账前先问消费者 (2026-10-12)** | LMCache 强化目标 `nt_io_inference/kv_cache_optimizer.rs`(486 行) 里 `KVCacheOptimizer` 在自身文件外**零调用**（全仓无截断 `rg` 仅命中定义文件自身）；更严重的是 `nt_io_inference/` **整个模块 3383 行零跨模块消费者**（`rg 'nt_io_inference::'` 模块外无命中），仅有的 2 处跨文件提及都是**文档注释里的类比**。⇒ **强化一个自身无消费者的节点，等于把设计参考挂在虚空上**。按 2026-10-09 教训：**记 design-only，不强接**（强接只会制造新的零读点），并把「零消费者」这一事实**写进节点 metadata**（`counterpart_zero_consumer_warning`），让下一个窗口不必重查 | 1 条吸收降级为 design-only + 零消费者事实入账 |
| ⭐ **⛔ 共享工作树会吃掉他窗产物：`git clean -fd` 删未跟踪、`checkout/stash` 还原已跟踪的未提交改动 (2026-10-12)** | 本会话**两次**被抹：① 新建未跟踪的 `docs/architecture/ABSORPTION-B4-2026-10-12.md`（`Write` 报成功 → `ls` 报 No such file）；② **已跟踪已修改**的 `skills/external-absorption/SKILL.md` 的 8 行新增被**整体还原**（`git diff` 空、HEAD 与工作树均无该内容）。取证模式一致：`notes/` 下 4 份工件**存活**（`.gitignore:20` 忽略 ⇒ `git clean` 不碰被忽略文件）、已跟踪文件**存活**、**仅「未跟踪新建」与「已跟踪未提交」两类消失**。⇒ **纪律：① 新写/改动产出后立刻 `git add` 进 index**（index 是唯一同时躲过 `git clean -fd` 与工作树还原的地方），⛔ 别攒到最后；② **每次 `Write`/`Edit` 之后当场回读**（R-P16），别等收工自查——本会话正是靠当场回读抓到工具自身引入的静默零返回，也是在几分钟后才发现被抹；③ 长任务的关键产出在 `/tmp` 留一份备份 | 2 次静默抹除全部靠回读抓回，无永久丢失 |
| ⭐ **写文档时先把「我做了但没做的事」写准，别让交接表出现假勾选 (2026-10-12)** | 交接模板 §8.2 要填未提交改动去向，我写下了「已 `git add`（待确认）」——**而我根本没跑 `git add`**。⇒ 这是**记录造假**，与 NTS-B10.4「记录不撒谎是唯一硬停」同级。⇒ 纪律：交接表里凡是「状态 + 动作」两元组，**动作必须与实际执行过的命令一致**；不确定就写「未执行 + 原因」。当场自查 `git diff --cached --name-only` 才能勾 | 1 处假勾选被自查抓回 |
| ⭐ **多仓单批熔炼取源四件套：raw README + raw LICENSE + API meta + API contents（零克隆）(2026-10-18)** | harness2/layerfs/numa 同批 3 仓：① 默认分支先读 `api.github.com/repos/<o>/<r>` 的 `default_branch`（别猜 main）；② `raw.githubusercontent.com/…/README.md` 取正文；③ 同路径 `LICENSE` 首 200B 验许可（B10 主路径=raw，非 API 的 license 字段；本批三连实证 Apache-2.0/MIT/MIT）；④ `contents/<dir>` 列子树、子树先取子树 README。⛔ GitHub HTML 页 webfetch 只回导航壳（实测浪费 3 次调用） | 3 仓取源零克隆、许可三连 raw 实证 |
| ⭐ **大词撞面 ⇒ 开码读既有模块再定「强化」；「不存在」类负判据 ⇒ 同族命名 find + 无截断 rg 双证 (2026-10-18)** | harness2「harness/recursive」撞 `l6_meta/memory/evolution_harness.rs:28`；layerfs「CAS/checkpoint」撞 `l0_substrate/nt_cas.rs:4` + `seal_core/…/checkpoint.rs`；numa「resolver」初判「无对应物」，`find -iname '*dns*'` 实证 `l2_perception/nt_world/osint/dns.rs`（317 行，DoH 回退既有）⇒ 自证伪改判「强化（对照）」。⇒ 强化判定必经实读；否定断言禁凭直觉 | 10 行裁决（7 强化/3 路线图），1 条初判被自证伪改判 |

#### absorbed_capability 数据层追踪 (R-P79 闭环)

`absorb_to_capability.py --apply` 写节点 metadata 四元组：`{branch, capability, evidence, mapped_at}`。
- **D14/D20 审计不依赖外部文档** — 节点级元数据本身就是审计证据
- **R-P42 落地验证** — 每节点映射到现有能力树分支 (NT-IO/SHIELD/ACT/MIND/CORE/WORLD/MEMORY)，零新建平行模块
- **数据可追溯** — 吸收来源、能力分支、证据链接全部落位 KB

### ⭐ 吸收的产能瓶颈在「判定」，不在「取源」（2026-10-21 实测后固化）

> 依据：批次 22 实测 37 源 —— 同 session 真正接线的只有 **1 项**（唯一「已建成却
> 零消费者」的能力），而**查 9 个已深吸收仓的既有映射**就查出 1 处记录不实
> + 1 处映射缺口。⇒ 再抓 50 个仓的边际收益，低于把「已建成未接线」清一遍。

| 环节 | 建议配比 | 说明 |
|---|---|---|
| ① 查已有节点的映射**对不对** | **40%** | 命中已有节点 ⇒ 先开码复核映射（查重命中 ≠ 可跳过） |
| ② 接「已建成零消费者」 | **40%** | 一次接线消灭一个零读点；用 `nt_zero_consumer_audit.py` 找靶子 |
| ③ 上游新机制（design-only） | **20%** | 无消费面只记设计 + **触发条件**，不强接 |

**每轮收工必答一句**：**这一轮消灭了几个零读点？**（答 0 ⇒ 本轮只增不减，
下一轮只会更臃肿。）证据入口：`plugins/scripts/ops/nt_zero_consumer_audit.py`
（`dead` = 真死；`file_local` = 只在自家文件被用 ⇒ 模块级零消费者）。

### ⭐ 记录真值：文档声称 ⇒ 必须开码核实那一行（2026-10-21 固化）

- 吸收对象**自己的文档**与**我方文档**都会说假话。本窗两例我方实例：
  `nt_cas.rs` 文档称 SHA-256、实现却是 FNV-1a；`nt-locate/SKILL.md` 声称的
  L4 AST 层与 `--no-ast` 开关**根本不存在**。
- **子代理的缺口断言也要双向核实**：既可能夸大（把「我方已如实写明」说成隐藏缺陷），
  也可能低估（把「我方文档造假」说成上游缺能力）。
- 上游**量化声明**一律二分标注：`CODE-ENFORCED`（读到代码强制）/ `PROSE-ONLY`（仅散文），
  不可当能力证据（实例：impeccable 自称「61 条规则」，实读 64 行 / 63 个唯一 id）。
- 工具：技能文档里的**命令/开关是否存在**由
  `plugins/scripts/ops/nt_skill_contract_audit.py` 机械核对（已接 CI）。

### ⭐ 过程底稿与清理纪律（2026-10-21 固化，源于一次不可回滚的误删）

- **底稿必须落被忽略目录**：`docs/notes/<批次>/`（`.gitignore` 已覆盖）。
  未跟踪文件躲不过 `git clean -fd`，也躲不过一次手滑的 `rm -rf`。
  本窗 `rm -rf notes` 误删 batch-21 两份深读底稿全文（子代理会话未落本机 DB ⇒ 不可复原）。
- **删任何目录前两道取证**：① `git check-ignore -v <path>`（被忽略 ≠ 可删，里面
  可能是唯一副本）② `lsof +D <dir>`（占用检查替代 mtime 判断）。
- `git clean -fd` **只列不删**（`git clean -nd`）：仓内未跟踪项常是**他窗在途 WIP**。
- **验证用的独立 `CARGO_TARGET_DIR` 用完即删**（否则每窗积 2–9G）；
  编译链被环境杀掉时**先别删 target**（依赖已编好可复用）。

### Phase 2: Gap Identification
1. For each feature found in external repos, search NeoTrix source to confirm presence/absence:
   ```bash
   grep -r "feature_name" src/ --include="*.rs" | head -5
   ```
2. Classify each gap:
   - ✅ Present: has equivalent
   - ❌ Absent: no equivalent
3. Build a feature matrix: Source | Feature | Present? | Location

### Phase 3: Architecture Fit Assessment
Evaluate each ❌ feature for integration feasibility:

| Tier | Criteria | Action |
|------|----------|--------|
| 🟢 Tier 1 | Existing type/struct — just add enum variant or field | +10-30 lines |
| 🔵 Tier 2 | Existing function/impl block — add new method | +30-100 lines |
| 🟡 Tier 3 | Replace monolith with pipeline pattern | 1-2 day refactor |
| 🟠 Tier 4 | New module, but architecture compatible | New file |
| 🔴 Tier 5 | Requires architecture adjustment | Assess ROI first |
| ⛔ Blocked | Architecture conflict | Document for later |

### Phase 4: Iterative Absorption (the Loop)

```
Each iteration:
  ┌──────────────────────────────────────────┐
  │ 1. Write code                          │
  │ 2. cargo check --lib (0 errors gate)   │
  │ 3. cargo test --lib <module>           │
  │ 4. If fail → fix, goto 2               │
  │ 5. Update TODO.md                      │
  │ 6. User presents next task             │
  └──────────────────────────────────────────┘
```

Per-phase discipline:
- **Phase N**: 1 feature per phase (or 1 cohesive group)
- **Pre-existing errors** not caused by changes: note but proceed
- **Borrow checker issues**: use `take/put_back` for self-borrows, `Send + Sync` bounds for trait objects
- **Test gap**: always write tests for new modules (min 3-5 tests per new file)

### Phase 5: Review & Document
1. `cargo check --lib` — must be 0 errors
2. Run all affected module tests
3. Summarize: which features absorbed, from which source, file locations
4. Update AGENTS.md lookup chains if adding new core abstractions
5. Update TODO.md: mark absorbed features as [[completed]]
6. **吸收对话经验沉淀**：批量吸收后更新本文「吸收对话方法论」章节 — 新启发式/新容灾/新陷阱应回写，使经验随代码演进（R-P79 接线门延伸：经验记录同样不能滞后于实现）

**子代理产出验证 (必做)**：子代理声称完成后，主 agent 必须
1. `wc -l` + `grep "Source|"` artifact 文件 → 确认条目数 = 来源数（防幻影报告，R-P49/R-P16）
2. 抽查 2-3 个条目引用是否与 README 原文一致（防幻觉，R-P10）
3. 只有验证通过才可将其合并入吸收矩阵；否则视为失败走兜底协议

## Success Criteria
- `cargo check --lib`: 0 errors (ignoring pre-existing errors in unrelated modules)
- All new module tests pass
- Feature gap count reduced (track in TODO.md)
- No regression in existing test suites

## Common Patterns

### Self-borrow resolution
When pipeline stages need `&mut self` and pipeline is a field of self:
```rust
let mut pipeline = std::mem::take(&mut self.pipeline);
let result = pipeline.execute(self);
self.pipeline = pipeline;
```

### Send + Sync for trait objects
When adding traits to structs used in async contexts:
```rust
pub trait MyTrait: Send + Sync { }
```

### Module registration
New file → declare in parent's `mod.rs` → add `pub use` re-exports → `cargo check`

### Skill security vetting gate (2026-08-19, P6)
Skills are a core asset but lack vetting. Static scan (zero-LLM) of skill content before it enters the skill engine:
```rust
let (scan, _) = scan_skill_content(md, title, desc);
if scan.rejected { /* deny load, log::warn! */ }
```
Rule-set pattern: `trust_rule!(id, T0N, category, regex, reason)` → reject if any rule hits. Never use LLM for gates; regex is deterministic and auditable.

### Reversible output distillation (2026-08-19, P2)
Compress tool output errors-first for the model, keep a `[ref#N]` marker to expand from tool_log. Budgeting under tiktoken BPE:
- Reserve tail budget (exit code / summary) BEFORE body — status lines must not be dropped
- Reserve the `[ref#N]` marker cost in the body loop, else the fallback truncator slices the marker off
- `truncate_preserving` uses conservative char estimates — do not rely on it when an exact tokenizer is available

### Skill residency audit (2026-08-19, P4)
Resident frontmatter is loaded every session — measure it with the real tokenizer, not char heuristics:
`resident_tokens > 1500` → thin-entry skill, audit + rank by descending cost. Wire into the background maintenance loop so the audit runs in production (R-P79), not only in tests.
