# ABSORPTION-GPUI-TICKETS-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：目录页＋README 全文
> （huacnlee/gpui-shell-benchs `apps/tickets`，GPUI 原生渲染 helpdesk demo）。
> 许可未核实 ⇒ 只取设计。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| 本体 | JS 写原生 UI（无 DOM/浏览器）的 helpdesk 整机 demo：board＋inbox＋customers＋通知＋SLA＋双主题＋localStorage |
| 可测性 | `gpui-shell check` 单次渲染；28 种 UI 态物化脚本；seed 计数/SLA/CSV 单测；`types` 生成 d.ts 供编辑器检查 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| demo 即 bench（28 态物化＋seed 断言） | E4 探针（`nt_e4_longctx.py`，自证＋实测分离）＋bench 全表诚实 | 强确认 · 零动作 |
| 类型生成供编辑器 | facades＋typed 契约（NTS-C02） | 确认 · 方法论 |

## §2 接线

无（2 确认；无 UI 运行时在我方，不引）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
