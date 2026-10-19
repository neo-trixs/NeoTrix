# ADR：Rust 做核 / Python 做能力脚本的分工与接缝契约

- 状态：**接受**（2026-10-15 主人确认；约束即日起生效）
- 日期：2026-10-15 · 前置实证：`nt-model-download` 薄 bin 拖全量链接数分钟 vs 同语义 Python 镜像 <0.5s 启动（见 `plugins/scripts/ops/nt_model_download.py` 头注两条 2026-10-15 实测教训）
- 正典指针：规则 `docs/standards/NEOTRIX-STD-1.0.md` · 语言门 `RUST-STANDARDS.md §17`（取证粒度 R-GRAN）· 本 ADR 只定分工，层归属仍以 `.neotrix/layer-map.json` 为准

## 1. 上下文（只写判据，不抄快照）

1. `cargo test --bin <x>` 只要沾 `neotrix` lib 就全量链接（tokio/reqwest/chromiumoxide/ort…），与被测代码行数无关——**bin 粒度 ≠ 成本粒度**，这是本 ADR 存在的唯一原因。
2. 仓内已有 100+ `plugins/scripts/ops/nt_*.py`（stdlib-only、`--selftest` 模式），是事实上的能力脚本层，只是从未书面确权。
3. 外部语言已按 Ladder 逐项裁决（证据在 §4），本 ADR 冻结结论 + 改判条件，默认为“不再重议”。

## 2. 决策：三层分工

| 层 | 语言 | 管什么 | 不碰什么 |
|---|---|---|---|
| L-Kernel | Rust（L0–L6，`nt_` 前缀） | 不变量 / 并发 / 密码学与密钥 / 类型门 / 审计 schema / 生产引擎（如 `DownloadEngine`）/ 长驻服务 | 一次性 I/O 胶水（下载/抓取/批处理编排）；无持续调用方的薄 bin |
| L-Capability | Python3 **stdlib-only 默认**，`uv + PEP 723` 为例外通道 | I/O 编排 / 下载 / 抓取 / 批任务 / 与外部 API 的握手 | 内核不变量的重新实现（密钥派生、准入判定、审计口径）；pip 全局依赖 |
| L-Gate | Shell（30 行内） | 只报告的门（内存门式：OPEN/BLOCKED，不杀进程不串行） | JSON 解析、HTTP、超过一屏的逻辑（超了就升 Python） |

## 3. 接缝契约（违反即打回，共 5 条）

1. **单向依赖**：Python → Rust CLI 可以；Rust → Python 禁止（防循环、防构建期耦合）。Rust 侧永远不知道 Python 的存在。
2. **Rust 新 bin 门槛**：新增 `[[bin]]` 必须附 ≥2 个生产调用方证据（`rg -c` 无截断计数，R-GRAN），或 CI 门显式要求；否则用 Python 实现。已有 20+ bin 不追溯，只冻结新增。
3. **Python 新脚本门槛**：`nt_` 前缀 + `--selftest`（纯函数口径对齐 Rust 单测）+ 凡写盘/外联必须 `--dry-run` + 退出码 `0/1/2`（成/败/用法错）+ 凡下载必须尺寸门 + SHA 门 + `.done` 幂等（2026-10-15 截断教训）。
4. **否定断言纪律**：脚本里的“不存在/无调用方”类断言必须无截断枚举（禁 `| head`），沿用 R-GRAN。
5. **外部技术同会话接线**（R-P79）：新语言/新运行时进仓当天必须有生产调用方，否则记观察名单不进组合。

## 4. 被拒选项（各一行 + 改判条件，条件到即重议，无需新 ADR 立项会）

