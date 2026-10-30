# ABSORPTION-GLEAM-OTP-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（878★/76 fork，
> Apache-2.0；由人物页 pinned 进入，纠正昨日“无项目”误判——pinned 即项目）。
> 以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| 本体 | BEAM actor 框架类型化绑定：actor＋supervisor（static/factory）＋监督树 |
| 哲学 | let-it-crash：监督者重启崩溃子进程，分层成树；system messages 供调试 |
| 诚实 | 非全量 OTP（类型装不下的不装）；缺的开 issue 补 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 监督树（父重启子，分层） | healer（MAPE-K 自愈）＋daemon/init 监督＋`nt_core_panic_recovery.rs`（信任边界 catch_unwind 转结构化 Err） | 强确认 · 零动作 |
| 类型化 actor/消息 | NTS-C02 typed 契约 | 确认 · 方法论 |
| 装不下的不装（开 issue 补） | NTS-B10 化为已有＋intake 制（无落点不硬装） | 强确认 · 零动作 |

## §2 接线

无（3 确认；BEAM 运行时无在我方）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
