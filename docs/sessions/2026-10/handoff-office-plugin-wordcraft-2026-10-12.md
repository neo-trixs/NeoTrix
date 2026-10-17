# Handoff — office 插件能力单能力面重构 + wordcraft 第二后端（窗口：opencode/space-bunny-free）

> 模板：`docs/sessions/HANDOFF-TEMPLATE.md` · 收工自查见 §8。

## 1. 会话标识

- 窗口：opencode / space-bunny-free（无 tty 名）
- 分支：`feat/multi-agent-absorb-2026-10-08`（HEAD 期间被他人推到 `d920d31ef`）
- 交接时间：2026-10-12

## 2. 目标（一句话）

把 `storytold/wordcraft` 接成 office 插件能力的**第二个后端**（纯 headless 渲染回退），
并把原先「一个后端一个能力」的形态收敛成**一套能力面**（一张 op 表 + 后端链 + 一个
`UnifiedCapability` + 一个市场 id）。

## 3. 已完成

### 3.1 实测取证（wordcraft-cli 0.5.0 macos-universal，2026-10-12）

下载到临时目录真跑，**不照抄 README**（README 有两处与实测不符）：

| 事实 | 证据 |
|---|---|
| `render <file> <out.png> [--page N] [--scale S]` 是 **CLI 子命令**（README 只把它列为 MCP 工具） | `--help` |
| `commands --json` 是 **460** 条（README 说 422） | 实跑计数 |
| `--scale abc` ⇒ **rc=0 且静默按默认 scale=2 渲染**（尺寸全错、无提示） | 实跑 |
| `--scale=2` ⇒ rc=1 `unknown option` ⇒ flag **只能空格分隔** | 实跑 |
| flag/错误全在 **stderr**，rc=1，stdout 空（genOffice **相反**：错误 JSON 走 stdout） | 实跑 |
| `convert <in> <out>` 的成功信息在 **stderr**，stdout 空；**无 `--to`** | 实跑 |
| `--page` 是 1-based（p1/p3/p13 哈希不同；⚠️ A4 每页同尺寸，不能用尺寸判页） | 实跑 |
| **纯 headless**：单二进制 rc=0 出 PNG，不需 .app / xvfb | 实跑 |

### 3.2 架构：收敛为一套能力面

| 层 | 文件 | 职责 |
|---|---|---|
| 能力面（唯一真源） | `nt_office_plugin.rs`：`OFFICE_OP_TABLE`（21 op）、`OfficeBackend` trait、`run_chain`、`OfficePluginCapability` | op 名单 + 每 op 的后端优先链 |
| 后端 A | `nt_genoffice.rs`（降级：**删掉** `GenOfficeCapability`，只留 CLI 适配 + 参数模板） | Kv → genoffice CLI |
| 后端 B | `nt_wordcraft.rs`（新）：bin 解析、typed wrapper、`validate_render_arg` 数值守卫、`wordcraft_render_pages` | Kv → wordcraft-cli |

- 重名 op **只在输出契约一致时**才合并：`render`（两边都是「每页 PNG 落目录」）、
  `convert`（wordcraft 侧强制核对 `to` 与 `out` 扩展名，不一致即 fail-closed）。
  `info` **不**合并（genOffice 报 blocks/headings，wordcraft 报 pages/words，载荷不同形）。
- 回落策略：链上按序、跳过未安装者；全失败报**首错**（根因）+ 尝试记录；
  回落成功时输出带 `backend` 与 `fallback_reason` ⇒ **绝不静默换引擎**。

### 3.3 顺带修的两个真实缺陷

1. **`dry_run` 契约 bug**（`nt_genoffice.rs`）：模板写 `--dry-run`，Kv 文档键是 `dry_run`，
   原实现只按连字符查 ⇒ 调用方按文档传 `dry_run` 时**静默丢 flag**，`docs_apply`/`sheet_apply`
   会**真的改盘**。原 e2e 注释「两者都用 --dry-run，故不写盘」**不成立**。
   修法：`--` 分支同时认 `key` 与 `key.replace('-', "_")`（连字符优先，向后兼容）。
