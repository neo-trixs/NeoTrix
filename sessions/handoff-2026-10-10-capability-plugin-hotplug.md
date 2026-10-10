# Handoff — 能力插件热插拔设计 + 线 A 代理落地（2026-10-10）

> 窗口主线：① 产出「以晶体内核为核心的能力插件热插拔」设计文档；
> ② 按设计执行 P1/P3/P5。**设计稿有 3 处需现场核实后校正**（见 §3，本窗口最值钱的产出）。

## 1. 结论一句话

**不需要新造热插拔 —— 三条设计早已在案，只是断在半路。**
本轮补完了其中两条：`线 A 代理客户端`（P1）+ `模型可见面跟上代理`（P3），
并给这段契约上了门（P5）。

## 2. 交付物

| 文件 | 状态 | 内容 |
|---|---|---|
| `docs/architecture/DESIGN-crystal-capability-plugin-hotplug-2026-10-10.md` | 新增 381 行 | 设计正文（§0–§8）+ **§5bis 执行记录含三次校正** |
| `crates/neotrix-neobot/src/nt_core.rs` | 改 | `invoke_capability` / `parse_capability_invoke` / `post_with_auth_json_body_on_error` / `invoke_url` / `CapabilitiesInfo::dispatchable_now` + 5 条测试 |
| `crates/neotrix-neobot/src/nt_agent.rs` | 改 | `proxy_to_crystal` + `CrystalProxyOutcome`；`execute_capability_invoke` 的 `Ok(None)` 分支走代理；`note`/`next_work` 改动态；**并修 3 处因 P1 而过期的注释**（「本函数只能说明未执行」「计数待执行端口落地后」—— 端口与代理都已落地，留着会误导下一个 agent） |
| `crates/neotrix-neobot/src/nt_http_engine.rs` | 改 | `paired_crystal_dispatchable()`（已配对才探网络，只缓存成功）；`capability_market_ids()` = 本进程 ∪ 配对晶体 |
| `scripts/check-capability-proxy-gate.sh` | 新增 | 5 项接线契约门（**已做破坏反证**） |

## 3. ⭐⭐ 三次设计校正（**下一个窗口先读这段**）

设计稿有 3 处是「重造已存在的东西」或「把有意边界误判为缺陷」。动手前的
现状核实把它们拦下来了 —— 方法论：**动手前先 grep 现场，别信自己的设计记忆**。

| # | 设计稿 | 现场真相 | 处置 |
|---|---|---|---|
| ① | M-1「manifest 加 `input_schema`」 | `ManifestEntry` **已有** `input_schema_json` + `input_schema()`，`trade_kb` 已填到字段级 | **取消 P2，零改动** |
| ② | F2「`tool_schemas` 硬编码 ⇒ 能力不可见」 | `capability_market_ids()` **已在查市场**（`dispatchable_ids()`）；硬编码的只是内建工具（本就该硬编码） | **F2 改判**，真缺口是 ③ |
| ③ | F1「`CrystalPlugin` 无 `invoke` = 缺陷」 | trait 契约原文「每项必须对应一个可调用的 **`pub` API**」，`health`/`fetch_rows` **确实是** pub API —— 不经 `capability_invoke` 是**有意边界**（名录 ≠ 电网） | **取消 P4**（加派发口会扩面模型可调用面 + 把阻塞网络调用塞进 async） |

⇒ 原设计的 F1/F2/F4 三条「扁平缺陷」里，**2 条改判、1 条（F3 客户端缺失）是真的**。

## 4. 真正做掉的

### P1 — 线 A 客户端（补完 2026-10-08 已裁决但半建成的方案）

`nt_crystal_serve.rs` `/capabilities/invoke` 早就存在（头注明写「晶体是唯一
同时持有 core+neobot 的进程 ⇒ 薄客户端代理过去，**不反转依赖也不新 crate**」），
但**客户端零调用**（`rg 'capabilities/invoke' --glob '*.rs'` 只命中服务端自述）。

现在：薄进程 `capability_invoke` 在本进程无实现时 → 代理到晶体 → 成功与本地
派发**同判词**（`ok:true` + 成功后才 `record_dispatch`）。

⭐ 测试 `invoke_capability_over_real_socket_roundtrip` 起**真 socket**，
断言 POST 路径 / `Authorization: Bearer` / `{id,input}` body /
**非 2xx 也读 body**（保住 `known` 自救线索）—— 这是 R-P79 要的生产路径证据。

