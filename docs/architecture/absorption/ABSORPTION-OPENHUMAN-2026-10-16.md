# ABSORPTION-OPENHUMAN-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页＋AGENTS.md 全文＋
> `docs/plans/jev-tool-search-baseline.md` 全文＋`developing/jev` 全文＋
> `features/token-compression`（TokenJuice）全文。
> 许可 GPL-3.0 ⇒ **只取设计，不逐字**（以下皆为己方表述）。

## §0 信号

| 项 | 值 |
|---|---|
| Jev 基线（160 intent，215＋1000 工具） | embedding top-20＋Jev 一判＝product 默认（top-1 62%/top-3 66.7%）；family 策略 Composio 切片 80.3/87.9；瓶颈在检索不在决策（BM25 recall@20＝Jev top-3）；needless 26→1（`none`＋Noul 弃权）；Direct 工具不进搜索；延迟 p50 1.3–1.5s |
| Jev 三问型 | Choice（255 cap）＋Score＋Noul；工具搜索＝Choice＋Noul 同请求；路由凭据逐搜解析（不缓存）；无 embedder 即拒（不浪费一跳） |
| TokenJuice | 七类检测→专用压缩→CCR（SHA-256＋`⟦tj:hash⟧`）→handle 预览＋三只读 query 工具；省额按 model/compressor 归因；规则三层 overlay；失败回退永不大过原文 |
| 链门 | crate 单向依赖链＋CI 门强制（dev 免）；Outcome＜T＞ 控制器契约；测试外置 `<module>_tests.rs` |
| 会话 | transcript 即模型所见；compaction 永不擦除（封代＋父链）；resume 冻结 prompt 保 prefix 缓存；工具表入 transcript 随恢复 |
| 自治 | 默认关＋永恒底线（cred 商店/遍历恒禁）；quoted heredoc 是数据 |
| 观测 | capture 代理录 inference 请求体（cache_key 跨 turn 一致性断言） |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 瓶颈在检索＋needless 26→1（弃权） | `skill_registry.rs:135-174`＋nt_jev 校准 | 确认＋intake 同 JEV7（路由弃权纪律，同一项，不另立） |
| Direct 工具不进搜索 | DirectLlm 兜底（Layer-4） | 确认 · 零动作（方向一致：高频直达） |
| 无 embedder 即拒（省一跳） | NtFreePoolAsk 复用订阅（零额外成本） | 确认 · 方法论（缺啥别硬调，fail-open） |
| 七类检测→专用压缩→CCR 可恢复 | `addressable_store.rs:118`＋campaign 快照＋`cost_attribution.rs` | 强确认 · 零动作（其 CCR≈我不可变台账＋快照；省额归因≈我用量归因） |
| 失败回退永不大过原文 | SDB typed Reject＋compaction fail-open | 强确认 · 零动作 |
| 规则三层 overlay（builtin/user/project） | config 分层＋门分级 | 确认 · 零动作 |
| crate 链 CI 门 | `check-layer-deps.sh --strict` 棘轮 | 强确认 · 零动作 |
| Outcome＜T＞ | NTS-C02（禁 `Result<T,String>`） | 强确认 · 零动作 |
| compaction 永不擦除＋resume 冻结 | 不可变审计＋快照＋prefix 稳定（ledger-summary 启发同源） | 强确认 · 零动作 |
| 默认关＋永恒底线 | shield policy（allowlist＋后果动词） | 强确认 · 零动作 |
| capture 代理＋cache_key 断言 | token 漂移门＋`nt_lock_audit` | 确认 · 方法论 |

## §2 接线

无（11 确认；弃权纪律与 JEV7 同一项 intake，不 double-count）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
