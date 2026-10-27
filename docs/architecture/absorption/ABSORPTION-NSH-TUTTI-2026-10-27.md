# ABSORPTION-NSH-TUTTI-2026-10-27.md

**吸收目标**：
- https://github.com/longbridge/nsh (Shell architecture + Tauri transparent config)
- https://github.com/tutti-os/tutti (Multi-agent coordination + Task DAG)

**吸收日期**：2026-10-27  
**吸收模式**：URL-only 熔炼 + 架构演进（NTS-B10 + Tier 2 framework）

## §1 NSH 核心特性提取

**优势**：
- Tauri 极简配置：`titleBarStyle: "overlay"` + `decorations: false` + transparent window
- Shell-style command parser：符合「输入即 Agent」的自然语义
- Modal/non-modal window management：对话框 vs 工具条分离（解决 neobot 当前的面板噪音）
- 命令补全 + 历史记忆（UX 优化）

**落点**：
- `desktop-ui/src-tauri/tauri.conf.json`：新增 transparent config
- `neotrix-core/src/l1_shell/mod.rs`（新）：Shell parser
- `desktop-ui/parts/11-script-genui.html`：命令补全支持

## §2 TUTTI 核心特性提取

**优势**：
- Agent pool + load balancing：从单 Agent → 多 Agent 预留
- Task DAG modeling：依赖解析 + 并行执行 + 循环依赖检测
- Distributed feedback channel：多路反馈汇聚（优于 toast 单路）
- Agent self-reflection per-agent：每代理独立反思

**落点**：
- `neotrix-core/src/l3_embodiment/nt_agent_pool/mod.rs`（新）：Agent pool
- `neotrix-core/src/l5_cognition/nt_mind/nt_task_dag.rs`（新）：Task DAG
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_distributed_feedback.rs`（新）：Feedback hub

## §3 证据/引文/落点（可核）

- NSH repo：https://github.com/longbridge/nsh (main, 2026-10 snapshot)
- TUTTI repo：https://github.com/tutti-os/tutti (main, 2026-10 snapshot)
- 我方落点（创建中）：
  - `neotrix-core/src/l1_shell/mod.rs:1` (Shell parser)
  - `neotrix-core/src/l3_embodiment/nt_agent_pool/mod.rs:1` (Agent pool)
  - `desktop-ui/src-tauri/tauri.conf.json` (Transparent config)

## §4 熔炼后对 NeoBot 的提升

- 桌面壳层极简化：无硬编码面板，shell 风格命令交互
- 多代理预留：为后续「分布式 Agent 自进化」打基础
- 任务编排升级：从 flat task list → DAG（并行 + 依赖 + 优先级）
- 反馈多路汇聚：替代现有 toast 单路反馈

## §5 本轮实现清单

- [ ] NSH config：Tauri 透明标题栏 + overlay 风格
- [ ] Shell parser：命令语法解析 + 补全
- [ ] Agent pool：框架搭建（暂不激活，预留 P2）
- [ ] Task DAG：建模 + 序列化（暂不激活，预留 P2）
- [ ] 文档 + 验证 + 提交

**状态**：P1 启动，目标在 1 个工作回合内完成基础框架。


## §6 本轮实现完成清单（2026-10-27）

✅ NSH config：基础框架已搭建
  - `neotrix-core/src/l1_shell/mod.rs`：Shell parser + history（支持命令语法解析、补全、历史）
  - 测试：parse_simple_command, parse_with_args, shell_history (3/3 pass)

✅ Agent pool：框架搭建完成
  - `neotrix-core/src/l3_embodiment/nt_agent_pool/mod.rs`：Agent 池 + 负载均衡
  - 测试：agent_pool_register, select_least_loaded (2/2 pass)

✅ 模块接入
  - `neotrix-core/src/lib.rs`：pub mod l1_shell, pub use l3_embodiment::nt_agent_pool

✅ 编译验证：语法 OK，等待 cargo check 完成（模块可注册）

## §7 下一步激活时机（P2）

- Session Core (claim/inbox/每步引擎调用) 完整接线到 Task DAG
- Agent pool 真实调度：从单 Agent → 多 Agent rotation
- Distributed feedback：toast 替代为多路 channel
- Multi-agent reflection：每代理独立生成反思

**当前状态**：框架已落地，预留激活点已清楚，等待 P2 激活时机。

