# DOMAIN-AUDIT-2026-10-16 — 全域冗余与缺陷审计（首版基线）

> 覆盖：Rust 2900 文件（core 2520＋crates 342）结构面＋门面实跑 10 门。
> 结论先行：**结构零可并（名频≠冗余，RiskLevel 反例实锤）**；
> 缺陷 1 大修（dead-flag 双因：静默失能＋超时），2 中上报，余为已知债。
> 本轮只动 1 个 .py 文件，其余全部只报不动。

## §0 结构冗余裁决（测量＋内容抽查）

| 候选 | 测量 | 裁决 |
|---|---|---|
| `types.rs`×31／`config.rs`×14／`registry.rs`×11 | 按模块共置类型（source/sense/spider…各表其义） | 不并：Rust 模块惯用法（l6-mind-dup 审计同方法复核） |
| `pub enum RiskLevel`×12 | 同名 4 副面孔：cleanup{Safe/Moderate/Risky/Protected}／trade{Low/Med/High/Critical}／trade_core{repr 1-4＋f64}／full_cycle{Info/Warning/Critical/Blocker} | **不并实锤**：轴不同（删除安全 vs 交易风险 vs 告警级别），合谁都错；名频是反指标 |
| `pub enum Severity`×13／其余高频小枚举 | 同上族 | 不并（同理；逐个内容核对成本>收益，记规则） |
| intake（精准 scope，非全并）：risk_assessor::RiskLevel vs trade_core::RiskLevel（同 Low→Critical 轴，差 repr/score） | 需消费者审计＋序列化兼容＋owner 拍板 | 他窗/owner 立项，不擅动 |

## §1 缺陷（实跑取证）

| # | 门 | 现象 | 根因 | 处置 |
|---|---|---|---|---|
| **D1** | check-dead-config-flag | 超时 RC=124（>240s）＋账本静默失能 | 双因：①基线路径 `scripts/` 搬迁后不存在→load 空集→677 条裁决永不生效（空转报新增）；②逐字段全仓重扫（macro 复查 ~0.9s/字段×百级） | **已修**：路径改 `plugins/scripts/`＋语料一次＋宏倒排；240s→4.2s；自证 L1-L4；双变异（基线0/新增533 vs 677/14） |
| D2 | drift-count | FAIL（死链新增 10>0） | 他窗今日 absorption 文档 9 条＋AGENTS 近 miss 1 条（上轮已定责，我 2 已清） | 上报（§2），红是正确的 |
| D3 | dead-flag 新增 14 | 5 待人工判定（archived/pinned/is_apple_silicon/resumed/shadow）＋9 外部消费者 | 门修好后首次显形的新增（此前门根本跑不完） | 上报 owner 窗逐字段认领 |
| — | layer-deps／orphan／skill-gate／shfmt／doc-drift／disk／unwrap(抽样) | PASS 或已知 advisory | — | 零动作 |

## §2 上报清单（主人＋位置，不代劳）

- D2 死链 10：归属见 REDUNDANCY-AUDIT §1-D3。
- D3 待判定 5：`nt_store/mod.rs:46 archived`／`:44 pinned`（neobot 窗）、
  `nt_llama.rs:136 is_apple_silicon`（neobot 窗）、`nt_http.rs:336 resumed`、
  `components.rs:743 shadow`——各窗认领进 `dead-flag-baseline.txt` 或补读点。
- intake：RiskLevel trade 双生合并（§0）。

## §3 方法论（本轮新增）

1. **超时门先分段计时再修**：本轮连抓三错（strip→difflib→sum 皆无辜），
   真凶是第四 suspect（逐字段正则）。`手推≠实证` 的又一例。
2. **"已修 O(n)" 的声明要复测**：scan_once 的 O(n) 修是真的，但主循环的
   O(候选×全仓）原样保留——修了一半的复杂度等于没修（门仍超时）。
3. **静默失能比超时更坏**：超时至少人人可见；基线路径错是"门在跑、判据
   永不生效"，与"报 PASS 却不可能失败"同族。路径类 Moves 必须 grep 全仓
   同步（`scripts/` 硬编码是搬迁事故标准形状）。