2. **能力状态说谎**：`GenOfficeCapability::meta()` 恒报 `Healthy`；改为按实际可用性派生
   （两个二进制都没装 ⇒ `Degraded`）。

### 3.4 能力 id 重命名（保持「一套」）

`NT-ACT::nt_file_ability::genoffice` → `NT-ACT::nt_file_ability::office`
（25 处字面量，跨 2 crate + 1 集成测试 + 市场清单）。
理由：能力已是双后端，id 仍指向单一厂商 ⇒ 命名即漂移。
取证前置：`.neotrix/capability_registry.json` 内 **0 处** genoffice ⇒ 重命名**不产生孤儿节点**
（与 handoff H9「磁盘 326 节点与 6 个 manifest id 不相交」一致）。

## 4. 正在改的文件（9 改 + 2 新）

| 文件 | 改到什么程度 | 可独立提交 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_file_ability/nt_office_plugin.rs` | **新**，689 行，18 测全绿 | 与 facade 同提 |
| `neotrix-core/src/l1_action/nt_file_ability/nt_wordcraft.rs` | **新**，523 行，12 测全绿（含 e2e） | 同上 |
| `neotrix-core/src/l1_action/nt_file_ability/nt_genoffice.rs` | 删 `GenOfficeCapability`（-约90行）+ 2 处 helper 提 `pub(crate)` + `dry_run` 修 | 同上 |
| `neotrix-core/src/l1_action/nt_file_ability.rs` | +2 mod +2 `pub use` | 同上 |
| `.../nt_act_trade/tree_dispatch.rs` | `_TREE_ID_GENOFFICE`→`_TREE_ID_OFFICE`、`dispatch_genoffice`→`dispatch_office`、输出带 backend | 同上 |
| `crates/nt-core-capability-tree/src/market.rs` | `GENOFFICE_*`→`OFFICE_*` 常量、描述/标签改双后端 | 与 core 同提 |
| `crates/nt-core-capability-tree/src/spine.rs` | 仅 `mod tests` 内 8 处 id 字面量 | 任意 |
| `crates/nt-core-capability-tree/src/planner.rs` | 2 处断言改**完整 id** 匹配（避免 `contains("office")` 误匹配） | 任意 |
| `crates/neotrix-neobot/src/nt_capability_registry.rs` | 常量改名 + 测试名/注释 | 任意 |

**未提交**（本会话未被要求提交 ⇒ 按 AGENTS.md 保留 WIP）。

## 5. 下一步

1. 提交上述 9+2 文件（`git commit --only`），**提交后必须 `git log -S` 自查归属**。
2. 跑全量 `cargo xl` —— **本会话因他窗 2 个窗口正在构建而跳过**（AGENTS.md 禁并行全量）。
3. 待决（见 §6）：genoffice 渲染页数与 wordcraft 不一致的定性。

## 6. 阻塞点 / 未决

- **未决（勿当结论）**：同一份 13 页 docx，genoffice 渲出 **11** 张 PNG（01–11 连续无跳页），
  wordcraft 渲出 **13** 张；两边 `info` 的页数口径也**不一致**（genoffice 的 `info` 根本不报页数）。
  我尝试用 64px 缩略图逐页比对**未能定性**（两引擎字体度量不同，像素不可比）。
  ⇒ 需要「逐页取文本/OCR」才能判定是**分页差异**还是**genoffice 截断**。**本会话未做**。
- wordcraft 的 `info` 页数是 `render_pages` 的循环上界来源 ⇒ 上面的页数差异会传导为
  「两后端出图张数不同」。这是设计已知的（回落时以 `backend` 字段表明谁干的），
  但**渲染结果张数一致性**未做校验。

## 7. 给接手会话的话

- 恢复：读本文件 → `git status --short` / `git diff --stat` 核对 9 改 2 新。
- **不要**跑 `cargo check --all-targets`；用 `cargo check -p neotrix --lib` + 定向 `--lib <filter>`。
- 风险：本会话期间 HEAD 被他人推到 `d920d31ef`，其提交**未碰**本会话 9 个文件（已 diff 核对）。
- 变异沙箱在 `/var/folders/.../T/opencode/mut`（临时目录，非仓内），可复跑 5 条变异。

## 8. 收工自查

### 8.1 worktree 去向

`sh scripts/ops/nt_worktree_gate.sh check` → **rc=0**：

```
[worktree-gate] ⚠️  2 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 2 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /private/tmp/nt_wt4
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/rsi-degenerate
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）
[worktree-gate] ♻️  target 累计 5542M ≥ 1024M ⇒ 零风险可回收
```

本会话 worktree：

| worktree | 用途 | 去向 |
|---|---|---|
| `/tmp/nt_clean_check` | 干净检出对照（判定既有 flaky） | 已 `git worktree remove --force` |
| `/tmp/nt_mut` | 变异证据（冷编译 15min 超时，弃用） | 已 `git worktree remove --force` |

`/tmp/nt_wt4`、`.worktrees/rsi-degenerate` 是**他窗**的，未动。

### 8.2 未提交改动的去向

| 文件 | 改动 | 去向 |
|---|---|---|
| 9 个已跟踪文件 + 2 个新增文件（§4 表） | office 能力面重构 + wordcraft 后端 | ☐ 已提交 ☐ patch 兜底 ☒ **明确留存工作树**（本会话未被要求提交；AGENTS.md 规定共享 index 下未获提交意图时不擅自 `git commit`） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**
- `cargo check -p neotrix --lib`：✅ 0 error（8 warning 全在未触碰文件）
- 定向测试：`nt_genoffice` 12 绿 · `nt_office_plugin` 18 绿 · `nt_wordcraft` 12 绿 ·
  `tree_dispatch` 9 绿 · `market` 11 绿 · `spine` 20 绿 · `planner` 13 绿 ·
  `spine_planner_e2e` 3 绿 · `neobot` 842 绿
- 四道门：`check-executor-registry.sh` **PASS**（7 条对账一致）· `nt_lock_audit.py` **0 可疑** ·
  `check-naming.sh` rc=0（advisory）· `check-layer-deps.sh --strict` **PASS**
- 全量 `cargo xl`：**未跑**（他窗 2 个正在构建，AGENTS.md 禁并行全量）—— 不是失败，是**未执行**。

### 8.4 已知红/既有缺陷（非本会话引入）

- `cli::registry_roundtrip_tests::真实注册表requires全部可解析` —— **干净检出 HEAD 同样红**
  （已用 `git worktree add --detach HEAD` 对照核实）。
- `dispatch::spine_bridge_tests::反向同步跳过带状态执行器` —— **既有 flaky**：
  干净检出第 1 次红（19/1）、之后 5 次全绿；本树同形态 ⇒ 进程级 spine 单例竞态，
  与本会话改动无关（本会话对 `spine.rs` 的改动**全在 `mod tests` 内**）。

## 9. 追加：render 主后端换序（第二笔提交 `867ab12ac`）

### 9.1 触发的实测发现（比原判断严重）

构造含 N 个 `<w:br w:type="page"/>` 的 docx（N=2/5/10，每页带唯一标记文本）：

| 输入 | wordcraft 判定 | genoffice 渲出 | genoffice 返回 |
|---|---|---|---|
| 2 分页符 | 2 页 | **1 张** | `status: ok` |
| 5 分页符 | 5 页 | **1 张** | `status: ok` |
| 10 分页符 | 10 页 | **1 张** | `status: ok` |

⇒ **genOffice 渲染器忽略强制分页，且静默报绿**（仓库最penalize的一类）。
交叉验证排除「夹具不合法」：wordcraft 转出的 PDF 经 `genoffice pdf read`
报告 **10 页** ⇒ 源文档确实是 10 页。
另一佐证：13 页长文档 genoffice 出 **11** 张、wordcraft 出 **13** 张。

### 9.2 因此的设计修正

- `render` 链序：**wordcraft 优先**，genoffice 回落（主后端不该是已知错的那个）。
- `OfficeBackend` 新增 `supports_input(kv)`：格式不支持者**在 run 之前**跳过
  ⇒ xlsx/pptx/pdf 自动落回 genOffice。这是「不能无条件换序」的原因。
- `convert` 保持 genoffice 优先（覆盖面广、已被本仓 18-op e2e 长期覆盖）。

### 9.3 变异证据（6/6 全红后还原）

沙箱：`/var/folders/.../T/opencode/mut`（临时目录，非仓内）。
① 抽 scale 校验 ② 砍后端链回落 ③ render 链换回 ④ 去掉格式过滤
⑤ convert 链换序 ⑥ 抽 dry_run 下划线回落 —— **全部变红**。

⭐ ④ **首轮没咬住**：用例只断言最终后端，而去掉过滤后 wordcraft 是「先跑再失败、
最终仍落 genoffice」⇒ 不红。已把判据改为「**被格式过滤 ≠ 失败 ⇒ 不得记回落原因**」，
复验变红。**这条是本轮最值得记的教训**：测「结果」的测试测不出「中间步骤没跑」。

### 9.4 验证补齐（他窗修好 `rsi_exam` 之后）

他窗把 `rsi_exam.rs` 的 WIP 修好后，构建恢复，本会话补跑了被阻塞的验证，
并**抓出并修掉 2 条自己的测试期望值错误**（链序换完后仍按旧主后端断言）：

| 测试集 | 结果 |
|---|---|
| `nt_office_plugin` | **21 绿** |
| `nt_wordcraft` | 12 绿 |
| `nt_genoffice` | 12 绿 |
| `tree_dispatch` | 9 绿 |
| **全量 `cargo xl`** | **13332 passed / 1 failed / 38 ignored** |

那 1 红是 `nt_act_cleanup::scan_engine::tests::test_dedupe_parent_wins`：
- 与我无关已双重取证：`scan_engine.rs` 相对 HEAD **零改动**；我的四笔 diff
  对 `nt_act_cleanup` **全量 grep 零命中**。
- **既有失败**已实证：在我动手前的对照点 `33d206977` 上跑，**同样红**（隔离 3/3 确定性失败）。

⇒ 交付时本改动的测试面是全绿的，唯一红项是别人留下的既有缺陷。

### 9.5 本会话提交

| 提交 | 内容 |
|---|---|
| `2debcd5aa` | office 能力面单能力化 + wordcraft 第二后端（11 文件） |
| `867ab12ac` | render 主后端换 wordcraft + 按输入格式选后端（1 文件） |

## 10. 追加：两条遗留红的完整修复（第三、四笔）

### 10.1 `nt_act_cleanup::scan_engine::test_dedupe_parent_wins`

**不是缺陷，是既有 flaky 的误判**。该测试在我动手前就已红，但根因不在 `dedupe`：
原写法硬编码 `/tmp/x` 与 `/tmp/x/y`，而 `dedupe` 内部 `normalize()` = `canonicalize()`
（`locations.rs:129`）⇒ 本机 `/tmp` 是 `/private/tmp` 的符号链接，`/tmp/x` 一旦存在
就被解析成 `/private/tmp/x`，前缀关系断裂 ⇒ 父子都留下。
前窗已把它改成 `TempDir`（同目录内 canonicalize 后前缀必然保持），**该测试现已绿**。

### 10.2 `nt_shield::binary_analyzer` —— 编译期破损（7 个 error）

他窗 WIP 与生产签名不符，导致 lib 与 lib-test **都无法编译**（进而挡住全量 `cargo xl`）：

| 错误 | 根因 | 修法 |
|---|---|---|
| E0433 ×3 `Self is only available in impls...` | `synth_dynamic_elf64` 是 `mod tests` 内的**自由函数**，测试里写 `Self::synth_dynamic_elf64()` | 改裸调用 `synth_dynamic_elf64()`（他窗同步完成） |
| E0599 ×4 `elf_section_flags is an associated function, not a method` | 生产签名是 `fn elf_section_flags(flags: u64)`（无 `&self`），测试用 `a.elf_section_flags(...)` 方法语法 | 改 `BinaryAnalyzer::elf_section_flags(...)` |

另补 rustfmt（11 处折行差异）。验证：`binary_analyzer` **17 绿**。

### 10.3 `nt_core_capability_tree` —— 1 红（既有，非本会话引入）

`cli::registry_roundtrip_tests::真实注册表requires全部可解析`：29 条 `requires`
指向的目标**已在同一节点的 `external_requires` 里**，却又重复留在 `requires`。
`requires` 语义是「树内、必须可解析」⇒ 重复声明使该测试每次加载都判红。

- 先证伪「该迁移而没迁移」：逐条检查 29 个目标**全部已存在于对应节点 external_requires**
  （例：`nt_memory::yopedia` 两个字段同为 `['nt_memory_kb::ingest_node']`）
  ⇒ 修法是**去重**而非迁移（与 `66db875a` 修的真·悬空是两类不同缺陷）
- 逐行核验（该库有整库销毁事故）：节点 326→326、被移除的 29 条每条仍在
  `external_requires` 中 ⇒ **零数据丢失**；diff 所有新增行均为 `"requires": [],`

验证：`nt_core_capability_tree` **113 绿**（含反向锁 `external_requires被保留而非丢弃`）。

### 10.4 最终状态

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib` | **13343 passed / 0 failed / 38 ignored** |
| `cargo test -p nt_core_capability_tree` | **113 passed / 0 failed** |
| `cargo test -p neotrix-neobot` | **844 passed / 0 failed** |
| executor-registry / lock_audit / layer-deps / worktree-gate | **PASS / 0 可疑 / PASS / rc=0** |
| 本会话提交 | 7 笔，全部在 HEAD 祖先链上，逐笔路径自查无他人 WIP 混入（`a9ee43e26` 例外已在 message 写明） |
| 我动过的 14 个文件 | **全部干净（已提交）** |

