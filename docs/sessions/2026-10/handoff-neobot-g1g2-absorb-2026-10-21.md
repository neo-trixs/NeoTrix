# 交接：neobot G1/G2 隔离与声明式策略 + 对标吸收批次（2026-10-21）

> 时间：2026-10-21 16:20 CST（`date` 实测）　窗口：neobot 真窗窗（续）
> 主交接件：`docs/sessions/2026-10/handoff-neobot-pet-openui-2026-10-19.md`（§3.26–§3.30 已在其上）⇒ **本件是它的续篇**，§3.31 起请写回主件或在本件续写并注明。
> 依据：`docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（外部吸收）；`RUST-STANDARDS.md §17.11`（取证粒度）；`AGENTS.md`（收工义务、归属边界）

## 1. 本轮**做完**的（每条带判据）

### 1.1 G1 工具执行隔离（子代理 A 交卷，本窗验收）

- 新文件 `crates/neotrix-neobot/src/nt_tool_exec.rs`：`jail_ok`（canonicalize + 最近已存在祖先判定）、`jail_violation_reason`、`scrubbed_env`（白名单 + HOME/TMPDIR 指向工作区）、`SCRUB_TMP_DIR`；模块头写明「不是容器/沙箱」与回访条件。
- 接线（`crates/neotrix-neobot/src/nt_agent.rs`）：bash 走 `scrubbed_env`（临时目录建在工作区）；read/write/edit 过路径 jail；`require_in_workspace` 越界 ⇒ `Denied{workspace-jail}` + 落 `store.record_audit` 审计行。
- 残留缺口（A 自报，诚实保留）：bash **命令面**里的绝对路径仍可碰宿主（牢笼只管路径参数）；TOCTOU；MCP server 是独立进程不经洗白；`read_image` 仍是词法 jail。

### 1.2 1.3 MCP 的 image 块进多模态（子代理 A 交卷）

- `crates/neotrix-neobot/src/nt_mcp_bridge.rs`：`call_mcp_tool` 签名变更（加 `workspace`，返回 `McpToolOutcome{text,image,is_error}`）；产物落 `<workspace>/.neotrix-mcp`；`first_image_part` 走 `nt_vision::load_image`。
- `nt_agent.rs`：MCP 分支挂 `ToolOutcome.image`（引擎非视觉则不挂并明说）。
- 进程级判据：`plugins/scripts/ops/nt_neobot_mcp_e2e.py` 新增 A4 格（image_url 部件 + base64 data URL），桩回 image 块；`cli_env` 加 `NEOBOT_VISION=1`。
- 变异证据（门会红）：摘掉 write 路径 jail ⇒ 区外文件真被覆写；`first_image_part→None` ⇒ 两个图像测红且 e2e **只** A4 红；HOME 不改写 ⇒ env 测红。

### 1.3 G2 声明式策略（子代理 B 交卷 + 本窗接线）

- 新文件 `crates/neotrix-neobot/src/nt_policy.rs`：`PolicyRulesFile`/`PolicyRule`/`RuleEffect`/`RuleContext`/`evaluate_rules`/`evaluate_rules_for`/`apply_rule_decision`；规则文件落在 `data_dir/policy_rules.json`（`POLICY_RULES_FILE`）。
- 四条语义：deny 先于 allow；**缺规则许可为零**（文件在但没命中 ⇒ Ask，不是 Allow）；**坏规则拒绝而非放行**（读不到/解析失败/无匹配维度 ⇒ 整层 Ask）；无规则文件 ⇒ 本层不介入（返 None）。
- **本窗接线**（`nt_agent.rs` 的 `gate()`，紧接 `evaluate_policy(&ctx)` 之后、Plan 档之前）：
  `decision = crate::nt_policy::apply_rule_decision(decision, crate::nt_policy::evaluate_rules_for(&config.data_dir, &ctx));`
  合并单调（deny > ask > allow）⇒ 规则层能把「本来允许」提成 Ask/Deny，但**不能**绕过档位判级的硬门。
- **本窗补的端到端单测**：`policy_rules_overlay_denies_base_allowed_call`（`nt_agent.rs` 测试模块）——无规则文件 ⇒ 仍是 Allow；写入 `{"rules":[{"id":"no-echo","tool":"bash","command_prefix":"echo","effect":"deny"}]}` ⇒ 同一条调用必须 Deny 且拒因带规则名 `no-echo`。

### 1.4 验收输出（干净检出，非主树）

```
# git worktree add --detach <tmp> HEAD，拷入 nt_agent.rs / nt_policy.rs / nt_mcp_bridge.rs / nt_tool_exec.rs
# 并在干净 lib.rs 上只加一行 `pub mod nt_tool_exec;`
$ CARGO_TARGET_DIR=<tmp>-target cargo test -p neotrix-neobot --lib
test result: ok. 1284 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 9.99s
RC=0
```

### 1.5 对标吸收：replica-skill 记录（子代理 E 交卷，**未提交**）

`docs/architecture/absorption/ABSORPTION-REPLICA-SKILL-2026-10-21.md`（280 行）：许可 MIT（raw 核到全文）、十一件 skill 清单、`features.csv` 加权对等分口径（must3/should2/could1、partial=0.5、skip 与 original=no 排除、最弱区域优先）、`--fail-under` 退出码、imgdiff 布局分**故意忽略颜色**、clean-room 与引用纪律；我方对位（`nt_skills.rs` 技能只给指令参考、**不扩展能力面**；扩展面在 `nt_plugins.rs` 的 manifest，默认 deny）；决策三档；TODO 建议 4 条（见 §4）。

### 1.6 一个硬事实（E 实测，值得接手窗先看）

**neobot 技能正文目前没有出口**：`read_skill` 只取 name/description、`skills_context_line` 只给一行摘要、`cmd_skill_show` 只印 name/path/desc；而 `nt_skills.rs` 段头文案承诺「细则用 bash 跑 `neobot skill show <名>` 取」⇒ **承诺与实现对不上**。另：`description: >-` 块标量在我方两套解析器下退化成字面量 `">-"`（replica-skill 的 SKILL.md 正是这种写法 ⇒ 装进来会静默退化）。

## 2. 本轮**没做完**的（接手窗从这里接）

| # | 事项 | 已有的料（接手窗不用重查） | 缺什么 |
|---|---|---|---|
| 1 | **shuttle 吸收记录** | 许可 **Apache-2.0**（raw `LICENSE`，© 2022 Shuttle）；workspace 成员 admin/api-client/builder/cargo-shuttle/codegen/common/ifc/**mcp**/runtime/service（v0.57.0）；`mcp/Cargo.toml` = `shuttle-mcp` v0.57.2「Shuttle MCP server」，依赖 `rmcp` features `["server","transport-io","macros"]` ⇒ **stdio MCP server**；我方 MCP 客户端也是 stdio（`nt_mcp_bridge`）⇒ 传输层对位 | 记录文件没写；结论已想清：**主体域不同（托管部署平台 vs 本机 agent）⇒ 不吸收**，唯一可用面是其 stdio MCP server（**条件性**：需 Shuttle 账号/API key，且其工具打托管 API）；`cargo-shuttle` 是否真有 MCP 子命令**未证实**（我探 `cargo-shuttle/src/main.rs` 与 `src/cli.rs` 两处均 404 ⇒ CLI 源码布局未定位） |
| 2 | **OpenIntelligentUI 对标记录** | 许可 **MIT**（© Atai Barkai，与已吸收的 OpenDots 同作者）；CopilotKit + AG-UI；monorepo `apps/{agent,app,mcp}` + `packages/design-system` + `.chalk/{plans,reviews}` + `docs/`（15 篇，含 `visualization-routing.md`、`generative-ui.md`、`human-in-the-loop.md`、`mcp-integration.md`）；核心机制 = **可视化路由**（Jev 为表格选 A2UI、为图表与复杂可视化选 Open Generative UI）；`apps/mcp` ⇒ 它自带 MCP server | 记录文件没写；建议对位 neobot 的 GenUI 面（`desktop-ui/parts/11-script-genui.html`）：**有渲染面但无「按答案类型选面」的路由层**；README 另称其流式回答「保留阅读位置、进入视口才显字、悬停出复制键」⇒ 可作 UX 细节参考 |
| 3 | **sumus.im UI 设计参考** | 真窗截图已取；CSS 已抓（402KB）：字体 `Inter`（sans）/`Libre Baskerville`（serif display）/`JetBrains Mono`（mono）/`Noto Serif SC`；主色 `#f99c00`（琥珀橙）、文字阶 `#101828`/`#364153`/`#4a5565`/`#99a1af`、灰阶 `#e5e7eb`/`#d1d5dc`/`#e5e5e5`、底 `#fff`；版式 = 白底大留白、**serif 大标题 + sans 正文**、纯黑/描边 **pill 按钮**、Monthly/Annual 药丸切换、价格卡白底细边圆角（Plus 卡橙色描边高亮）、FAQ 折叠、深色圆角 CTA 收尾条、橙粉渐变 blob 插画 | 文档没写；建议落 `docs/architecture/design/DESIGN-SUMUS-UI-REFERENCE-2026-10-21.md`，并对照本仓设计语言（Superbody Minimal 浅金）标注「值得抄的」与「冲突的」（他们的橙 blob vs 我们的浅金） |
| 4 | **TODO.yml 登记** | 建议条目 id 见 §4 | 一条都没登记 |
| 5 | **本窗所有改动的提交** | 见 §6 | **本窗 0 次提交**（`git log` 顶层仍是 `f51f26687`） |
| 6 | 交接 §3.31 写回主交接件 | — | 未写 |
| 7 | UI 契约重生成（`desktop-ui/ui-contract.json`） | 规则：只在**干净检出**重生成（脏树会夹带他窗 WIP） | 未做（依赖 C 的 2.1 收口） |
| 8 | 真窗探针 R6 复核 | 证据：AX dump `ax-ext-plugins.txt` 第 52 行**含** `probe-echo` ⇒ server 行其实渲染了 ⇒ R6 判红是**探针等待/取快照时机**问题（`nt_neobot_realprobe.py` 的 `_mcp_ready`/`mcp_deadline` 段） | 未改探针（C 在跑，文件可能冲突） |

