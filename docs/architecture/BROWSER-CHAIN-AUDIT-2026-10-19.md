# 浏览器能力链审计与 camofox 替代判定（2026-10-19）

> **触发问题**：「camofox server 是否要重构到 NeoTrix 自己的能力替代？梳理所有上下链条能力阶段与技术能力节点的实现。」
> **取证方式**：全仓 grep + 逐文件读；本表节点均附 file:line 判据，复跑命令见 §6。
> ⚠️ 快照纪律：本文数字/状态为 2026-10-19 实测；他窗并发改动会使个别值漂移，判据以复跑为准。

---

## 0. 结论先行

1. **代码面替代已完成，不需要"再重构一遍"**。camofox 外部引擎已于 2026-10-12（commit `056b39b4f`）从 `nt_world` 爬取桥接面退役；台账落于 `config/capability_systems.toml:168`（`id = "camofox_stealth_engine"`，`disposition = "deprecated"`）；自有替代 = `NetworkStrategy::Stealth`（reqwest + `crawl::stealth::Fingerprint::random()` 指纹轮换）；**守门棘轮** = `crawl_bridge.rs:421` 测试「桥接面不含外部浏览器引擎」（camofox/playwright/browser_automation 列入禁止名单，加回必红）。
2. **退役的四个判据（吸收纪律的样本）**：① 硬依赖且无降级（`Command::new("camofox")` 无 fallback，缺二进制即全盘失败）；② 两个能力是**假实现**（`_self_healing_dom` 只打日志、`_verify_bypass_rate` 硬编码 0.98）。⇒ 新外部引擎接入须满足：有降级路径 + 真实现 + 经适配器隔离（对照 NTS-B10 与 `nt_file_ability` 引擎注册表先例）。
3. **剩余体外引用只在 agent 技能层**：`~/.agents/skills/{camofox-cli,camofox-browser,reddit}`（用户级文件，不在本仓）——批次 VII/VIII/X 的浏览器复测正走此路；`plugins/skills/` 内 **camofox 零引用**。
4. **不建议重建「camofox server 等价物」**：其核心价值 = camoufox（补丁 Firefox 反检测浏览器**本体**），重建成本与「最小自研」纪律冲突。真实缺口不在「再写一个浏览器」，在**四个节点**（§4），且每个缺口的收口点都已有骨架。
5. **保留 camofox 作外部独立 oracle**：批 VII §17 配方的「真 click/type 唯一可信」取证来自外部工具；若自研驱动自研 UI，「证据独立性」下降（自证偏差）。

---

## 1. 能力链阶段图（自上而下）

```
┌ 阶段 0  Agent 编排面 ────────────────────────────────────────────────
│  neotrix browse / browse-act / web / search（CLI）
│  MCP 工具面（仅 2 冻结工具）· 晶体薄客面（/v1/capabilities/invoke）
│  技能层（体外）：~/.agents/skills camofox-* ←── 唯一残留外部引用
├ 阶段 1  能力派发/登记面 ─────────────────────────────────────────────
│  Spine + DispatchFn（唯一活回路）· 能力树 326 节点 · 晶体能力宿主
│  台账 config/capability_systems.toml + 门 check_capability_inventory.sh
├ 阶段 2  浏览器控制面（自研） ─────────────────────────────────────────
│  BrowserEngine（Mock/Http/ChromeHeadless/Cdp 四后端）
│  动作词表 BrowserAction（20+）· 会话/Cookie/策略/礼貌 · refs 快照表
│  verify-first 动作回执 · 身份 AuthConfig（NEOTRIX_AUTH_*）
├ 阶段 3  引擎/传输面（执行者） ────────────────────────────────────────
│  Http（reqwest+scraper）· ChromeHeadless（--dump-dom）· Cdp（chromiumoxide）
│  computer_cdp（neobot 交通层）· UniversalBrowser · X 自动化 · _StealthBrowser
│  常驻晶体 web_act（单会话单次）
├ 阶段 4  computer-use（GUI 动作） ─────────────────────────────────────
│  ComputerAction 9 动作 · 后端注册（Noop 诚实失败）· 租约/refs/verify_after
│  生产注册点：desktop-ui/src/main.rs:85
├ 阶段 5  观测/取证面 ─────────────────────────────────────────────────
│  快照/GetText/截图 ✓ · verify-first 回执 ✓
│  console/failed_requests：字段在、填充缺（CDP 事件订阅在途）⚠️
├ 阶段 6  反检测面 ────────────────────────────────────────────────────
│  crawl stealth（自有，活）· _StealthBrowser（自有，未接）
│  camofox/camoufox（体外，仅技能层）
├ 阶段 7  原生真机面（非浏览器） ──────────────────────────────────────
│  real-window-probe（winlist.swift + cliclick 真鼠标/键盘 + ledger 对账）
└ 阶段 8  爬取桥接面（HTTP 级） ────────────────────────────────────────
   4 bridges（Spider/Fetcher/UnifiedCrawler/Resilient）+ 棘轮守门
```