### P3 — 可见面跟上代理（P1 连带暴露的真缺口）

⭐ **P1 做完立刻发现**：`capability_market_ids()` 只取**本进程**派发器 ⇒
薄进程里 `capability_invoke` 根本不摆上桌 ⇒ **刚打通的代理模型永远用不到**
（「导出 ≠ 接入」的同型，只是发生在可见面这层）。

修：`CapabilitiesInfo` 增 `dispatchable_now`（服务端已上报、客户端此前不解析），
`capability_market_ids()` = 本进程 ∪ 配对晶体派发面（**只在已配对时**探网络，
`OnceLock` 且**只缓存成功** ⇒ 晶体恢复可自愈）。

### P5 — `scripts/check-capability-proxy-gate.sh`

守「服务端 ⇄ 客户端 ⇄ 可见面」五项接线契约（A1 端点 / A2 客户端入口 /
**A3 `Ok(None)` 分支真调代理** / A4 双侧 `dispatchable_now` / A5 非 2xx 读 body）。

⭐ **L8 反证已做**：临时树里把 A3 调用改名 ⇒ 门**正确转红**并点名
「代理成了死代码」；恢复后 5/5 PASS。⛔ 未在工作树上破坏。

## 5. 门记录（R-SCAN-3，均 2026-10-10 实测）

| 闸 | 值 | 命令 |
|---|---|---|
| neobot 单测 | **692 passed / 0 failed** | `cargo test -p neotrix-neobot --lib` |
| core 全目标 | rc=0 | `cargo check -p neotrix --all-targets` |
| 死锁 | rc=0，可疑 **0** | `python3 scripts/ops/nt_lock_audit.py neotrix-core/src` |
| feature 门控 | rc=0 **PASS** | `bash scripts/check-feature-gates.sh --quick` |
| 新门 | rc=0 **PASS(5/5)**，破坏 A3 转红已证 | `bash scripts/check-capability-proxy-gate.sh` |

## 6. ⚠️ 未做 / 未验（下一个窗口的入口）

1. **未做端到端**：没起真 `nt_crystal_serve` + 真 `neobot pair` 走通薄进程调用。
   单测是真 socket mock，服务端 handler 本轮**未改动也未跑**。
   ⇒ 若要 E2E：起 serve → `neobot core pair` → 观察 `capability_invoke` 列表
   是否含 `NT-ACT::nt_act_trade::trade_kb` 且 `executed:true`。
2. **`paired_crystal_dispatchable` 晶体不可达时每轮多一次短探测**（约 3s，
   用 `ROUTE_PROBE_SECS`）。已配对是「晶体曾在线」的强信号，但晶体崩溃后
   会持续探测直到恢复。若观感差，可加失败冷却。
3. **原设计 §7 两处待裁决仍开放**：① 生成器放晶体侧后桌面端如何拿 schema；
   ② generic `capability_invoke` 的 `capability_id` 是否收窄到只认 manifest id。
4. **显式工具面（AgentRouter 范式：一操作一工具）未做** —— 原 P3 方案，
   现改为「可见面并入晶体派发面」（改判后范围更小）。若要做：
   从 `dispatchable_ids` + `market::manifest_entry(id).input_schema()` 机械生成，
   ⚠️ 只对 `Executability::Executable` 生成（`DeclaredOnly`/`Scaffold` 生成出来
   只会白试，与「挂了却摆上桌」同害）。

## 7. 兜底

未提交改动均在主工作树，`git status --porcelain` 可见 4 个改文件 + 2 个新文件
（设计文档 + 新门）。按 AGENTS.md：提交须 `git commit --only <我的文件...>`。

## 8. 方法论教训（本窗口）

- **动手前先 grep 现场**：三次校正都是「设计记忆 vs 现场真相」的碰撞。
  本窗口我自己在设计阶段就重造了 2 个已存在的东西 + 误判 1 个有意边界 ——
  若直接照设计稿实施，会写出「manifest 加字段」这种零价值改动，
  并把阻塞网络调用塞进 async future。
- **L11 复踩**：`cargo check ... | tail` 的 `$?` 是 `tail` 的。本轮两次
  靠 `> log 2>&1; echo $?` 才拿到真退出码。
- **L8 反证要真做**：新门只跑「PASS」不构成证据；在**临时树**里破坏一处
  看它转红才算数（⛔ 别在工作树上破坏 —— 他窗并发，且恢复动作本身有风险）。