## 3. 在途子代理（**本窗开的**，接手窗需确认其交卷状态）

| 子代理 | 范围（文件互斥） | 状态 | 备注 |
|---|---|---|---|
| A | `nt_tool_exec.rs`(新) + `nt_agent.rs` + `nt_mcp_bridge.rs` + `nt_neobot_mcp_e2e.py` + `lib.rs` 一行 | **已交卷**（见 §1.1–1.2） | 未提交 |
| B | `nt_policy.rs`（新文件） | **已交卷**；接线由本窗做（见 §1.3） | 未提交 |
| C | 1.4 桌面导出/恢复面 + 2.1 IPC 出参契约（`nt_ui_contract.py`）+ 2.2 CLI e2e 进 CI（`.github/workflows/**`）+ 2.3 夜间脚本（`nt_neobot_nightly.sh`）+ 2.4 `nt_marker_restore.py --check` 进常驻门 | **仍在跑**；已落 3 件：`nt_ui_contract.py`(M)、`nt_marker_restore.py`(M)、`nt_neobot_nightly.sh`(??)；**2.2 的 CI 那格未落** | 交卷后需逐文件 `git commit --only` |
| D | G4 租约式可恢复（**只** `crates/neotrix-neobot/src/nt_routine.rs`，不新建模块、不碰 `lib.rs`/`nt_store`/`Cargo.toml`） | **仍在跑** | 验收口径：worker 崩溃后重跑**不重复执行**且有可核执行记录 |

## 4. TODO.yml 登记建议（子代理 E 给的 id，沿用本仓同形字段）

1. `neobot-skill-bundled-tools`（medium）—— 技能自带工具的授权口径（建议走 `nt_plugins.rs` manifest 通道，默认 deny）。
2. `neobot-skill-body-readout`（medium）—— 技能正文出口（现况：无出口，且 `skills_for_config` 文案与 `cmd_skill_show` 实现对不上）。
3. `neobot-skill-frontmatter-blockscalar`（medium）—— `description: >-` 在我方两套解析器下退化成字面量 `">-"`（静默退化）。
4. `neobot-readiness-parity-gate`（low）—— 加权就绪度分门（落点待 `nt_capability_canary` / `nt-core-capability-tree` 窗口收口后再定；⛔ 那两个文件此刻是**他窗在途 WIP**，别碰）。

另建议（我）：`neobot-shuttle-mcp-optional`（low，**条件性**：若将来要「常驻服务 + 外部可见入口」，Shuttle 的 stdio MCP server 是候选；条件＝用户改口径要托管 + 有 Shuttle 账号）。

## 5. 归属边界与在途禁碰清单（**接手窗必须遵守**）

- 他窗在途（⛔ 不碰、不提交）：`crates/neotrix-neobot/Cargo.toml`、`nt_capability_canary.rs`、`nt_partial_json.rs`、`nt_web.rs`、`crates/nt-jailbreak-detect/**`、`crates/nt-core-capability-tree/**`、`neotrix-core/**`、`nt_store/mod.rs`、`nt_base_url_guard.rs`。
- **`lib.rs` 的坑**：`crates/neotrix-neobot/src/lib.rs` 工作树里同时有本窗 A 加的 `pub mod nt_tool_exec;` **和他窗的 `pub mod nt_base_url_guard;`**（该文件也在树里，属他窗 WIP）⇒
  - 直接 `git commit --only .../lib.rs` 会把**他窗那行**一起提交（`--only` 取工作树内容）⇒
  - 只提交 lib.rs 而不提交他窗的 `nt_base_url_guard.rs` ⇒ **HEAD 编译不过**（缺模块）⇒
  - ⇒ 接手窗须**先与该窗协调**（同提交带上他的文件，或把两行拆成两次提交且两次都带齐文件），⛔ 不得凭猜测处理。
- 共享工作树：⛔ 不碰他窗在途文件；提交用 `git commit --only <我的文件...>`；提交后 `git log -S` 自查归属。
- 变异探针不得留在工作树；改完 `.rs` 必重跑 `nt_lock_audit.py`。

## 6. 本窗未提交改动的去向（§8.2 对账表）

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_tool_exec.rs` | G1 隔离新模块（A） | ☐ 未提交 → **接手窗提交**（新文件，`git add` 该路径后 `git commit --only`） |
| `crates/neotrix-neobot/src/nt_mcp_bridge.rs` | image 块 + `call_mcp_tool` 签名变更（A） | ☐ 未提交 → 接手窗提交 |
| `crates/neotrix-neobot/src/nt_agent.rs` | G1 接线 + 1.3 image 挂载（A）＋ **G2 规则层接线与新测（本窗）** | ☐ 未提交 → 接手窗提交 |
| `crates/neotrix-neobot/src/nt_policy.rs` | G2 声明式策略（B） | ☐ 未提交 → 接手窗提交 |
| `crates/neotrix-neobot/src/lib.rs` | A 加 `pub mod nt_tool_exec;` ＋ **他窗 `nt_base_url_guard` 行（夹带风险）** | ☐ 未提交 → 接手窗**先协调**再提交（见 §5） |
| `plugins/scripts/ops/nt_neobot_mcp_e2e.py` | A4 格（image_url oracle）＋ 桩回 image 块（A） | ☐ 未提交 → 接手窗提交 |
| `docs/architecture/absorption/ABSORPTION-REPLICA-SKILL-2026-10-21.md` | replica-skill 对标记录（E，280 行） | ☐ 未提交 → 接手窗提交 |
| `plugins/scripts/ops/nt_ui_contract.py`、`nt_marker_restore.py`、`nt_neobot_nightly.sh` | C 的 1.4/2.1/2.3/2.4 | ☐ 未提交 → **等 C 交卷**后逐文件提交 |
| `crates/neotrix-neobot/src/nt_routine.rs` | D 的 G4 租约 | ☐ 未提交 → **等 D 交卷**后提交 |
| 本窗新建的验收 worktree | `…/opencode/nt-verify-neobot` | ✅ **已 `prune --now` 移除**（还原为干净后收掉，拷贝内容在主树有留存） |

## 7. 关键事实与取证（命令 + 输出摘录）

```
# 主树编译失败 ⇒ 29 个错误**全在 nt_store/mod.rs**（他窗在途 WIP），不是本窗文件
$ rg "^\s+--> " /tmp/neobot_lib_test.log | sed 's/:[0-9]*:[0-9]*$//' | sort -u
   --> crates/neotrix-neobot/src/nt_store/mod.rs     # 唯一涉及文件