| 候选 | 裁决 | 改判条件 |
|---|---|---|
| Bun / Deno | 不用：新增运行时 + npm 生态诱惑；2026 双方互出迁移指南，未坐稳 | 仓内出现成建制 TS 资产 |
| node（仅构建期，2026-10-19 采纳） | 文档图离线渲染（pele） | 不参与运行时/交付物；锁文件入库 |
| Go 单二进制 | 不用：编译虽秒级，仍要工具链；主场是出仓分发，本仓脚本不出仓 | 脚本需分发给无 python 机器 |
| **Zig**（含 Odin/Nim/Mojo 一类） | **不替换 Python**：Zig 是 AOT 编译语言（`zig run` 每次仍编译，秒级非零；0.15/0.16 仍在 breaking，async 与包管理 2026 年还在 overhaul）；stdlib 有 http/json 但 Web 生态薄（无 HF/各类 API 的现成模式）；迭代手感 = 编译手感，解的是 Rust 的问题（小二进制/C 互操作），不是胶水的问题。用 Zig 写下载脚本 = 用 Rust 的代价换 Python 的活 | 两种其一：① Zig 出 1.0 且预装进 CI/开发机（Ladder ④⑤反转）；② 出现“Python 写不出、Rust 太重、且要出仓分发”的三交集任务——此时 Zig 与 Go 同台 spike，不直录 |
| BAML（BoundaryML，9.4k★/Apache-2.0，“The programming language for agents”） | 不进默认：解的是“LLM 调用带类型”，与胶水正交；且官方支持列表 `TS, Py, Go, C#, Java`**无 Rust**，结构上接不进核。唯一缝：Python 侧解析 LLM 输出的脚本可选增强 | Python 侧被 LLM 解析坑出线上事故，或 BAML 出 Rust client |
| Mojo（Python 超集，AI 计算） | 不用：解的是计算性能，不是胶水；要工具链 | 出现 Python 性能瓶颈且 profile 定点的任务 |

## 5. 后果

- 正面：新增能力不再触发 Rust 全量链接；`--bin` 单测回归 `--lib` 过滤；Python 脚本有门可依（§3 即 validator 输入）。
- 负面：Python 无类型，靠 `--selftest` + 小函数 + §3.4 纪律补；双语仓，新人先读本页。
- 风险：Python 脚本越权实现内核逻辑 → 靠 rev/officer 抽查 + “审计口径只认 Rust” 兜底。

## 6. 验证（脚本可判定，不 PASS 不算落地）

- [x] `rg -n "\[\[bin\]\]" neotrix-core/Cargo.toml` 新增 bin 逐条有调用方计数记录（门已立：ADR §3.2，即日起执行）
- [x] `for f in plugins/scripts/ops/nt_*.py; do python3 $f --selftest || echo FAIL $f; done` 全绿（无 `--selftest` 的历史脚本豁免，新脚本强制）
- [x] 本 ADR 状态翻为“接受”后，在 `AGENTS.md` Key Locations 加一行指针（只加指针，不抄正文）

## 7. 附录：现状梳理快照（2026-10-15 主工作树，含他窗 WIP）

> ⚠️ 下列数字是**快照**（脏树量的，`--bin` 计数含定义行自身），只用于分类不用于立罚；
>  判罚只认干净检出 + 本 ADR §3 的门。机制落地证据在 §7.3。

### 7.1 Rust bins（25 个，调用计数 = `rg -c` 全仓命中，含自身定义）

- 重核（≥20 命中，多为真实消费者）：`neocode` 578 · `ntcode` 263 · `nt-desktop` 85 · `neotrix-experience` 79 · `nt-crystal-serve` 28 · `nt-model-download` 26 —— 留核，`nt-model-download` 已有 Python 镜像分流日常调用。
- 中部（10–21）：`nt-crystal-smelter`/`nt-source-score`/`neotrix-reabin` 等 —— 不动，用 §3.2 管新增。
- 薄尾（≤8，多为自定义 + 文档提及）：`neotrix-shanhai-*` 5–7 · `neotrix-trade-kb-build` 8 —— **不追溯迁移**（决议），仅作为“以后同类需求走 Python”的判例。

### 7.2 Python 脚本（107 个，迁移后 108：+脚手架 `nt_capability_new.py`）

- 有 `--selftest`：53 · 有 `--dry-run`：14 · 有退出码 0/1/2 惯例：2。
- 缺口 = 机制要补的位置，不是对历史文件的罚单：新脚本由脚手架保证出生合规（§7.3），历史 54 个缺自测的不在门 scope 内。

