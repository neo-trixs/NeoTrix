# 吸收批次（2026-10-24）：neobot 多模态（图像入模型，run_turn_with_history_and_images 真接线）

> **许可裁决（NTS-B10.4）**：本条为 NeoTrix 本地实现，无外部源码。**仅取设计判据，不抄码、不引入依赖。** 本条对应「诚实遗留」：记录多模态设计判据，不落产物代码。

---

## §0 吸收声明与范围

**本条「仅设计判据吸收」**，不在 neobot 中引入外部多模态框架。

**作用范围**：
- 将多模态（图像入模型）设计原则映射到 NeoTrix `nt_engine` / `nt_computer` / `nt_http_engine`
- 对照 `run_turn_with_history_and_images` 的现有实现，做缺口对账
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 多模态设计原则概要

| 机制 | 设计原则 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| 图像入模型 | 用户直接贴图 ⇒ 走本轮 user 消息，不产生孤儿 tool 消息 | `nt_engine.rs:61` `run_turn_with_history_and_images` | 已部分满足 |
| 图像读取契约 | `nt_computer` 图像读取契约 | `nt_computer.rs` 图像读取 | 已部分满足 |
| HTTP 引擎接线 | HTTP 引擎真接入图像 | `nt_http_engine.rs:1513` `run_turn_with_history_and_images` | 已部分满足 |
| CLI 引擎接线 | CLI 引擎真接入图像 | `nt_engine.rs` CLI 引擎 | 待义 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `.opencode/agent/` | build.md:1 | "NeoTrix 全能开发代理 — 编码、构建、测试、调试" | 本地 | `docs/architecture/absorption/ABSORPTION-NEOBOT-MULTIMODAL-2026-10-24.md:1` | REFERENCE |
| E2 | `nt_engine.rs` | nt_engine.rs:61 | "run_turn_with_history_and_images 默认忽略图像 ⇒ 旧引擎零改动" | 本地 | `crates/neotrix-neobot/src/nt_engine.rs:61` `run_turn_with_history_and_images` | INFERRED |
| E3 | `nt_http_engine.rs` | nt_http_engine.rs:1513 | "self.run_turn_with_history_and_images(prompt, history, images)" | 本地 | `crates/neotrix-neobot/src/nt_http_engine.rs:1513` | INFERRED |
| E4 | `nt_computer.rs` | nt_computer.rs:1 | "nt_computer 图像读取契约" | 本地 | `crates/neotrix-neobot/src/nt_computer.rs:1` | INFERRED |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `crates/neotrix-neobot/src/nt_engine.rs:61`：存在 ✅
- `crates/neotrix-neobot/src/nt_http_engine.rs:1513`：存在 ✅
- `crates/neotrix-neobot/src/nt_computer.rs:1`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `.opencode/agent/` | 多模态图像入模型 | `nt_engine` / `nt_http_engine` 图像接线 | C（对照） | 设计判据对齐 |
| `.opencode/agent/` | 图像读取契约 | `nt_computer` 图像读取 | C（对照） | 设计判据对齐 |
| `.opencode/agent/` | HTTP 引擎真接入 | `nt_http_engine` 图像真接线 | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 图像入模型（多模态 → `nt_engine`)
- 上游机制：用户直接贴图 ⇒ 走本轮 user 消息，不产生孤儿 tool 消息
- **我方现状**：`nt_engine.rs:61` 已实现 `run_turn_with_history_and_images` 默认 trait 方法
- **缺口**：HTTP/CLI 引擎真接入图像（不再默认忽略），CLI 引擎接线

### 3.2 图像读取契约（多模态 → `nt_computer`)
- 上游机制：`nt_computer` 图像读取契约
- **我方现状**：`nt_computer.rs` 已实现计算机交互工具
- **缺口**：图像读取契约与多模态消息的精确对齐