---

## 2. 逐节点明细（判据 file:line）

### 阶段 0 — Agent 编排面
| 节点 | 实现 | 状态 |
|---|---|---|
| `neotrix browse <url>` | `entry/browse.rs:17`（`--json`；`NT_BROWSE_BACKEND=http|chrome|cdp|mock`，:22） | 活 |
| `neotrix browse-act <file>` | `entry/browse.rs:175`（BrowserAction JSON 数组；面板在全部校验通过后印，:213 修过真缺陷） | 活 |
| `neotrix web fetch` | `entry/web.rs:29`（UniversalBrowser；注释自认「补缺口」） | 活 |
| `neotrix search` | CLI（搜索面，见阶段 8 引擎） | 活 |
| MCP 工具面 | `entry/nt_mcp_server.rs:38/43`（仅 `consciousness_status/tick` 两冻结工具） | **无浏览器工具** ⚠️ |
| 晶体薄客面 | `bin/nt_crystal_serve.rs:634-636`（`web_search`/`web_fetch`/`web_act` 能力；:892 ops 协议 `read|write|bash|web_search|web_fetch`） | 活 |
| 技能层（体外） | `~/.agents/skills/{camofox-cli,camofox-browser,reddit}`（camofox CLI server :9377） | 活（外部） |

### 阶段 1 — 能力派发/登记面
| 节点 | 实现 | 台账裁定 |
|---|---|---|
| Spine + DispatchFn | `crates/nt-core-capability-tree/src/{spine,dispatch}.rs` | `spine`（唯一活回路） |
| 能力树 326 节点 | `crates/nt-core-capability-tree/src/registry.rs` | `active` |
| 晶体能力宿主 | `bin/nt_crystal_serve.rs`（`/v1/capabilities/invoke` 真执行） | `active`（d143c462） |
| neobot 进程注册 | `crates/neotrix-neobot/src/nt_capability_registry.rs` | `active` |
| 能力体系台账+门 | `config/capability_systems.toml` + `plugins/scripts/ops/capability_inventory_gate.py`（20 体系，防新增/防漂移） | — |

### 阶段 2 — 浏览器控制面（自研，l1_action/nt_io/nt_io_browser_engine/）
| 节点 | 实现 | 状态 |
|---|---|---|
| BrowserEngine + 4 后端 | `mod.rs`（自述「自研最小无头浏览器内核」，后端表 Mock/Http/ChromeHeadless/Cdp） | 活 |
| 动作词表（20+） | `types.rs:10`（Navigate/Click/Type/Screenshot/GetContent/Scroll/FillField/SelectOption/Check/Uncheck/Press/GetText/Upload/Sleep…） | 活 |
| 会话/Cookie/策略/礼貌 | `session.rs` · `cookies.rs` · `policy.rs` · `engine/nt_politeness.rs` | 活 |
| refs/原子快照 | `nt_snapshot.rs`（`[id] type name`；`resolve()`→selector；MAX_ROWS 200；EVO-04 step1） | 活（step2 未做） |
| verify-first 回执 | `types.rs:187-208` VerifyBlock{final_url,http_status,text_len,links,forms,console_errors,failed_requests} | 骨架活、console 空 ⚠️ |
| 身份 | AuthConfig + `NEOTRIX_AUTH_SITE/TOKEN_FILE`（`browse.rs:76-77`） | 活 |