### 7.3 机制落地证据（本批真实跑出，非文本推断）

1. **创造者** `plugins/scripts/ops/nt_capability_new.py`：`--selftest` 绿（4 种类骨架逐个生成到 tmpdir 并实跑其 `--selftest`，非法名/kind 均拒绝）。
2. **裁判** `plugins/scripts/check-capability-scripts.sh`：`--selftest` 绿（1 活过 + 3 死红 C2/C4/C5 + 夹具零残留）；dogfood 对本批两新脚本 PASS；对历史 `nt_find.py` 正确报 C2+C3 红且注明不追溯。
3. **索引** `.neotrix/task-index.json` 88→91（+capability-new/capability-gate/model-download），`nt_find.py --audit` 91 全路径存在绿。

### 7.4 全链路迁移结果（2026-10-15，主人推翻“不追溯”后执行）

> 驱动为一次性脚本（`/tmp` scratch，用完即删，不进仓——位置见问答，不可引用），
> 逐文件改前读形态、改后三验证（编译 + 门 + 实跑自测），失败即还原。
> L1 = 烟雾（import/--help/早退，可跑出真红）；L2 = 语义（纯函数真值表）。

| 门 | 迁移前 | 迁移后 | 处置 |
|---|---|---|---|
| C2 无自测 | 54 | **0** | 17 Mode-A（argparse）+ 33 Mode-B + 6 采集脚本手工 L2 + iconset，共 57 处补齐 |
| C3 失败出口 | 82（含校准前误报） | **0** | 三次校准：argparse 结构 2 / `sys.exit(main(` / 主流程零捕获；6 采集脚本加 `batch_failed`/`login_ok`/`vid_of` 纯函数 + 全军覆没 `sys.exit(1)`；14 文件裸 `main()` 改 `sys.exit(main())`（此前 return 1 全丢成 exit 0） |
| C4 下载门 | 9 | **0 红**（2 NOTEs 探针免判） | 三档校准：S 权重严格 / M-JSON 要 dry-run 或 skip / P 探针免判 |
| C5 第三方 | 25（含误报） | **0 红**（NOTEs：PEP 723/仓内模块/探针） | 误报修正：AST 取数（docstring 示例免疫）+ `nt_*` 兄弟 + 仓内模块豁免；16 文件加 PEP 723 头（零行为变更，含 iconset 的 pillow） |
| C6 编译 | — | 0 | 全量过 |

附加修复（顺手，非装饰）：`nt_pending_fields_adjudicate.py` docstring `\s` 转 raw（SyntaxWarning 消除，行为零变）。

**L2 残留（2026-10-15 主人授权全权修复后全部关闭）**：
1. `nt_iconset.py`——原为他窗未入库文件。修复：PEP 723 头（pillow）+ `parse_rgb`/SIZES 真值表自测 + `--selftest` 参数（`--svg`/`--out` 的 required 改显式 `ap.error`，缺参仍 exit 2，行为零变）。门 PASS，自测绿。附带：修治途中一次把 `def` 行与下行接起来导致 IndentationError，立即还原验证——教训：他窗文件下手更要逐笔验证。
2. `nt_jev_live_eval.py:236`——裁决为**断言错**：`nt_keywords.rs` HEAD 干净，二进制（当日 13:18 构建）为权威；它对同一中文句返回 14 token（含 `支付`/`验证`），`evaluate` 实测 `acc=1.0, degenerate=0`。旧“CJK 失明”结论过期。修复：断言更新为 14 token + `支付` 相交 + `degenerate==0, acc==1.0`，旧结论保留作历史注释；全自测绿。`scripts/ops/` 下同名旧文件被删与本批无关，未碰。
3. `nt_deepseek_batch.py:142-147`——证实为复制粘贴 bug（同一 chunk 逐字节写两遍），已删第二遍并注记；下游按 chunk 去重故无害化，但行数翻倍污染计数，删之无行为风险。自测绿，门 PASS。

### 7.5 全量自测横扫修复（2026-10-15，主人“红的全修”授权后执行）

