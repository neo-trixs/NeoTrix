# ABSORPTION-BINARY-EXPLORER-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（117★/9 fork，
> **单 commit，无 LICENSE 文件** ⇒ 按未授权处理：**只取设计思想，不取任何
> 表达**，以下皆为己方表述）。

## §0 信号

| 项 | 值 |
|---|---|
| 本体 | 原生 macOS ipa 检查器：手写字节解析（ZIP/Mach-O/签名/supermobileprovision/asset catalog），零依赖零外调 |
| 架构 | Core/UI 硬切分（Core 永不 import UI 层）；单遍后不可变；越界读返空不崩；选择态中央化跨视图导航 |
| 洞察 | 30+ 分级规则（Critical→Healthy）＋每项“是什么/为何/咋办”＋每格式 plain-English 注释 |
| 技能 | 构建用 agent skill 随仓发布可复用 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| Core/UI 硬切分＋单遍不可变 | facade 纪律＋不可变审计台账＋`check-layer-deps` | 强确认 · 零动作 |
| 越界返空不崩 | 禁 unwrap/expect/panic＋`?` 传播（R-P 硬律） | 强确认 · 零动作 |
| 分级规则＋每项解释 | 方法论 homolog：`nt_rsi_trend.py` tripwire 告警规则＋门记录（更正：非类型化 “owner＋signal＋date” 子系统）＋provenance | 确认 · 零动作 |
| 零依赖零外调 | ADR 接缝（stdlib）＋最小依赖（Ladder ⑤） | 确认 · 方法论 |

## §2 接线

无（4 确认；单 commit 无许可源，不引任何形态）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