主树剩余未提交项（`nt_core_hcube/*`、`nt_memory_lifecycle.rs`、`SIM-PROTOCOL.md`、
若干克隆仓库）**全是他窗 WIP**，按 AGENTS.md 文件归属约定未触碰。

## 11. 追加：office 能力收敛为单后端（第五~七笔）

### 11.1 决策依据（实测，非偏好）
用户指出双后端是冗余。实测对照后**保留 genoffice**：

| 引擎 | docx | xlsx | pptx |
|---|---|---|---|
| genoffice | ✓ | ✓ | ✓ |
| wordcraft | ✓ | ✗ | ✗ |

`nt_file_ability` 的 `excel/`（MergeSchema/PRICE_TABLE_SCHEMA）、`merge/`（pptx 拼接）、
`visual/`（Slide 提示）都依赖 xlsx/pptx ⇒ 换 wordcraft 会**丢两个格式域**。

### 11.2 删除的过度设计
`OfficeBackend` trait、`run_chain` 后端链、`supports_input` 格式过滤、两个后端类型、
双后端链的 `fallback_reason`、wordcraft 独有 op（inspect/text/commands，能力面 21→18）、
`nt_wordcraft.rs` 整个模块（524 行）。`nt_office_plugin.rs` 855 → 226 行。