### 阶段 3 — 引擎/传输面
| 节点 | 实现 | 状态 |
|---|---|---|
| Http 后端 | reqwest + scraper（async，表单提交） | 活 |
| ChromeHeadless 后端 | 系统 Chrome `--dump-dom`（禁 user-data-dir，R-P38） | 活 |
| Cdp 后端 | chromiumoxide（真点击/输入/选择/勾选/按键；双向 cookie 同步；feature `stealth-net`） | 活 |
| computer_cdp | `crates/nt-computer-cdp/`（CoreCdpTransport/`computer_backend()`/SharedCdp/`register()`:234） | 活 |
| UniversalBrowser | `nt_io/universal_browser.rs`（PlatformConfig{fetch,twitter,futong,custom}；CookieStore；融合 stealth_browser+media CookieJar+social auth+channel 路由） | 活（web fetch/X 登录消费） |
| X 自动化 | `l2_perception/nt_world/social_access/nt_x_browser.rs`（chromiumoxide `page.evaluate`） | 活 |
| _StealthBrowser | `l3_embodiment/nt_shield/nt_shield_stealth_net/stealth_browser.rs:49`（undetected Chromium via CDP + fingerprint 注入；下划线前缀=退役命名惯例） | **无生产消费者**（仅自身测试，一处 `#[ignore]`） |
| 常驻晶体 web_act | `bin/nt_crystal_serve.rs:1197`（navigate/click/type/text/shot；**单会话单次语义**；断连重置重试 2 次；scheme 守卫） | 活 |

### 阶段 4 — computer-use（GUI 动作）
| 节点 | 实现 | 状态 |
|---|---|---|
| ComputerAction 9 动作 | `crates/neotrix-neobot/src/nt_computer.rs:19`（navigate/click/type/key/scroll/screenshot/read_file/write_file/list_files） | 活 |
| 后端注册 + 诚实失败 | :95 ComputerBackend trait; :104 NoopBackend; :470-477 register_computer_backend | 活 |
| 租约/refs/验证 | :508 LEASE_REGISTRY; :525 register_lease; RefTable; verify_after | 活 |
| 生产注册点 | `desktop-ui/src/main.rs:85`（`nt_computer_cdp::register()`） | 活 |

### 阶段 5 — 观测/取证面
- 快照（title/正文/链接表/表单表）+ GetText + Screenshot：活（ChromeHeadless/Cdp）。
- `console_errors` / `failed_requests`：**字段已定义（types.rs:206/208），setter 不存在**；注释自认「CDP 事件订阅在途」⇒ 与 camofox `console`/`errors` 命令对账 = **缺口 P1**。
- Playwright trace.zip：无对应 ⇒ 缺口 P3（可选）。

### 阶段 6 — 反检测面
- 自有（活）：`crawl/stealth.rs`（SessionPool/Fingerprint）+ `crawl/humanize.rs`（拟人化延迟）+ `NetworkStrategy::Stealth`（`source/network_access.rs`）。
- 自有（未接）：`_StealthBrowser`（chromiumoxide `enable_stealth_mode()` + proxy 注入 + fingerprint JS）——复活它比新建引擎便宜，作为「自持反检测浏览器」的候选路径。
- 体外：camofox/camoufox（补丁 Firefox），仅技能层。

### 阶段 7 — 原生真机面（非浏览器）
- `plugins/skills/dev-tools/real-window-probe/`（SKILL.md + `winlist.swift` + `raise-click.sh` + `type-atomic.sh`；2026-10-18 配方：动作自证/焦点原子/截图与 z-order 无关/三面对账）。

### 阶段 8 — 爬取桥接面（HTTP 级，非浏览器）
- 4 bridges：`crawl_bridge.rs:383`（Spider/Fetcher/UnifiedCrawler/Resilient）。
- 棘轮：`crawl_bridge.rs:421`「桥接面不含外部浏览器引擎」（禁止名单 = camofox/playwright/browser_automation；变异证据注释在案）。
- 关键词：**这是设计意图**——爬取/搜索面（知识吸收）走 HTTP 级 stealth，「浏览器引擎」被结构性挡在门外。

---

## 3. camofox server 功能对账表

