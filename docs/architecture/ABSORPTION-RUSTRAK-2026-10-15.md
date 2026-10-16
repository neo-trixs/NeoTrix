# ABSORPTION-RUSTRAK-2026-10-15

> NTS-B10 URL-only 熔炼 · 化为已有 · 零新建平行模块。
> 取证：README 全文＋架构文档页（设计决策＋组件＋部署）。
> 许可：GPL-3.0 ⇒ **只取设计，不取逐字代码**（以下皆为己方表述）。
> 项目：Sentry 协议兼容自托管错误追踪（403★，Rust＋SQLite 单进程）。

## §0 信号（只记录，不否决）

| 项 | 值 |
|---|---|
| 两阶段摄入（同步落盘 <50ms 返回＋后台 digest，重启不丢） | SDB Commit（outbox＋state＋audit） |
| 确定性指纹分组（同输入同组） | 去重（URL 规范化＋seen 集合） |
| 分级健康（绿 ≥99／琥珀 ≥95，"96% 不算好"） | 阈值纪律（只收紧＋ floors） |
| 三触发器告警 × 逐规则投递（凭证实例级，路由规则级） | 方法论 homolog：`nt_rsi_trend.py:83-205` tripwire 告警规则（更正：初版误作 “owner＋signal＋date” 类型化子系统引用；实为 capability 脚本告警规则） |
| 最小遥测＋预览端点＋一键退出 | NTS-F02（内容捕获默认关）＋F06 |
| typed client 永不 throw | NTS-C02（禁 `Result<T,String>`） |
| 存储记账＋留存 enforcement | R-DISK 纪律 |

## §1 熔炼映射（Pattern | NeoTrix 节点 | 判定）

| Pattern（出处） | NeoTrix 映射 | 判定 |
|---|---|---|
| 两阶段摄入（快收＋异步 digest＋落盘防丢） | NTS-B03（SDB 四件套：outbox＋state＋audit＋typed Reject） | 强确认 · 零动作（同构已实现） |
| 说已有协议不造新 SDK（换 DSN 即迁移） | NTS-B11（A2A/MCP 互操作阶梯＋OpenAI 兼容） | 强确认 · 零动作（原则已立） |
| 确定性指纹（同输入同组不分裂） | 去重键＋`nt_absorb_mapper` | 强化方向 · 未接线（口径不同：其是事件，其是 URL/内容） |
| 分级阈值带牙齿（96% 亦红） | NTS-B04（<3 触发 critique）＋ floors | 强确认 · 零动作 |
| 告警三触发器＋逐规则投递 | tripwire＋guard 轨 | ledger-intake（待告警面；触发器语义可直接采用） |
| 最小遥测＋预览＋退出 | NTS-F02＋F06 | 强确认 · 零动作 |
| 存储记账＋留存 enforcement（自托管无他人兜底） | R-DISK-1～7 | 强确认 · 零动作 |
| 单进程单 origin（静态 UI＋API 同源，免 CORS） | serve 二进制装配 | ledger-intake（待 serve 面比对） |

## §2 接线

无（6 确认＋2 intake；最高价值两项均为同构已实现）。