$ tail -2 /tmp/neobot_lib_test.log
error: could not compile `neotrix-neobot` (lib test) due to 29 previous errors
RC=101

# 干净检出验收（本窗 4 个文件 + lib.rs 一行）⇒ 全绿
$ cargo test -p neotrix-neobot --lib
test result: ok. 1284 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 9.99s
RC=0

# 归属检查（近 10 分钟内被改的文件）⇒ 本窗目标文件均无他窗在途
$ for f in nt_agent.rs nt_policy.rs nt_mcp_bridge.rs nt_tool_exec.rs lib.rs; do find ... -mmin -10 | wc -l; done
0 0 0 0 0

# HEAD 版与工作树的 escalate 重复：2 处 == 2 处 ⇒ 既有代码，非本窗引入
$ git show HEAD:crates/neotrix-neobot/src/nt_agent.rs | rg -c "let escalate"   # 2
$ rg -c "let escalate" crates/neotrix-neobot/src/nt_agent.rs                     # 2
```

## 8. 收工自查（模板 §8，**必填**）

### 8.1 worktree 去向

```
$ bash plugins/scripts/ops/nt_worktree_gate.sh check
[worktree-gate] 带未提交改动: 7 个 | 近3h有改动: 7 个
[worktree-gate] ⚠️  7 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 7 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /private/tmp/neobot-ui-subagent-2026-10-21
[worktree-gate]      ⛔ /private/tmp/nt_dom2
[worktree-gate]      ⛔ /private/var/…/opencode/nt_disk_verify
[worktree-gate]      ⛔ /private/var/…/opencode/nt_finance_verify
[worktree-gate]      ⛔ /private/var/…/opencode/nt_v3_verify
[worktree-gate]      ⛔ /private/var/…/opencode/nt_zc_verify
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/verify-acp2
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh plugins/scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] 💾 兜底 patch 存量：20 个 / 26M（超7天未认领 17 个，认领后自行删除）
exit code: 4
```

| worktree | 用途 | 去向 |
|---|---|---|
| `…/opencode/nt-verify-neobot`（本窗新建） | 干净检出验收 neobot lib（G1/1.3/G2） | ✅ 已 `git checkout -- .` + `clean -fd` 还原为干净，再 `bash plugins/scripts/ops/nt_worktree_prune_one.sh <path> --now` ⇒ **removed** |
| 上表 7 个 | **非本窗所有**（他窗在途，含本窗开的子代理 C/D 的验证 worktree 可能在内） | ⛔ **不动**（门 rc=4 ⇒ 未提交改动不在任何提交里 ⇒ 禁手删；等对应窗口自己收） |

### 8.2 未提交改动的去向

见 §6 表（全部「未提交 → 接手窗提交/等交卷」，无「留给下一个 agent」这种非法去向；本窗唯一自建 worktree 已收掉）。

### 8.3 门状态

- `nt_worktree_gate.sh check` 的 exit code：**4**（他窗 worktree 带未提交改动 ⇒ 非本窗引入，本窗自建 worktree 已收）。
- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：☐ 否（主树被 `nt_store/mod.rs` 他窗 WIP 挡，29 错）　☑ **等价替代**：干净检出 `cargo test -p neotrix-neobot --lib` ⇒ 1284 passed / 0 failed（rc=0）。
- 门红归因：**他窗 WIP**（`nt_store/mod.rs`），非本会话引入。

### 8.4 记录硬核验

- ☑ 关键动作当轮硬验：验收用**实际命令输出**（`test result: ok. 1284 passed; 0 failed` + `RC=0`），非过程叙述。
- ☑ 时间戳实测：`date "+%Y-%m-%d %H:%M:%S %Z"` ⇒ 2026-10-21 16:20:34 CST（本件头部即用此值）。
- ☑ 三载体对账：**未完成**（TODO.yml 本轮 0 条登记、session 工单 0 条、交接状态表见 §2）⇒ 接手窗须补登 TODO.yml（§4）后才算收尾。
- ☐ 重章：本件写完后须 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>` 并 `verify <file>` 得 rc=0（sidecar=`<file>.attest`）。

### 8.5 非作者读（待接手窗填）

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待填） | | 建议抽 2 条：①「干净检出 1284 passed」②「错误只在 nt_store/mod.rs」 | | |

> 基线：以本件作者提交的 revision 为基线（`git show <rev>:<path>`）；主工作树含他窗 WIP ⇒ ⛔ 不以工作树现状判 file:line 失效。

## 9. 接手窗提示词（可直接粘贴）

```
接手 NeoTrix 仓（/Users/neo/Downloads/neotrix）的 neobot 桌面端线。上一窗的完整交接件：
docs/sessions/2026-10/handoff-neobot-g1g2-absorb-2026-10-21.md（先读它，再读它指向的主交接件
docs/sessions/2026-10/handoff-neobot-pet-openui-2026-10-19.md）。另有后写的续篇 handoff-NEXT-PROMPTS-2026-10-21.md，若与本件冲突，以**较新且带 stamp 的**为准。

上一窗的状态（要点）：
1) 已交卷但**未提交**：G1 工具执行隔离（nt_tool_exec.rs + nt_agent.rs 接线）、1.3 MCP image 进多模态（nt_mcp_bridge.rs + e2e A4 格）、
   G2 声明式策略（nt_policy.rs + nt_agent.rs gate() 里的 apply_rule_decision 接线 + 新测 policy_rules_overlay_denies_base_allowed_call）。
   验收已在干净检出做过：cargo test -p neotrix-neobot --lib ⇒ 1284 passed / 0 failed（rc=0）。
2) 上一窗还开了两个子代理：① 1.4/2.1/2.2/2.3/2.4 桌面与门（已落 nt_ui_contract.py / nt_marker_restore.py / nt_neobot_nightly.sh，CI 那格未落）；
   ② G4 租约式可恢复（限 nt_routine.rs）。先确认它们是否交卷，交卷后逐文件 git commit --only。
3) 未做的三份记录：shuttle（Apache-2.0；其 shuttle-mcp 是 stdio MCP server ⇒ 条件性条目）、OpenIntelligentUI（MIT；核心机制＝可视化路由）、
   sumus.im UI 设计参考（截图与 CSS 已取，字体 Inter/Libre Baskerville、主色 #f99c00）。三份都要按 NTS-B10 写：许可 raw 核、证据等级声明、明确「吸收/不吸收」、给 TODO 建议 id。
4) TODO.yml 本轮 0 条登记 ⇒ 接手后把 4 条 replica-skill 建议 + shuttle 条件项登记进去，跑 python3 plugins/scripts/ops/nt_molt.py --check 必须 rc=0。
5) 提交纪律：逐文件 git commit --only + 提交后 git log -S 自查归属；⛔ 他窗在途文件不碰
   （Cargo.toml、nt_capability_canary.rs、nt_partial_json.rs、nt_web.rs、nt_store/mod.rs、nt_base_url_guard.rs、crates/nt-jailbreak-detect/**、crates/nt-core-capability-tree/**、neotrix-core/**）。
   ⚠️ lib.rs 里有他窗的 `pub mod nt_base_url_guard;` ⇒ 提交 lib.rs 前必须先协调，否则 HEAD 编译不过（--only 取工作树内容）。
6) 主树 cargo test 会因 nt_store/mod.rs 他窗 WIP 编译失败（29 错）⇒ 验收请在干净检出做
   （git worktree add --detach <tmp> HEAD，拷自己的文件，CARGO_TARGET_DIR=<tmp>-target，收工用 plugins/scripts/ops/nt_worktree_prune_one.sh <path> --now）。
7) 收工三步：nt_worktree_gate.sh check → 回收自建 worktree → 写 docs/sessions/2026-10/handoff-<窗口>.md（§8 必填）并 stamp。
```

