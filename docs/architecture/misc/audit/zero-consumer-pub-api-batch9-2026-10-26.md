# Zero-consumer pub API batch 9: the final 8 pending-review items

> Date: 2026-10-26
> Source: `docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-26-updated.tsv`
> Rule: public underscore-named APIs are not auto-delete candidates; each item must be independently justified.

| file | name | current state | decision |
|------|------|---------------|----------|
| `neotrix-core/src/l5_cognition/traits.rs` | `_QualitySignal` | zero consumers | registered design-only surface: staged `QualitySignal`; upstream migration `::QualitySignal` when wired |
| `neotrix-core/src/l5_cognition/traits.rs` | `_RndTask` | zero consumers | registered design-only surface: staged `RndTask`; upstream migration `::RndTask` when wired |
| `neotrix-core/src/l5_cognition/traits.rs` | `_RndResult` | zero consumers | registered design-only surface: staged `RndResult`; upstream migration `::RndResult` when wired |
| `neotrix-core/src/l5_cognition/traits.rs` | `_CognitionSnapshot` | zero consumers | registered design-only surface: staged observation DTO; upstream migration `::CognitionSnapshot` when wired |
| `neotrix-core/src/l2_perception/nt_world/nt_world_search.rs` | `_search_raw` | zero consumers | wiring candidate: expose through the L2 world facade; do not silently remove until collection decision |
| `neotrix-core/src/l2_perception/nt_world/data_source/nt_world_ofac.rs` | `_OfacSdnEntry` | zero consumers; live parser ignores it | API-change adjudication required; deletion candidate if serde model is abandoned |
| `neotrix-core/src/l2_perception/nt_world/data_source/nt_world_edgar.rs` | `_fetch_companyfacts` | zero consumers; command backend exists | API-change adjudication required; deletion candidate if XBRL plan is abandoned |
| `neotrix-core/src/l2_perception/nt_world/data_source/nt_world_edgar.rs` | `_ingest_submissions` | zero consumers | API-change adjudication required; deletion candidate if network ingest plan is abandoned |

## Governance outcome

- Batch 4-8 files previously contained only `file_1`/`name_1` placeholders and have been removed; they must not be read as audit evidence.
- This batch leaves zero unadjudicated `pending-review` items in the 2026-10-26 updated ledger.
- The three EDGAR/OFAC items need no wiring if their value is not YAGNI-proven, but any removal must be an explicit API-change adjudication because they are public symbols.

## 2026-10-26 续：裁决的**持久化**（为什么改 TSV 没用）

台账 `zero-consumer-ledger-*.tsv` 是 `nt_zero_consumer_audit.py --ledger` 的**生成物**：
每次重跑都会按 `classify()` 重算 disposition 并整文件覆写 ⇒ 手工改 TSV 的
`pending-review` 字段会被下一次 `--ledger` 静默冲掉。

R6 翻成 `design-only` 的**唯一持久化通道是 R1 基线**
（`plugins/scripts/security-wiring-baseline.txt` 里的 `ZERO_CONSUMER <file>::<name>`）：

- `classify()` 第 174 行 `if loc in baseline_items` 优先于 R6 分支 ⇒ 重算后即归 `design-only`；
- 本批 8 条已写入该基线（尾部「2026-10-26 认领（crystal/batch9 窗口）」段）。

**实测证据**（同窗复跑，非手推）：

| 动作 | `--ledger` 输出 |
|---|---|
| 追加 8 条 R1 基线条目后重跑 | design-only 1059 → 1067 · pending-review 222 → 214 |

差值恰为 8 ⇒ 8 条全部由 R6 转为 R1（`design-only`），无附带翻转。
对照组：`nt_zero_consumer_audit.py --selftest` 6 态全绿（含「pub 下划线不判删除」）。

⚠️ 边界：R1 基线只影响**零消费者台账**；`nt_security_wiring.py --strict` 对同一定位符
是否判红由它自己的基线与判据决定（本批追加前后该门输出完全一致 ⇒ 见
`SECURITY-WIRING-GATE-RED-2026-10-26.md` 的对照实测）。
