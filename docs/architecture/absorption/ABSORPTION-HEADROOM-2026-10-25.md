# 吸收记录：headroomlabs-ai/headroom（2026-10-25）

## 来源与许可
- 仓库：https://github.com/headroomlabs-ai/headroom（Apache License 2.0，已 web 核实存在）
- 核心机制：本地运行的 LLM 输入/输出压缩（CacheAligner → ContentRouter → CCR；SmartCrusher/CodeCompressor/Kompress-v2-base）；可逆压缩（原文本地缓存，按需检索）；`headroom learn` 从失败会话挖出纠正写入 CLAUDE.local.md/AGENTS.md；跨代理共享记忆与去重；MCP server。

## 证据/引文
- 源：README「What it does」，"20% fewer tokens for coding agents... Compression runs on your machine"（https://github.com/headroomlabs-ai/headroom/blob/main/README.md）
- 源：README「headroom learn」，"mines failed sessions and writes corrections to CLAUDE.local.md ... AGENTS.md ... GROK.md"（https://github.com/headroomlabs-ai/headroom/blob/main/README.md）
- 落点：docs/architecture/misc/misc/README.md:1 —— 架构阅读索引，对标共享记忆/可检索上下文（本仓仓内文件，存在）
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/mod.rs:1 —— 浏览器/网页内容处理，对标 tool outputs / logs 压缩对象（本仓仓内文件，存在）
- 落点：neotrix-core/src/l1_action/nt_hook_exec.rs:1 —— hook 执行，对标代理动作/工具调用可被拦截处理（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入 headroom 代理/网络服务；仅蒸馏「可逆压缩 + 从失败会话回写纠正」方法论，落点为索引 + browser engine + hook_exec。
- 「原文本地缓存，按需检索」与 AGENTS.md 本地优先、无外部推送规则相容。

## 落点（file:line）
- docs/architecture/misc/misc/README.md
- neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/mod.rs
- neotrix-core/src/l1_action/nt_hook_exec.rs

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