## 10. 续窗补记（2026-10-21 17:0x，同一窗口续做）：提交已落地

> 本节是**补记**，不删改上文原判。上文 §5/§6 写的「本窗 0 次提交」是**写文档那一刻**的事实，
> 续窗已把其中绝大部分落到提交里 ⇒ 以本节为准。

### 10.1 已提交的 commit（每个都跑过归属门）

| commit | 文件集 | 内容 | 验收 |
|---|---|---|---|
| `047ec37b2` | 5：`nt_tool_exec.rs`(新) `nt_policy.rs` `nt_mcp_bridge.rs` `nt_agent.rs` `nt_neobot_mcp_e2e.py` | G1 路径牢笼+环境洗白 / 1.3 MCP image 进多模态 / G2 声明式策略规则面 | 干净检出 `cargo test -p neotrix-neobot --lib` ⇒ **1298 passed / 0 failed / 1 ignored**（rc=0） |
| `c5e26d9cd` | 1：`nt_routine.rs` | G4 后台租约（崩溃后重跑不重复执行，损坏租约文件 ⇒ 跳过而不是照跑） | 同上（同树 1298 passed） |
| `2860cbe4d` | 3：`nt_ui_contract.py` `nt_marker_restore.py` `nt_neobot_nightly.sh` | 2.1 出参契约+J12 漂移 / 2.4 标记审计 `--selftest`（**HEAD 版脚本没有该选项 ⇒ 那道 CI 门此前跑不起来**）/ 2.3 夜间跑法 | `nt_ui_contract.py --selftest` 28/28；`nt_marker_restore.py --selftest` 7/7；`bash -n` rc=0 |
| `ce880929b` | 1：`nt_neobot_nightly.sh` | 夜间真窗 e2e 的 **launchd 调度面**（装/卸/查/自证） | `--selftest` **7/7 PASS**（含两个死态：Label 改坏、时刻改坏 ⇒ 判红）＋ `plutil -lint` OK ＋ `bash -n` rc=0 |
| `708900600` | 3：`desktop-ui/src/main.rs` `parts/08-script-loaders.html` `ui-contract.json` | 桌面备份导出/恢复面（与 CLI 同源调库函数）＋ 出参契约产物在**干净检出**里重生 | `desktop-ui` 干净检出 `cargo check` ⇒ **rc=0**（3m21s，无错）；`nt_ui_contract.py --check` PASS |
| `2110154a5` | 6：四份吸收/设计记录 ＋ 交接件补记 ＋ `.attest` | shuttle / OpenIntelligentUI / replica-skill / sumus.im ＋ 本件 §10 | `nt_handoff_attest.py verify` ⇒ OK（rc=0） |
| `56f35b984` | 1：`TODO.yml` | neobot 线蜕皮：**退场 7 条**（已落地）＋ 更新 3 条（残留缺口不早退）＋ 新增 8 条 | `nt_molt.py --check` ⇒ **97 条在账，无违规（rc=0）** |

归属门（2026-10-21 新立的那道）：
`bash plugins/scripts/check-commit-attribution.sh --commit <sha> --declared <路径清单文件> --strict`
⇒ 三个 commit 均 `undeclared=0`、`rc=0`。

### 10.2 三个必须知道的坑（接手窗别重踩）

1. **`lib.rs` 的 `pub mod nt_tool_exec;` 是他窗夹带进来的**：他窗提交 `b825ecac4`/`13e4d0bfd` 那一串把
   我加的 mod 行一起带走了，但 `nt_tool_exec.rs` 本体没带 ⇒ **HEAD 曾处于「引用了不存在的模块」的
   破损态**。⇒ 续窗第一件事就是把 `nt_tool_exec.rs` 提交进去（`047ec37b2` 已做），HEAD 才恢复可编译。
   ⇒ **推论**：`--only` 提交「一个文件 + 另一窗的 mod 行」这种组合，**必然**产出破损 HEAD。
2. **`--only` 取工作树内容** ⇒ 同文件里他窗的 WIP 会被卷进来。续窗对 `nt_agent.rs`、`desktop-ui/src/main.rs`
   都做了**hunk 级过滤**（`/tmp/filter_hunks.py`：切 hunk → 按编号取子集 → 对 HEAD 文件 `git apply`），
   再用**备用 index**（`GIT_INDEX_FILE` + `read-tree HEAD` + `update-index --cacheinfo` + `git commit`）
   提交 ⇒ 不动主 index、不动他窗工作树内容。
3. **共享工作树里 `TODO.yml` 的 index 条目可能比 HEAD 还旧**：续窗提交前先 `git diff HEAD :TODO.yml` 比对，
   确认他窗暂存内容不是「更新但未提交」才动它（本次比对结果是旧 ⇒ 可安全 `git reset` 对齐）。

### 10.3 并行子代理的实况（别误以为「派了就能用」）

本窗按「文件互斥」派了 4 个子代理（技能块标量+正文出口 / launchd 调度 / 加权就绪度门 / GenUI 选面路由），
**4 个全部被上游限流打回**（`Rate limit exceeded`，无产出）⇒ 这 4 条仍留在 TODO.yml 里待做，
文件未被任何人改动。⇒ 教训：**并行子代理是「有可能被限流打回」的**，派完不能假设有产出，
必须有「子代理失败 ⇒ 主窗自己补做」的兜底路径。

### 10.4 本窗留在 TODO.yml 里的后续（已按优先级排序）

| 序 | id | 优先级 | 缺口 |
|---|---|---|---|
| 1 | `neobot-tool-exec-isolation` | high | 路径牢笼已落地；**bash 命令面**仍可碰宿主（TOCTOU / MCP 独立进程 / `read_image` 词法 jail 也未收） |
| 2 | `neobot-approval-two-surfaces` | medium | 审批面两套并存（ledger findings vs `review_queue` 面板）⇒ 语义分裂 |
| 3 | `neobot-genui-render-routing` | medium | 有渲染面、**没有选面路由**（决策失败要报错，不许静默兜底） |
| 4 | `neobot-nightly-launchd-schedule` | medium | 跑法脚本已有，**调度未接**（谁在夜里叫它） |
| 5 | `neobot-skill-body-readout` / `neobot-skill-frontmatter-blockscalar` / `neobot-skill-bundled-tools` | medium | 技能正文没有出口；`description: >-` 退化成字面量；技能不能声明自带工具的授权口径 |
| 6 | `neobot-desktop-realwindow-e2e` / `neobot-desktop-ci-package` | medium/low | 真窗 e2e 仍靠人盯；CI 打包面未做 |
| 7 | `neobot-genui-table-limits` / `neobot-readiness-parity-gate` / `neobot-shuttle-mcp-optional` | low | 表格硬约束 / 加权就绪度分 / 条件性外部 server 夹具 |

### 10.5 本窗自己动手补做的部分（子代理限流打回后的兜底）

`neobot-nightly-launchd-schedule` 由本窗**自己做掉**（提交 `ce880929b`）：

- `--install-launchd`：生成 `~/Library/LaunchAgents/com.neotrix.neobot.nightly.plist`
  （ProgramArguments 用**本脚本绝对路径**、WorkingDirectory、StartCalendarInterval、
  StandardOut/ErrorPath、EnvironmentVariables），装载走 `launchctl bootstrap`
  （失败回落 `load -w`；都失败 ⇒ 打印手工修法并 rc=6，plist 已写好不留半装状态）。
- `--uninstall-launchd`：**只删自己那一个** plist（bootout 后 rm）；未安装 ⇒ 幂等 rc=0。
- `--launchd-status`：打印 plist 路径 / 计划时刻 / 是否已装载 / plist 自检结果。
- `--selftest`：**7/7 PASS**，在临时目录里走 装 → 自检 → 两个死态（Label 改坏、时刻改坏
  必须判红）→ 卸载只删自己（别人的 plist 仍在）→ 卸载幂等 → 非法时刻被拒。
  ⛔ 自检**不碰真实 launchd 状态**（do_load=0）。

⛔ **没做（属副作用，须显式指令）**：没有在真机上 `launchctl bootstrap` ——
那会在用户 launchd 里新增一个**每天 03:17 抢前台**的作业。
⇒ 手工执行命令已写在 §10.1 对应行与 TODO 条目 `neobot-nightly-launchd-schedule` 里。

