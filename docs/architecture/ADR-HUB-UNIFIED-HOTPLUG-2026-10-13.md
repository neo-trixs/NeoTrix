# ADR：统一热插拔枢纽（spine 唯一真源 / Hub 无状态 / adapter 在 neobot / 晶体宿主 / neobot GUI）

- 日期：2026-10-13 · 状态：已实施（代码 44218e614 + 未提交 4 文件）· 提交暂缓原因见 §6
- 相关：`nt_hub.rs` / `nt_capability_hub.rs`（ManifestDirSource）/ `nt_crystal_serve.rs` / `nt_core.rs` / `nt_http_engine.rs`

## 决策（5 条）

1. **spine 是运行时唯一真源**：所有能力查询/派发以 `spine` 为准，不存在第二份清单
   （`nt_capability_market.rs` 纪律：市场是查询投影，零第二真源）。
2. **Hub 无状态**：`CapabilityHub` 每次问脊柱 ⇒ 「Hub 说有、脊柱没有」结构上不可能。
3. **adapter 住 neobot**：插件清单格式（单命令/多 op 判别）在 neobot，capability-tree
   不依赖 neobot ⇒ 依赖方向 `capability-tree ← neobot ← core` 永不反转。
4. **晶体是能力宿主**：唯一同时持有 core + neobot 的进程做发现与派发
   （`CRYSTAL_DATA_DIR > config > ~/.neotrix`；`plugin::<name>` 统一调用契约）。
5. **neobot 是 GUI**：不自己发现插件（`~/.neobot/plugins` 不参与本路径），一切从
   `/v1/capabilities` 的 `plugins_dispatchable` 读（嵌套优先、平铺兼容）。

## fail-closed 规则

- 多 op 缺 op / 未知 op ⇒ Err 并列出已支持 op（不回落）；单命令给 run 之外 op ⇒ Err（不猜）。
- 二进制缺失 ⇒ health Unhealthy ⇒ executability 自动降级（不摆跑不了的工具）。
- register 不覆盖（AlreadyExists）；热重载走 `Spine::replace`（事务化）。

## 验证证据（2026-10-13 本窗实测，非转述）

- `cargo build -p neotrix --bin nt-crystal-serve` EXIT 0（1m40s；12 warnings 皆他处）。
- 端到端冒烟（ hermetic config，与本机真密钥隔离）：
  capabilities → `plugins=["plugin::echo"]` → invoke `ok:true executed:true` →
  unregister 后空 → reload 后恢复。**接线真通，非零件各自绿**。
- `cargo test -p nt_core_capability_tree`：133 passed（127+3+3）/ 0 failed。
- 变异 14/14（交接方，无本窗复跑——探针禁留工作树）。

## §6 提交暂缓（阻塞项，证据链）

- `44218e614` 自带 13 处 `nt_core_capability_tree::hub::` 引用，但 `hub.rs` 不存在
  （模块 only `nt_hub`）⇒ **提交态本身是红的**；工作树能编全靠他窗未提交的 sed 修复。
  4 文件提交若现在落地，CI 在干净检出上是红的。⇒ 等他窗改名修复提交、树绿后，再提交 4 文件。
- 另：`nt_agent.rs`（E0425）、`cli.rs`（E0592）他窗 WIP 致 lib-test profile 全红；
  非测试 profile 绿（bin 构建为证）。neobot 定向复跑 BLOCKED（非我文件，不碰）。