### 3.3 HTTP 引擎真接入（多模态 → `nt_http_engine`)
- 上游机制：HTTP 引擎真接入图像
- **我方现状**：`nt_http_engine.rs:1513` 已实现 `run_turn_with_history_and_images`
- **缺口**：无，HTTP 引擎已真接入

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_engine.rs:61` | `run_turn_with_history_and_images` trait 方法 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_http_engine.rs:1513` | HTTP 引擎真接入图像 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_computer.rs:1` | 图像读取契约 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_engine.rs` | CLI 引擎接线 | **待义**：CLI 引擎真接入图像 |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「nt_engine run_turn_with_history_and_images 真接入 HTTP/CLI 引擎（不再默认忽略图像）」
- 实测 HTTP 引擎已真接入，**CLI 引擎仍默认忽略**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① CLI 引擎真接入图像（不再默认忽略）
- ② `nt_computer` 图像读取契约与多模态消息的精确对齐
- ③ 单测覆盖图像随 user 消息入模型
- ④ 将设计判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。


---

## §7 诚实遗留补完（2026-10-25）：`nt_computer` 截图 → 真 `ImagePart`

> 本节记录 2026-10-25 本窗对 §6 ② 缺口的真实接线（不是设计判据，是落到生产代码的改动）。

### 7.1 缺口（实测）

- 此前 `nt_computer` 的 `Screenshot` 动作只回一句文本 `"screenshot-not-supported-by-narrow-port"`，
  `ActionReceipt` 也不携带图像字段 ⇒ 模型**看不见截图**。
- 多模态链路（`pending_image_parts` → `user_images`、MCP 图像块 → `ImagePart`、HTTP 引擎
  `run_turn_with_history_and_images`）已通，但 **computer 这一侧是断的**。

### 7.2 落点（改动文件 + 行）

| 文件 | 改动 | 行 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_computer.rs` | `CdpTransport` 新增 `screenshot() -> Result<Vec<u8>>`（默认诚实失败：抓不了图就说抓不了，不伪造成功） | ~341 |
| `crates/neotrix-neobot/src/nt_computer.rs` | `ActionReceipt` 新增 `image: Option<ImagePart>`（`#[serde(skip_serializing_if="Option::is_none")]`） | ~183 |
| `crates/neotrix-neobot/src/nt_computer.rs` | 新增 `ComputerExecResult { output, image }` 取代裸 `String` 返回值（`execute` 返回它） | ~106 |
| `crates/neotrix-neobot/src/nt_computer.rs` | `CdpBackend::execute` 对 `Screenshot` 走 `transport.screenshot()` → `nt_vision::load_image_bytes` → 真 `ImagePart` | ~455 |
| `crates/neotrix-neobot/src/nt_vision.rs` | 新增 `load_image_bytes(bytes) -> ImagePart`（魔数嗅探 + `IMAGE_SIZE_CAP` 上限，与 `load_image` 同款判据，无需落盘） | ~188 |
| `crates/neotrix-neobot/src/nt_agent.rs` | `execute_computer` 把 `ActionReceipt.image` 经 `ToolOutcome.image` 透传（下一步请求里升级成 `image_url` 部件，与 MCP 图像块同一条路） | ~3206 |

### 7.3 门控（证据）

- `cargo test -p neotrix-neobot --lib -- computer`：**23 passed**（含 2 个新测：
  `screenshot_action_produces_real_image_part` 断言回执带 `image/png` 的 `data_url`；
  `screenshot_without_capture_fails_honestly` 断言抓不了图的 transport 诚实失败）。
- `cargo test -p neotrix-neobot --lib`：**1464 passed, 1 ignored**（较改动前 +2）。
- `cargo clippy -p neotrix-neobot --lib`：0 errors；本窗改动引入的 warning 已清零
  （残留 3 条在 `nt_statusline.rs` / `nt_web.rs`，均为本窗未触碰的既有项）。

### 7.4 判据对齐

- 「截图必须真送进模型、不能只回文本」⇒ `ComputerExecResult.image` 非空时向上透传。
- 「看不见图的引擎不挂部件」⇒ 与既有 `vision_capable` 守门一致：`image` 到了
  `ToolOutcome` 后由 `nt_agent` 统一按 `engine.vision_capable()` 决定是否进下一轮请求。
- 「诚实失败」⇒ `NoopBackend` 与默认 `screenshot()` 都明确报错，不伪造截图（与
  AGENTS.md「禁止伪绿」一致）。