### 10.6 bash 的一个坑（本窗踩了，值得写下来）

`$var` 后面**紧跟非 ASCII 字符**时，bash 会把多字节字符算进变量名
（实测：`echo "计划时刻：每天 $at（窗口 $WINDOW）"` ⇒ `at？: unbound variable`，
且因为用了 `set -u` 直接退出 rc=1，**错误信息又被重定向到 /dev/null ⇒ 整段静默**）。
⇒ 修法：变量后接任何非 ASCII 字符一律写 `${var}`。
⇒ 本仓 `plugins/scripts/ops/nt_neobot_nightly.sh` 已按此修好（6 处）。

### 10.7 收尾审计里抓到的两件事（同一类病：index 与工作树脱节）

**其一：我提交的 4 份文档被 index 标成「删除」**（`2110154a5` 的 shuttle /
OpenIntelligentUI / replica-skill / sumus.im）。现场：文件**在磁盘上、内容与 HEAD 逐字节相同**
（blob a4dcca54 / f01dda0d / 2e20c65e / f1f6a9b1），但 `git status` 显示 `D `（暂存删除）
＋ `??`（工作树未跟踪）⇒ 另一窗对 index 做过「删这批路径」的动作，**内容没删**。
处置：只对**我自己的 4 个路径**做 `git add`（内容零改动）⇒ index 与 HEAD 对齐，
`git status` 对这 4 个路径已空。⛔ 没动他人的 index 条目。

**其二：主工作树的 `cargo check` 排在他窗的构建锁后面**（另两窗正在跑
`cargo build -p neotrix --bin nt-crystal-serve` 与 `cargo test -p neotrix --lib approval_barrier`）
⇒ 按「同一工作区只留 1 个 watcher」的纪律，**撤掉了自己的 check**，没并发构建。
⇒ 所以本窗的编译验收依据是**干净检出**（`git worktree add --detach` + 独立 CARGO_TARGET_DIR）：
neobot lib 1298 passed / 0 failed；desktop-ui `cargo check` rc=0。**主树当前态未编译验证**
（含他窗 WIP：nt_agent.rs / nt_store / nt-core-capability-tree 等）。

⇒ 这两件事的共性：**「文件在不在」与「index 记的是什么」是两件事**；
共享工作树里任何一次 `git add`/`git rm` 都会让两者脱节 ⇒ 收工时必须逐个自查
「`git status` 里的 `D`/`M` 是不是我造成的」。

### 10.8 第二轮并行：三条子代理的最终结果 ＋ 两个「交卷 ≠ 可提交」的实例

第一轮 4 个子代理全被限流打回；第二轮换 3 个（技能 / 就绪度门 / GenUI 路由）全部成功交卷。
**交卷不等于可提交** —— 本窗复验抓到两件事：

| 实例 | 现象 | 处置 |
|---|---|---|
| 技能子代理 | 交卷时带 **2 个红测**（`skill_body_reads_body_after_frontmatter` / `skill_body_truncates_and_marks_total_lines`）⇒ 根因是 `split_frontmatter_body` 命中**收尾围栏**时偏移没跳过围栏那一行（「---」被算进正文） | 本窗修 1 行（`text[offset..]` ⇒ `text[offset + line.len()..]`）⇒ 干净检出 9 passed / 全量 1313 passed |
| GenUI 子代理 | 交卷的 `nt_genui_routing_check.py` 注释里有 2 处装饰符号（R-DECOR-1） | 本窗清掉（字符串里的运行时输出符号不动） |

**还有一个更隐蔽的**：验收树里 `cp A B "$WT/src/"` 把 `src/bin/neobot.rs` 拷成了 `src/neobot.rs`
（cp 到目录**不保留目录层级**）⇒ 验收时编的是 HEAD 的旧 bin ⇒ **CLI 那一半等于没验**，
而归属门只管「文件集」，抓不到这种「文件在、内容是旧的」。⇒ 已补交 `0871efba7`（含 bin）
并重验（`cargo build --bin neobot` rc=0 ＋ 1313 passed）。
⇒ 教训：**验收树的副本必须逐个 diff 过 HEAD**，不能只看「文件名对得上」。

三条的最终落点：
- 技能（`7ce55ef83` ＋ `0871efba7`）：块标量 `>`/`>-`/`|`/`|-` ＋ `skill_body` ＋
  `neobot skill show --body/--lines N`
- 就绪度门（`5f4d2e210`）：`nt_readiness_parity.py`（must/should/could=3/2/1、partial=0.5、
  original=no 整行排除、最弱区域在前、`--fail-under` rc=1、坏输入 rc=2）＋ task-index 接线
  （103 条，`nt_find.py --audit` rc=0）；**仍缺**矩阵本体与「must 未完成即红」
- GenUI 路由（`585fe4d4f` ＋ `96bc1c4db`）：14 条固定映射、未知类型**抛错不兜底**、
  渲染器一一对应、表格 4 条硬约束、契约产物在干净检出重生
  ⇒ 本窗另跑 `node --check`（06-12 parts 拼装）rc=0 ＋ 行为冒烟 **22/22**

### 10.9 台账生存检查（2026-10-21 新立规第 ③ 步的实测）

新规要求：动了 `TODO.yml` 这类整文件台账，提交后必须验「新增条目仍在 HEAD」
（「提交成功」≠「内容还在」——他窗基于旧 HEAD 的整文件提交会静默回退）。

本窗对本窗 4 次台账提交做了逐条核验（`git show HEAD:TODO.yml | rg -c '<id>'`）：

| 类别 | 条目 | HEAD 计数 | 期望 |
|---|---|---|---|
| 退场 | neobot-mcp-image-multimodal / neobot-declarative-policy / neobot-background-lease-recovery / neobot-cli-e2e-in-ci / nt-marker-restore-in-gate / neobot-desktop-export-restore-ui / neobot-ipc-output-contract | 0 | 0（已退场） |
| 退场 | neobot-genui-render-routing / neobot-skill-frontmatter-blockscalar / neobot-skill-body-readout | 0 | 0（已退场） |
| 存在 | neobot-nightly-launchd-schedule / neobot-skill-bundled-tools / neobot-readiness-parity-gate / neobot-shuttle-mcp-optional / neobot-genui-table-limits / market-manifest-executability-drift | 1 | 1（在账） |

产物文件同样核了 HEAD 存活（`git ls-tree HEAD <path>`）：`nt_readiness_parity.py`、
`nt_genui_routing_check.py`、`nt_neobot_nightly.sh`、`nt_tool_exec.rs`、`nt_policy.rs`、
`nt_mcp_bridge.rs`、`nt_routine.rs`、`11-script-genui.html`、四份吸收/设计记录、
本交接件 —— 全部在 HEAD。

⇒ 本窗 18 笔提交的内容**全部存活**。⛔ 唯一一次险情已处置：§10.7 记的「4 份文档被
index 标成删除」（内容在磁盘上且与 HEAD 逐字节相同）⇒ 只对我自己的 4 个路径 `git add`
把 index 对齐（内容零改动），未动他人 index 条目。

### 10.11 CI 接线片段（本窗三道新门，交给 ci.yml 的持有者）

`.github/workflows/ci.yml` 在本窗全程**他窗在途**（最近改动 18:06）⇒ 本窗没动它。
三道门都已在仓内自证通过，只差接线。片段可直接粘（**注意各自的「读不到」语义不同**）：

```yaml
      # 夜间真窗 e2e 状态门：只有 outcome=pass 才算过。
      # ⛔ CI runner 上没有 ~/.neobot-nightly/status.json ⇒ 门会 rc=2（判据没生效）
      #    ⇒ 这里必须「读不到就跳过并说明」，不能判红，否则每夜必红。
      - name: "Nightly realwindow e2e status gate (skip when no local run)"
        run: |
          if [ -f "$HOME/.neobot-nightly/status.json" ]; then
            python3 plugins/scripts/ops/nt_nightly_status_gate.py --status-dir "$HOME/.neobot-nightly"
          else
            echo "跳过：本机没有夜间 e2e 状态文件（CI runner 无本地跑）"
          fi

      # GenUI 选面路由/表格硬约束：结构级判据（9 条）＋ 运行时冒烟（有 node 才跑）。
      - name: "GenUI routing + table limits gate"
        run: |
          python3 plugins/scripts/ops/nt_genui_routing_check.py --selftest
          python3 plugins/scripts/ops/nt_genui_routing_check.py --check desktop-ui/parts/11-script-genui.html

      # 加权就绪度分工具的合成夹具自证（不含真实矩阵 ⇒ 不判项目分数）。
      - name: "Readiness parity tool selftest"
        run: python3 plugins/scripts/ops/nt_readiness_parity.py --selftest
```