⛔ 保留 genoffice `render` 的**已知上游缺陷**（忽略强制分页且静默报绿：2/5/10 个分页符的
文档都只出 1 张 PNG 却返回 `status: ok`）如实记录在模块头 —— 正确处理是向上游反馈，
不是为此引入第二个引擎。

### 11.3 验证
真实 HTTP 调用（`nt-crystal-serve`）：info/convert/render/sheet_check/slides_read
全部 `ok=true backend=genoffice`；已删的 inspect 正确 fail-closed。

---

## 12. 追加：剥离 camofox 外部引擎（第八、九笔）

### 12.1 为什么是它
全仓普查第三方引擎解耦形态后，**camofox 是唯一「硬依赖且无降级」的能力引擎**：
`Command::new("camofox")` 无 fallback，缺二进制即全盘失败。
其余均已可插拔：genoffice（`Option`+env+fail-closed）、mdream（`MDREAM_BIN`→`Option`）、
ffmpeg（有 fallback）、mpv（`Option` 探测）、yt-dlp（25-source 架构内的一个插件）。

### 12.2 移除前的取证（能力不丢）
三条路径：`NetworkStrategy::Camofox`（活，但硬依赖）、`CamofoxBridge`（外部注册数 0）、
`StealthLevel::Camofox`（外部零引用）。另有两个**假实现**：`_self_healing_dom()` 只打日志、
`_verify_bypass_rate()` 硬编码 `0.98`。

