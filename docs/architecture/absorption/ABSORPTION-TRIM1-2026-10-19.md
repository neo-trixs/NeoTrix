# trim-1 深熔炼 — 2026-10-19

> **输入**：`https://github.com/caveman-ai/trim-1`（用户提交）。**方法**：URL-only 熔炼（NTS-B10）——
> 零克隆、raw 取证、化为已有优先。**证据快照**：`/tmp/trim1/`（README 105 行 + LICENSE 11358B +
> `trim.go` 287 行 + `features.go`/`model.go`/`bm25.go`，2026-10-19 抓取）。
> **本仓 file:line 全部于本会话逐条实核**。同日另源：`xerj` → `ABSORPTION-XERJ-2026-10-19.md`。

---

## §1 源身份与许可

| 项 | 值（2026-10-19 抓取） |
|---|---|
| 仓 | `caveman-ai/trim-1` |
| 语言 / 许可 | Go（**纯标准库，模型内嵌**）/ **Apache-2.0**（raw `LICENSE` 直读，11358B Apache 文本） |
| 星 / 创建 / 推送 | ★157 / 2026-10-14 / 2026-10-14（极新；自创建无新提交） |
| 认知定位 | **查询感知的行级上下文压缩器**：给一段上下文 + 当前提问，返回原上下文自己的行（顺序不变），删除处留一行短标记；**从不重写/概括任何行** |
| 其他 | 模型卡 HF `caveman-so/trim-1`；是 Caveman（`JuliusBrussee/caveman`）的内嵌模型；`model.go` 内含 Go `math.Exp` 的 BSD 副本（`LICENSE-go`） |
| 登记 | repos.csv **本轮补录**（此前未登记；不在 trendshift 榜——2026-10-19 检索）；LICENSES.md 已录（今日第一批追加段） |

## §2 机制清单（CODE-ENFORCED —— 已读 `trim.go` 全文 + `features/model/bm25` 结构）

**A. 选留语义（`trim.go`）**
- `Compress(context, query, opts)`（L96）：命中守卫则原样返回；否则打分→按 Policy 选行。
- 打分：内嵌 GBDT 森林逐行出 keep 概率（`Score` L135-148：空行得 0；`model.go:140 forest.probability`）；特征 = **每行 67-float 行**（trim.go L24 注释 + `features.go:114 LineFeatures`，特征名单 L16-28：`bm25/bm25_norm/bm25_rank/bm25_win_sum/cover_win_sum/bm25_tail_norm`、`indent/indent_delta/block_start/header_dist/header_bm25/header_cover`、`nb_bm25_max/mean`、`prev/next_bm25`、`q_words/q_terms/q_found/ctx_bm25_max` 等）；BM25 实现 `bm25.go:19`，query 尾段单独 BM25（`features.go:129,133` + `queryTail` L480）。
- `Policy`（L33-58）：`Floor` = **相对阈值**（相对本上下文最高分行——注释明说「绝对阈值对长文剪太狠」）；`TopK`≥3（「输出永不只剩标记」）；`Context`=±1 邻行；`Headers`=缩进栈上的包围头 + section 开头行；`Gap`=短洞填充（空行洞总是填，「标记的开销≈被填的行」）。
- 三档操作点（L62-64）：`conservative` Floor=0.0035 / `balanced` 0.008（默认）/ `aggressive` 0.035，其余参数同。
- 渲染（L259-280）：**逐行 verbatim**；每个被删区间一行标记 `… N line(s) …`（`marker` L282-287）；输入结尾有 `\n` 则输出同样（L154-176）。

**B. fail-closed 守卫（L110-129，完整串）**
未知 point / 空 query / `<2000B` / `>8MiB` / `>200k 行` / **上下文里已存在 marker 行**（`markerLine` 正则 L191 `^[ \t]*… \d+ lines? …[ \t\r]*$`，防歧义）/ Score 失败 / **删除量 <10% 字节**（"cut below the minimum"）⇒ 一律原样返回 + 一行原因。CLI 缺参/未知 point exit 2（README L88-89）。

**C. 确定性与测试（README + 代码结构）**
- 「Deterministic. No sampling and no randomness」（README L19）；无网络、无运行时文件。
- `TestPredictionParity`：Go 树求值 vs 训练库预测**逐位对齐**；`TestGolden`：样本日志全输出钉住（README L97-99）。