⛔ 三道门里只有「状态门」会读**本机状态**（CI 上必读不到 ⇒ 必须写成跳过），
另外两道是**合成夹具 + 源码判据** ⇒ 可以直接进 CI 判红。

### 10.12 第三轮：把「核心建议」落成可机证的机器（11 笔提交）

本轮把上一轮的核心建议逐条做成**仓内可跑的东西**（不是清单）：

| 建议 | 落点 | 机器证据 |
|---|---|---|
| 提交走安全三步 | `nt_commit_safe.sh`（别窗建的） | 本窗 11 笔全部走它 ＋ 每笔跑归属门 `undeclared=0` ＋ 台账存活检查 |
| 台账生存检查要机器版 | `nt_ledger_survival.py` 合并版 | `--selftest` **15/15**；**真仓抓出两起真静默回退**（`a9c746a0c` 加的两条被 `b86b7028e` 整文件重写抹掉；`b0380c8b6` 删的两条被 `f44b9bcc1` 加回） |
| 验收树副本必须逐个 diff | `nt_verify_copy.py`（新） | `--selftest` **5/5**（含「拷到目录丢层级」这个真坑 ＋ 不可写目录 ＋ 源不存在）；真仓试跑两层结构正确、哈希一致 |
| 红了不许只躺在文件里 | `nt_nightly_status_gate.py`（新） | `--selftest` **7/7**（pass=0 / 非 pass=1 / 读不到=2）；真机读数 `check_only` ⇒ 判红 |
| GenUI 表格断言进仓 | `nt_genui_js_test.mjs` ＋ `--node-smoke` | 运行时 **20/20**；`--selftest` **13/13**（含 4 条运行时变异探针）；**无 node ⇒ rc=2「未验成」不当绿** |
| launchd 调度要真机验 | `nt_neobot_nightly.sh --install-launchd` | 真机 `launchctl bootstrap` ⇒ `launchctl print` 看到 job（`calendarinterval = {Hour 3, Minute 17}`）⇒ 卸载后 job 与 plist 均无残留、别的 plist 未被动 |

#### 本轮抓到的三件「同一个病」

1. **他窗暂存的旧基线会静默删我的内容**：共享 index 里 `task-index.json`（旧基线）会删掉我加的
   `readiness-parity`；`nt_genui_routing_check.py` 被标成「删除」（内容在磁盘上）。
   ⇒ 两处都被本窗的提交修回（`git add`/安全提交把自己路径复位到 HEAD）。**这就是新立规第 ③ 步存在的原因。**
2. **门名撞车**：`nt_ledger_survival.py` 已由别窗在 `234f1ca4a` 入库并接进 `.github/workflows/nt-audit.yml`，
   我的子代理开工时未察觉 ⇒ 直接覆盖。⇒ 处置：**合并版**（一份文件两个模式并存），
   并**逐字节证明 CI 腿行为不变**（无参形态 rc 都是 0，文本只差 3 行；`--json` 的
   `vanished` 43 条逐条相同，只多一个 `ledger` 标签）。⇒ 教训照抄仓里 §21.9：
   **门名越通用越容易被并行实现撞车**；子代理开工前应先查「这个文件是不是已经存在」。
3. **合法退场会被生存门判红**（`56f35b984` 加的两条 GenUI 条目后来被我**故意**退场 ⇒ 门判「被回退」）。
   ⇒ 这是**已知取舍**（宁可多报、须人工复核），但要在用门的人心里有数：模式 A 的红**不等于**真事故。

### 10.13 收尾审计抓到的**最严重**一条：本工作区的 pre-commit 门从今天 10:37 起全部失效

现场：`git config --get core.hooksPath` 指向
`$TMPDIR/nt-delprobe.g6Aq2f/hooks` —— **那个目录已不存在**（某次「删探针」实验的残留）。
⇒ git 找不到任何钩子 ⇒ **本工作区所有 pre-commit 门都没在跑**：
命名检查、TODO.yml 蜕皮门（`nt_molt.py --check`）、锁审计等，**全部静默失效**。
（`.git/hooks/pre-commit` 是 `plugins/scripts/pre-commit-naming-check.sh` 的软链，
里面第 ⑤ 段就是 TODO.yml 蜕皮门 —— 门本身是好的，是**没被调用**。）

它造成了什么：本窗 `286c6a91b`（TODO.yml 收窄）里我在 YAML 双引号标量中**裸嵌了双引号**
（`grep -r "http://x" .`）⇒ 该笔落进 HEAD 的 TODO.yml **解析不过**。
⛔ 我提交前**没跑** `nt_molt.py --check`（流程洞，我的责任），
而本该拦下它的门**正好是失效的** ⇒ 两者叠加才漏过去。
`e48eb7a78` 立即修回（内层引号改中文引号），并复验「从 HEAD 取出的内容也能解析」。

处置：
- `git config --unset core.hooksPath` ⇒ 回到 `.git/hooks` 默认，**门恢复生效**
  （本窗此后的提交都会过钩子）
- 探针实验：为取证我造过一笔 `826992dc0`（把非法 YAML 装进 HEAD 验证「门会不会拦」），
  ⛔ 造完才发现**门被旁路了** ⇒ 那笔已被他窗的 `46e1b894c` 覆盖，HEAD 的 TODO.yml 现在
  可解析（96 条）。**教训**：取证探针本身也该走门，探针不该带坏内容进历史。

⇒ 三条可复用的纪律：
1. **共享工作树里 `core.hooksPath` 是个隐形总闸**：它一旦指向不存在的目录，
   **所有窗口**的门同时静默失效 ⇒ 收工时值得 `git config --get core.hooksPath` 看一眼。
2. **改台账前先跑一次台账自己的门**（`nt_molt.py --check`），比事后修便宜一个数量级。
3. **门未生效时要显式补跑**，不能因为「提交成功」就当门过了。

### 10.14 本轮（第三轮）提交总表 ＋ 门恢复的反向探针

| commit | 内容 | 验收 |
|---|---|---|
| `4cbad08bd` | 夜间真窗 e2e **状态门**（只有 outcome=pass 才算过） | selftest 7/7；真机读数 `check_only` ⇒ rc=1 |
| `294dfd478` / `a1425ca48` | TODO：launchd 真机装/卸已验通；真窗 e2e 残留缺口收窄 | 存活检查 =1 |
| `5b9bf7423` / `4884113ba` | **GenUI 运行时断言进仓**（node:vm 20 条）＋ `--node-smoke` | selftest 13/13；node-smoke 20/20；**无 node ⇒ rc=2 未验成** |
| `474e5b737` | TODO 退场 GenUI 表格硬约束 ＋ 门接进任务索引 | 存活检查：退场=0 / 索引=1 |
| `0fcd4dd65` / `5db07d855` | 交接件 §10.11 CI 接线片段 ＋ §10.12 本轮小结 | verify rc=0 |
| `9ab5b5a4c` | **台账生存检查器合并版**（撞名合并，CI 腿行为逐字节证不变） | selftest **15/15**；真仓抓出两起真静默回退 |
| `717f287d0` / `78cbf77e5` | **验收树拷贝工具**（治「cp 丢目录层级 ⇒ 验了旧内容」）＋ 补「源不存在」夹具 | selftest 5/5 ⇒ **6/6**；6 条变异探针 |
| `b2e5c6dc4` | **共享 frontmatter 解析器**（types 侧）补块标量 ⇒ 两套解析器逐行同源 | types lib **432 passed**；语义 6/6 |
| `2d74a4850` | **bash 命令面路径牢笼**（spawn 之前拦 ＋ 落审计） | neobot lib **1340 passed / 0 failed** |
| `d2f6fdf83` | TODO 退场两条技能条目（别窗曾加回来 ⇒ 按「内容也要在 HEAD」再退场） | 存活检查 =0 |
| `286c6a91b` / `e48eb7a78` | TODO 收窄（**首笔 YAML 非法** ⇒ 立即修回） | molt rc=0 ＋ HEAD 可解析 |
| `ddc0b7608` / `496720863` | 任务索引登记两个新工具 ＋ 交接件 §10.13 | audit 107 条全在；verify rc=0 |