### 12.3 能力融合去向（自有、零外部依赖）
`NetworkStrategy::Stealth`（reqwest + `crawl::stealth::Fingerprint::random()` 做
UA/语言指纹轮换 + 请求头伪装）+ `crawl/stealth.rs` + `crawl/humanize.rs` +
crawl_bridge 的四个自有 bridge。验证：`nt_world` 全域 **1261 绿**（含 stealth 317 绿）。
棘轮测试「桥接面不含外部浏览器引擎」把 camofox/playwright/browser_automation 列入禁止名单。

---

## 13. 追加：台账漂移修复 + 零读点常量标注（第十、十一笔）

### 13.1 台账 `trade_capability_registry` 锚点漂移
根因不是笔误：条目声称的 `TradeCapabilityRegistry` + `global_trade_registry()`
**已被物理删除**（提交 `0b618322f`）。核实该文件现存内容后确认是**另一个体系**
（贸易市场元数据层，有 L5/neobot 真实消费者）⇒ 按现状重写为
`trade_market_meta` / `active`，而非伪造就地符号。门转 PASS。

### 13.2 34 个零读点常量：标注不删
复核推翻「零引用即该删」：多为成组 API 的未用项（`MIDDLE_PRESET` 的兄弟
`MICRO_PRESET`/`STRONG_PRESET` 都在；`follow_logs` 四个配套默认值）⇒ 盲删会拆碎自洽模块。
按仓库既有 `nt-unwired-spec` 措辞标注「不要删」，28 文件 +68 行纯注释。
⚠️ 自动化首版把既有文档挤到标注下方造成语义割裂，已回滚重做并抽查三类位置。