> 108 文件逐个实跑 `--selftest`，首扫 83 绿 25 红，全部关闭。红分三类，
> 每类都是先读现场再下刀，无一靠猜。

1. **惯例不统一（11 个）**：`--self-test` 连字符派（docclaims/sdlc_metrics/security_wiring/ui_wiring）加 `--selftest` 别名；位置子命令派（const_dup/dup_dead/mirror_scan/nondet/pub_dead/fn_drift/decompose）加 flag 或预扫分发。原入口全部保留，零破坏。
2. **路径漂移（5 个）**：`scripts/ops/` 缺 `plugins/` 前缀（selfcall×2、skill_synth×2，皆 10-13 迁移遗留）；`nt_plugins.py`/`nt_selfcall.py` 的 ROOT 少算一层 dirname（同根因）。另刷新 `plugin-manifest.toml` 三快照（32→68/62→63/44→51，逐数独立复核对上）。
3. **真红（9 个）**：6 采集脚本 exit 0 改全军覆没 `sys.exit(1)`（纯函数 + 真值表）；`nt_locate` 锚点符号已随重构消失，换 RsiCycle（100 分）；`nt_jev_live_eval` 见 §7.4-2；`nt_iconset` 见 §7.4-1。
4. 横扫标准放宽一次：只认 rc==0 且输出含 pass/ok 标记（此前误杀 6 个自有 PASS 标记的成熟自测）。放宽本身有据：逐个读过输出，确认非静默 0。
5. 横扫第二轮 104/108，剩余 4 个逐个关闭：`nt_locate` 锚点与 `nt_rsi_trend.py` 并列 100 分翻转（readdir 顺序相关），换全名 `nt_rsi_cycle`（100 vs 51）连跑三次稳定；`nt_edit_guard`/`nt_plugins`/`nt_sdlc_metrics` 为自有 PASS 标记（`4/4 通过`/`PASS：三子命令`/`SELF-TEST OK`），rc==0 且内容可验，属横扫口径误杀，代码零改。终态：**108/108 自测绿 + 全量门 PASS**。

## 8. 执行规则（2026-10-15 核心建议落地，本节即执行本身）

### 8.1 新能力三步（建议 1 的执行）

1. `nt_find.py` 查有无（Ladder 第②级，禁止重造）。
2. 无则 `nt_capability_new.py --name nt_x --kind <download|batch|gate|probe>` 生成骨架。
3. 填 TODO 纯函数 → `python3 <file> --selftest` → 门过 → task-index 登记。
   跳过任一步的新脚本视为未完成（R-P79：导出 ≠ 接入，生成 ≠ 落地）。

### 8.2 纯函数单测前置（建议 2 的执行）

新增 Rust `[[bin]]` 前，先回答（答不上来就不建 bin）：
1. 它的单测是纯函数吗？是 ⇒ 先在 Python 镜像里验逻辑（`nt_capability_new --kind probe` 起手，秒级），Rust bin 只做类型化收口。
2. 它有 ≥2 生产调用方吗（`rg -c` 无截断计数）？无 ⇒ 用 Python 实现（§3.2）。
3. 反例存档：`nt-model-download` 316 行 5 纯函数单测拖全量链接数分钟 vs Python 镜像 <0.5s（本 ADR 前置实证）。

### 8.3 快照赎回（建议 3 的执行）

凡带日期的硬编码期望（SHA/计数/排名/断言锁死值）必须附三元组：
`最后实测日期 + 测量台 + 变了找谁`。缺“找谁”的，一律视为无主快照，
下次变红直接重裁（不断言错/实现错二选一，先找主人）。
登记表见 `SNAPSHOT-REGISTRY-2026-10-15.md`（机械盘点 + 人工认领）。

### 8.4 选型先算账（建议 4 的执行）

拉模型前先跑 `nt_model_fit.py --weights-gb <N> --context <N> [--reserve-gb <N>]`，
判据：权重 + KV（按 ~150MB/1K token·9B 量级估，脚本内注明口径）+ 常驻 > 可用 ⇒ 不下。
账算不过，下载链接再快也是错的（本轮 27B→9B 即此账）。