**D. 自述数字（PROSE-ONLY，未复现）**
1.2MB / 712 棵树 / 单核毫秒级 / 0 GPU（README L17-18 等）；HF 模型卡含 benchmark 与 limits。

---

## §3 四字段熔炼矩阵（file:line 均为本会话实核）

| # | Source pattern | 我方映射节点 | 判定 | 证据 / 说明 |
|---|---|---|---|---|
| 1 | **行级、查询感知**选留（verbatim + marker，任意位置留行） | 最近邻：`l1_action/nt_core_llm/mod.rs:87` `truncate_preserving`（**头截断**：`&text[..i]` 单调回退，保 UTF-8 边界与 token 口径，**无查询感知、无 marker**）；包级：`l5_cognition/nt_core_context/nt_core_smart_context.rs:1-30`（触发词按需装载 + pinned 主记忆 + salience 剪枝，**包粒度非行粒度**） | **对照（不同轴）+ 路线图轻记** | 我方压缩栈在「包级/预算级」；行级查询感知面缺（检索级结论）。将来若做 tool-output 压缩可回访 |
| 2 | fail-closed 多重守卫 | 生产先例：`bin/nt_crystal_serve.rs:16-17`（上游全空 → **拒绝启动**）、`:517-518`（失败一律 `ok:false` 分类原因，**绝不以空结果冒充成功**）；`grep 'fail.closed'` 命中 6 个生产文件（2026-10-19） | **强化**（纪律已立，二处生产实锚） | 错误路径纪律 |
| 3 | 「已有 marker 即拒绝」（完整性/歧义防伪） | `RUST-STANDARDS.md §17.11`（截断的 grep 不能支持「不存在」断言）+ AGENTS.md 证据粒度章（R-GRAN） | **强化**（同精神，我方在取证层已立规） | 取证纪律 |
| 4 | `TestPredictionParity` 逐位对齐 / `TestGolden` | AGENTS.md「**新门必须先证明自己会失败**」（变异证据纪律）+ 仓内含 golden 测试先例（如 `l2_perception/nt_core_hcube/fhrr_vsa.rs`，grep 在案） | **强化**（同族纪律在册） | 测试纪律 |
| 5 | 保守 char 估算的自觉（不当 token 记账用） | `l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs:152` 注释：不能依赖 `truncate_preserving`——其内部用保守 char 估算 | **强化**（两方独立同判） | token 记账 |
| 6 | `trim.Score` 导出逐行 keep 概率（可自选阈值） | **无对应物**（检索级：我方压缩面无逐行可解释打分导出） | **对照** | 路线图轻记 |

**判定统计：强化 ×4 · 对照 ×2**（其中 2 条带路线图轻记）；**零取码、未接线**。
`truncate_preserving` 消费面实核：`l1_action/nt_io/nt_io_provider/health/context_budget.rs:12`（import）、
`l1_action/nt_core_task_dispatcher/nt_dispatcher_core.rs:955,983`（调用点）。

## §4 边界声明（记录真伪）

1. **已读范围**：`trim.go` 全文 287 行（CODE-ENFORCED 主体）+ `features.go`/`model.go`/`bm25.go` 的
   函数结构（grep 定位）；**未读**：模型数据本体（内嵌格式未核）、`cmd/trim` CLI 实现、HF 模型卡正文。
2. **PROSE-ONLY**：712 trees / 1.2MB / 毫秒级 / 7ms per 5k tokens / benchmark 数字 —— 全部 README 自述，未复现。
3. **未运行其代码、未取码**；「7 ms」等性能声明与真实 tokenizer 口径无关（其 token 记账亦为估算）。
4. 「输出永不只剩标记」TopK≥3 等设计动机均来自代码注释原文，非推断。

## §5 落账

- **repos.csv**：本轮补录（`user-submitted` 行，随 USER-BATCH-9 补录段一并写入）。
- **LICENSES.md**：已录（2026-10-19 第一批追加段，Apache-2.0）。
- **KB**：1 条 `repository` 节点经 `neotrix-experience absorb-node` 写入（收据见交接记录）。
- **本文档**：`docs/architecture/absorption/ABSORPTION-TRIM1-2026-10-19.md`。