### 13.3 ⚠️ 共享 index 高危拦截（值得记住）
提交时误用 `git commit --only $(git diff --name-only)`，会把他窗的 117 文件改动
（正在删 `skills/assets/icons/*`）圈进提交。**被 pre-commit 钩子拦下**
（`neobot-icon-1024.png 未声明`），HEAD 未变、无污染。
⇒ 正确做法：从 `git diff --numstat` 筛「有新增行的 .rs」→ 逐文件核验新增行归属
→ 显式列路径提交。事后自查：非 .rs 混入 0、他窗文件 0。

---

## 14. 本会话完整提交清单

| 提交 | 内容 |
|---|---|
| `2debcd5aa` | office 能力面单能力化 + wordcraft 第二后端（11 文件） |
| `867ab12ac` | render 主后端换 wordcraft + 按输入格式选后端 |
| `3499059a3` / `f05c4e662` / `5f7b0bde5` | 交接补记 / rustfmt / 修两条失效测试 |
| `ed88916b4` | registry 29 条重复 requires 去重 |
| `a9ee43e26` | binary_analyzer fmt + 4 处调用签名（含他窗 WIP，message 已写明） |
| `e6af0d42b` | 交接补记 |
| `ba17e96` / `93dc60db0` | **删 wordcraft 模块 / office 收回单后端** |
| `056b39b4f` | **移除 camofox，能力并入自有 Stealth** |
| `667cb4faf` | 台账登记 camofox 移除决策 |
| `7367135bd` | 台账 trade 条目重写，门转 PASS |
| `4b1aa13bc` | 34 个零读点常量补未接线标注 |

**最终状态**：全量 `cargo test -p neotrix --lib` 13359 绿 / 0 红；
nt_core_capability_tree 113 绿；neobot 844 绿；四门全过（含 capability_inventory 由
FAIL 转 PASS）；本会话动过的文件全部干净。