**门恢复的反向探针**（证明不是「我以为恢复了」）：
把非法 YAML 的 TODO.yml 装进临时索引后提交 ⇒ **pre-commit 的 TODO.yml 蜕皮门当场拦下**
（`⛔ TODO.yml 蜕皮门未过`），HEAD 未被污染（96 条仍可解析）⇒ 总闸确实回来了。

**子代理 A（工具执行隔离）没有交卷报告**（它卡在共享构建锁上）⇒ 本窗用**独立
CARGO_TARGET_DIR** 自行复验后提交（1340 passed）⇒ 它的产物是被验证过的，不是被信任的。

### 10.15 第四轮收官：并行交卷后的复验结果 ＋ 三条自罚 ＋ 一条归因更正

**本窗最后一组提交**

| commit | 内容 | 验收 |
|---|---|---|
| `864179b0f` | 台账生存检查器「空检查」不许当绿（rc 0 ⇒ 2） | selftest 15/15；模式 B（CI 腿）输出 **IDENTICAL** |
| `575e645d1` | 越界审计**不写命令原文** ＋ `temp_dir` 不撞名 ＋ 注释里的假变异声明改成实测真话 | neobot lib **1342 passed / 0 failed** |

**三条自罚（都记下来，因为它们是可复现的坑）**

1. **同一个 YAML 错误犯了两次**：YAML 双引号标量里裸嵌双引号 ⇒ 解析失败。
   第一次（`286c6a91b`）因为 `core.hooksPath` 旁路，**门没跑** ⇒ 落进了 HEAD；
   第二次（`09eb85ba5` 的前一稿）**门跑起来了 ⇒ 当场拦下** ⇒ HEAD 未被污染。
   ⇒ 这两次对照本身就是「门有没有生效」的可比证据。
   ⇒ 修法要点：转义成 `\"`（**不是**换中文引号 —— 那样会破坏别窗已合法使用 `\"` 的行）。
2. **夹带的反向版本**：我的 `2d74a4850` 把子代理 A 的三处未提交改动**一起扫了进去**
   （E0004 编译修复 ＋ 两条假变异声明的改正 ＋ 接线测试）。内容是好的（它修好了一个
   编译错、删掉了两条**假的**变异声明），但**归属是我这笔的作者**。
   ⇒ git 元数据分不出窗口（AGENTS.md 已知问题）⇒ 只能靠提交说明补注（本节即是）。
3. **子代理报告里的「已过」不等于「已过」**：G4 租约子代理报告「工作树与 HEAD 逐字节一致」，
   但我查共享 index 发现 `nt_routine.rs` 的 index 条目**仍是他窗的 565 行陈旧副本**
   ⇒ 任何一次裸 `git commit` 会把租约工作整段回退 ⇒ 已用
   `git restore --staged --source=HEAD` 把自己的旧副本踢出（新立规第 ② 步）。

**子代理交卷的判读（可复用的复验清单）**

| 子代理 | 自报 | 本窗复验 | 差异 |
|---|---|---|---|
| 工具执行隔离 | 8 条测试、接线有牙 | 全量 1342 passed ✅ | 另发现：注释里两条变异声明是**假的**（摘掉仍绿）⇒ 已改成实测真话 |
| GenUI 运行时 | 20/20 + 13/13 | 一致 ✅ | 另发现两实例并发覆盖同一文件 ⇒ 合并版（行为已证不变） |
| 台账生存 | 15/15 | 一致 ✅ | 另发现「空检查回 0」是假 PASS ⇒ 改 rc=2 |
| 验收树拷贝 | 5/5 | 一致 ✅ | 另一实例补了「源不存在」夹具 ⇒ 6/6 |
| G4 租约 | 17 passed | 早前已提交 ✅ | 报出 `temp_dir` 撞名 ⇒ **本窗已修**（加原子计数器 + 测试） |
| 技能块标量/正文 | 9 passed | 早前已提交 ✅ | 报出**第二套解析器**（types 侧）也有同一缺口 ⇒ **本窗已修**（两套实现逐行同源） |

**环境性 flaky（不是缺陷，但要知道）**：`nt_acp::tests::prompt_worker_turn_against_stub_http`
在满负载并行跑时偶发失败（本地 stub HTTP 服务器 `os error 22`），单独跑必绿
⇒ 判为环境性；已在此登记，避免下一个人当代码缺陷去追。

### 10.16 收尾自查：按 2026-10-21 新立的两条规复核

**① 吸收引文纪律**（深吸收当场把逐条引文写进**仓内**文档 + 新门 `nt_absorption_evidence_gate.py`）
- `python3 plugins/scripts/ops/nt_absorption_evidence_gate.py` ⇒ 198 份吸收文档：
  **合规 4 ｜ 存量豁免 194 ｜ 新增违规 0**（rc=0）⇒ 本窗那四份
  （shuttle / OpenIntelligentUI / replica-skill / sumus）**正是已合规的那 4 份**
  （各含「许可 raw 核」表 ＋ 逐条 file:line/URL ＋ 我方落点）。

**② R-GRAN 升级**（否定断言须带**对照探针**；本机 rg 在重 I/O 竞争下会**静默返 0**）
本窗用裸 rg 下过的否定断言，全部用 `plugins/scripts/ops/rg_reliable.py` 重做：

| 断言 | 结果 |
|---|---|
| 全仓仍引用已退役的 `should_jailbreak_joke` | 命中 0，**可信 True** |
| `nt_tool_exec.rs` 注释里残留装饰符号 | 命中 0，**可信 True** |
| 我的两笔提交的新增行里混入他窗 WIP（`2d74a4850` / `575e645d1`） | 命中 0，**可信 True**（第一轮探针不健康 ⇒ 判「不可信」⇒ 补对照词后重跑才下结论） |
| `nt_agent.rs` 注释里的装饰符号 7 处 | 命中 7 ⇒ **存量**（门基线已登记 9 处），非本窗引入 ⇒ 不动 |

⇒ 教训照抄新规：**「只跑一次 rg 的 0 命中」不可信**。本窗至少一次「探针不健康」
（对照词 `pub fn` 在小 diff 里不存在）⇒ 工具直接判「不可信」而不是「0 命中」——
这个设计救了我一次：否则会把「未验证」写成「已验证没有」。

### 10.17 真跑（用户授权后）——它当场抓出一个真缺陷

**授权与执行方式**：用户于本轮明确授权（此前卡在「副作用需一句明确授权」）。
发起方式：`nohup bash plugins/scripts/ops/nt_neobot_nightly.sh --force &`（**脱离服务进程**）
⇒ 服务重启不再打断它（第一轮就是被服务重启打断的，详见下）。
流程按脚本自带纪律：先等空闲（连续 3 次无 cargo/rustc，20s 间隔）→ 在**干净检出**里
编 debug 二进制 → 跑真窗探针（raise 窗口 + 真鼠标 + 粘贴 ⇒ 会抢焦点，这正是被授权的部分）。

**它当场抓出的真缺陷（真跑最有价值的一次产出）**：
第一轮真跑被服务重启打断 ⇒ 跑法脚本**没有输出 `NT_E2E_JSON` 摘要行** ⇒
`OUTCOME=unknown` 而 `RC=0` ⇒ 脚本 `exit "$RC"` 给出 **0** ⇒
**任何看退出码的调用方（CI 步骤 / 守门器）会以为「过了」** ⇒ 失败静默。
⇒ 提交 `b4f3f5f0a` 修掉：只有 `outcome=pass` 才给 0，其余非 0（RC==0 且不是 pass ⇒ 按 2 计）；
`--selftest` 7 态 ⇒ **8/8**（新增「死态4：正常退出但不给摘要行 ⇒ 退出码必须非 0」，实得 2）。
⇒ 状态门侧本来就判得住（`nt_nightly_status_gate.py` 对 `outcome=unknown` ⇒ rc=1，已实测）。