| camofox 面 | 自研对应 | 判定 |
|---|---|---|
| open/close/navigate/go-back/forward | Navigate ✓；会话生命周期由 CLI/晶体承载（非 server 型交互面） | ≈对齐（多标签无 → P3） |
| snapshot + refs | `nt_snapshot.rs` ✓（L/F refs 表） | ≈对齐 |
| click/type 真输入 | Cdp 后端 ✓（含 select/check/uncheck/press） | 对齐 |
| screenshot | ✓（ChromeHeadless/Cdp） | 对齐 |
| get-text/get-links/get-url | GetContent/GetText ✓ | 对齐 |
| wait | WaitForElement/Sleep 动作 ✓ | 对齐 |
| **console/errors** | 字段在、填充缺（CDP 事件订阅在途） | **缺口 P1** |
| **多步流程一体（server 交互式）** | browse-act 单进程动作数组 ✓；晶体 web_act = 单会话单次 ⚠️；**API 面无跨调用会话续存** | **缺口 P0** |
| trace（trace.zip） | 无 | 缺口 P3（可选） |
| 反检测浏览器本体（camoufox） | reqwest 指纹 stealth（crawl 面）✓；`_StealthBrowser` 未接 | 候选（不阻塞） |
| auth 会话/登录 | AuthConfig + UniversalBrowser/social login（OAuth2/Cookie/Manual） | ≈对齐 |
| 下载 | Download 动作 ✓ | 对齐 |
| 多标签/tabs | 无 | 缺口 P3 |

---

## 4. 判定与建议

**判定：不重建 camofox（本体）；补四个节点，保留外部 oracle。**

| 优先级 | 动作 | 落点（已核实的骨架） |
|---|---|---|
| P0 | 晶体 `web_act` 升级：`{ops:[...]}` 动作数组 + 会话续存（一次 invoke 内多动作 + snapshot 输出） | `nt_crystal_serve.rs:1197 web_act_blocking` + :634 能力描述；薄客户端即得可编排面 |
| P1 | `console_errors`/`failed_requests` 实体化（CDP 事件订阅落地 + 回执暴露） | `nt_io_browser_engine/types.rs:206/208` + `engine/nt_cdp.rs` |
| P2 | MCP 工具面加 `web_act`/`web_fetch`/`web_search`（对齐 batch IX MCP 接线模式） | `entry/nt_mcp_server.rs` tool_catalog（当前 2 冻结工具） |
| P3 | （可选）多标签/常驻会话 + trace | browser_engine session 层 |
| 候选 | 复活 `_StealthBrowser` 作为自持反检测浏览器（chromiumoxide stealth 路径） | `l3.../stealth_browser.rs`（现无消费者） |
| 纪律 | camofox 技能层保留为**外部独立 oracle**；⛔ 不得加回爬取桥接面（棘轮会红；退役判据见 §0.2） | `crawl_bridge.rs:421` |

**为什么不是「全盘自研」**：camofox 的真正差异值是 camoufox 补丁 Firefox（反检测**二进制**）。工程上重建它 = 数人年且违背最小自研；本仓既有 doctrine（NTS-B10：能力方法论自持 + 引擎可插拔；先例：doc-parse 引擎注册表、`nt_file_ability` 适配器链）指向的正是「补节点 + 引擎可选」。

---

## 5. 诚实边界

- `agentic_browse`（`l2_perception/nt_world/crawl/agentic_browse.rs`，"browser-use 式 LLM 任务循环"，能力树节点 `nt_world_browse_auto::agentic_browse`）：**生产消费者仅自查线**（`l6_meta/healing/nt_core_self_test_integration.rs:142`）⇒ 按台账语义属「dormant 嫌疑」，未计本链活跃面。
- `plugins/skills/` 内 camofox 零引用（已 grep 证）；技能层清单为 `~/.agents/skills/` 层面快照，用户级文件可能随会话漂移。
- 本表不含本次批次（X/XI）的修复面；批次证据见交接 §20。

## 6. 复跑命令

```sh
rg -n "camofox" config/ neotrix-core/src --glob '!*.md'
rg -n "console_errors|failed_requests" neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/
sed -n '383,392p;421,437p' neotrix-core/src/l2_perception/nt_world/source/crawl_bridge.rs
rg -n "web_act" neotrix-core/src/bin/nt_crystal_serve.rs | head
rg -n "register_computer_backend|nt_computer_cdp::register" --glob '*.rs' . | rg -v target
```