**另一条归因订正（他窗报的「HEAD 编不过」是路径漂移）**：
子代理报告称 `neotrix-core/.../nt_shield/http_intercept/mod.rs:59` 留下无归属 doc 注释
⇒ 「桌面 crate 谁都编不了」。实测：该文件在 HEAD 的真实路径是
**`neotrix-core/src/l3_embodiment/nt_shield/http_intercept/mod.rs`**（不是 `l4_emotion/...`），
且其 52–64 行内容**语法正常**（那几行是「未接线规格（2026-10-21 处置）」的登记注释，
在 impl 块内，合法 Rust）⇒ 原报的「编不过」**不成立**（路径漂移 ＋ 未复验）。
⇒ 保留原判不删，另在此订正（AGENTS「他窗/环境问题类归因若被证伪，须在原记录处书面纠正」）。

**本窗这一轮的自踩（同一个坑踩两次）**：`$var` 紧跟非 ASCII 字符时，bash 会把多字节字符
算进变量名（`$fake_rc）` ⇒ `fake_rc：unbound variable`）。
我第一轮修过这个（`nt_neobot_nightly.sh` 全文加花括号），**这一轮打补丁又写进去一处**
⇒ 修法固定为：`$var` 后接任何非 ASCII 一律写 `${var}`，改完用正则全文扫一遍再 `bash -n` + `--selftest`。

### 10.18 交接最终章：后续待办（按优先级）＋ 吸收的经验

#### A. 后续待办（已全部落进 TODO.yml，116 条在账；下面是 neobot 线的收口序）

| 序 | 事项 | 状态 | 谁来做 / 卡在什么 |
|---|---|---|---|
| 1 | **一次真跑**（真窗 e2e 产出 report.md） | 跑在飞（nohup 脱离服务进程） | 等别窗构建停 ⇒ 机器空闲 ⇒ 探针才开跑；跑完把结论写回 `neobot-nightly-launchd-schedule` |
| 2 | **CI 接线**（三道新门） | 片段已写好（§10.11） | `ci.yml` 他窗在途 ⇒ 等其持有者；⛔ 状态门在 CI 上必须「读不到就跳过」 |
| 3 | **技能自带工具的授权口径** | 未动 | 唯一没动的 neobot 能力缺口：技能只能给指令，不能扩能力面；需在插件 manifest（默认 deny）上开通道 |
| 4 | **就绪度矩阵本体** | 打分器已入库 | 需逐行 grounding 的矩阵 CSV ＋ 「must 未完成即红」口径；落点等他窗收口 `nt_capability_canary` / `nt-core-capability-tree` |
| 5 | **工具隔离的沙箱级缺口** | 词法门已上 | 词法边界已逐条明写（引号段 / 命令替换 / 变量展开 / 选项值 / `file://` / `;`）；要真隔离得上容器/沙箱；另需定 `~` 的口径（与运行期洗白后的 HOME 不一致） |
| 6 | **`core.hooksPath` 巡检** | 未做（已登记 `repo-hooks-path-audit`） | 共享工作树的隐形总闸：它一失效，所有 pre-commit 门静默失效 |
| 7 | **flaky 登记** | 未做（已登记 `neobot-acp-stub-http-flaky`） | 满负载并行下偶发红、单独跑必绿 ⇒ 登记免得下一个人当缺陷追 |
| 8 | **审批面两套并存** | 未动 | ledger findings vs `review_queue` 面板的语义分裂；属他窗在途的审批线，勿并行改 |

#### B. 本轮吸收的经验（方法论，抄进 `LESSONS` 候选；本件即证据）

1. **门「没生效」和门「判绿」是两种完全不同的失败，而后者更贵**：
   `core.hooksPath` 指向已删除目录 ⇒ 所有 pre-commit 门静默失效 ⇒ 我一笔非法 YAML 落进 HEAD。
   ⇒ **共享工作树收工必查 `git config --get core.hooksPath`**（指向不存在目录 ⇒ 门全没跑）。
   ⇒ 反向探针是验证「门回来了」的唯一硬证据（装一份非法内容提交 ⇒ 必须被拦下）。
2. **同一个错犯两次，比错一次更值得记**：YAML 双引号标量里裸嵌双引号 —— 第一次门被旁路而漏过、
   第二次门回来后当场拦下 ⇒ 两次对照才是「门有没有生效」的可比证据。
3. **`$var` 紧跟非 ASCII 字符，bash 会把多字节字符算进变量名**（`$fake_rc）` ⇒ unbound variable）。
   我第一轮修过、这一轮打补丁又写进去一处 ⇒ **改完 shell 脚本一律：正则全文扫 `${var}` ＋ `bash -n` ＋ `--selftest`**。
4. **失败静默的三种形态，本轮各抓到一个**：① 退出码 0 但结论不是 pass（被 SIGTERM 打断）
   ⇒ 改「只有 pass 给 0」；② 门不存在（hooksPath 旁路）⇒ 门不会被执行；③ 判据恒绿
   （注释里宣称「摘掉会红」，实测仍绿）⇒ 变异探针实测，不许照抄宣称。
5. **子代理自报「已过」只是线索，不是证据**：本轮 6 个交卷里，3 个有实质问题
   （假变异声明 / 空检查回 0 / 漏报第二套解析器）⇒ 协调者必须**独立复验**（红测 ＋ 装饰符号 ＋
   变异探针 ＋ 干净检出），子代理的报告只当「线索清单」。
6. **共享工作树里「工作树 == HEAD」不等于「安全」**：G4 子代理报「工作树与 HEAD 逐字节一致」，
   但**共享 index** 里 `nt_routine.rs` 仍是他窗的陈旧副本 ⇒ 一次裸 `git commit` 就能把租约工作回退。
   ⇒ 每次提交后要**把自己的文件在 index 里复位到 HEAD**（新立规第 ② 步）。
7. **门名越通用越容易被并行实现撞车**（本轮撞了两次：`nt_ledger_survival.py`、`nt_verify_copy.py`）：
   ⇒ 门名要带限定词；撞名时**不覆盖已入库的那版**，而是合并版 + **逐字节证明 CI 腿行为不变**。
8. **否定断言要用对照探针**（本机 rg 在重 I/O 竞争下会静默返 0）：本轮至少一次「探针不健康」
   ⇒ 工具判「不可信」而不是「0 命中」⇒ 这个设计救了我一次「未验证写成已验证」。
9. **可观测性缺口会让「在跑」看起来像「卡死」**：跑法脚本的进度行被 Python 块缓冲扣在管道里
   ⇒ 真跑时日志空着 ⇒ 修法：`PYTHONUNBUFFERED=1`。
10. **真跑的价值常常不是「跑绿」，而是「跑出缺陷」**：本轮真跑第一次就抓出「失败静默」
    （退出码 0 但结论不是 pass）—— 夹具再多也测不出「被 SIGTERM 打断」这条路径。

#### C. 收尾清单（本窗已完成）

- ✅ `nt_worktree_gate.sh check` 已跑（存量红来自他窗 worktree 的未提交改动，不在我范围）
- ✅ 自建 worktree 全部 prune（`nt-verify-g2` / `nt-verify-genui` / `nt-verify-skills`），
  隔离 target（types/neobot/verify）共 4.2G 已清
- ✅ 交接件写入当月子目录 `docs/sessions/2026-10/handoff-neobot-g1g2-absorb-2026-10-21.md`
  ＋ **已 stamp**（改动后重 stamp，verify rc=0）
- ✅ TODO.yml 蜕皮三轮（molt rc=0，116 条在账 ＋ 逐条存活检查）
- ✅ 本窗 47 笔提交逐笔过归属门（`undeclared=0`）＋ 台账存活检查
- ⚠️ **真跑仍在飞**（detached，服务重启不影响）：结果落 `~/.neobot-nightly/`，
  门 `nt_nightly_status_gate.py` 可读；跑完后**记得把结论写回 TODO 条目**（§10.18 A.1）。
