# NT-STD-1.1 — OSINT Domain Annex（领域附录）

> **Status**: Domain Annex（informative，非 core edition 强制条款）
> **Date**: 2026-10-13 | **Promoted from**: `NEOTRIX-STD-1.0.md` Annex B「PARKED to NT-STD-1.1」行
> **正文来源**: `archive/dev-rules-legacy-R-P161-257.md` §OSINT Best Practices（R-P171–R-P178）
> **落地 patch**: `NEOTRIX-STD-1.0.md` v1.0.12

## §0 本附录的效力边界

- R-P171–R-P178 **不在 core edition 强制范围内**：NeoTrix core crate 仅承载零 I/O
  纯规则与治理机制，OSINT 属领域能力（外部数据获取 + 网络行为）。
- 本附录是**park 状态的落地**：编号从「future annex」变为「有正文、有 grounding 台账」。
  ⛔ 不是「已实现」的宣告——grounding 状态见 §2 逐条表。
- 任何规则要升级为强制条款，必须先满足 §3 的激活条件。

## §1 规则正文（照录，source attribution 保留）

### R-P171: Social Username Enumeration Protocol（Source: sherlock, 92.1K★）
- **Rule**: 枚举社交账号时遵守 per-platform 限速。用 HTTP 状态码判定
  （200/302 = 存在，404 = 不存在，429 = 限流）。永不尝试 credential stuffing。
  发现记入 `nt_world::osint_social` 并带来源归属。
- **Rationale**: sherlock 覆盖 400+ 平台但各平台反滥用策略不同；无控枚举触发封禁与法律风险。

### R-P172: OSINT Data Provenance Tracking（Source: SpiderFoot, 22.4K★）
- **Rule**: 每条 OSINT 发现必须记录：source URL、retrieval timestamp、data hash、
  confidence score、correlation ID。原始数据与派生情报分开存储。
- **Rationale**: 无 provenance 的发现无法验证/审计。

### R-P173: Email Harvesting Ethical Boundary（Source: theHarvester, 17.5K★）
- **Rule**: 邮箱/子域枚举只能使用公开来源（搜索引擎、CT 日志、DNS 记录）。
  永不抓取联系表单、永不发送未经请求的邮件。尊重 robots.txt。
- **Rationale**: 抓取私有数据库或主动探测会产生法律责任。

### R-P174: OSINT Correlation Engine Rules（Source: SpiderFoot + BloodHound.py）
- **Rule**: 跨模块关联时应用置信度加权：first-party 观察 1.0、second-party 报告 0.8、
  third-party 推断 0.5。关联 ≠ 确认。高置信结论需 ≥2 独立来源。
- **Rationale**: 单源数据不可靠（SpiderFoot/BloodHound 的共同结论）。

### R-P175: AD Security Graph Audit Trail（Source: BloodHound.py, 2.4K★）
- **Rule**: 查询 Active Directory 时记录所有 LDAP 查询、枚举所用权限、记录数据访问范围。
  侦查期间永不修改 AD 状态；只用 read-only LDAP bind。
- **Rationale**: AD 图数据高度敏感；未授权访问/修改违反安全策略。

### R-P176: OSINT Rate Limiting Per-Target（Source: sherlock + SpiderFoot）
- **Rule**: per-target 限速：每域每分钟最多 10 请求。429 时指数退避。
  轮换 user agent 与代理。
- **Rationale**: 激进爬取触发 IP 封禁与法律行动。

### R-P177: OSINT Report Sanitization（Source: SpiderFoot + theHarvester）
- **Rule**: OSINT 报告必须剥离：凭据、token、个人标识（目标本人除外）、内部设施细节。
  报告按敏感度分级（Public/Confidential/Secret）。
- **Rationale**: 原始 OSINT 输出常含偶然敏感数据；未消毒报告制造暴露风险。

### R-P178: Multi-Source Intelligence Fusion（Source: SpiderFoot + sherlock）
- **Rule**: 行动前融合 ≥3 个独立来源。每个来源贡献证据权重。矛盾必须先标记并解决，
  然后才能给建议。
- **Rationale**: 单源情报不可靠；NeoTrix 必须匹配 SpiderFoot 200+ 模块融合的严谨度。

## §2 Grounding 台账（2026-10-13 实测）

> 取证命令（可复跑，无截断枚举）：
> ```sh
> grep -rn "pub fn\|pub struct\|pub mod" --include=*.rs \
>   neotrix-core/src/l2_perception/nt_world/osint/ | head -40
> ```

| 规则 | Grounding | 代码证据（file:line 可复核） | 备注 |
|---|---|---|---|
| R-P171 | GROUNDED | `nt_world/osint/social.rs` · `username_checker.rs` · `social_search.rs` | annex 原文路径 `nt_world::osint_social` 差一层，实为 `nt_world::osint::social` |
| R-P172 | PARTIAL | `nt_evidence_store`（存在，但不在 `nt_memory` 下）；`DataSovereigntyProof` @ `l4_emotion/nt_memory/nt_memory_kb/privacy.rs:48` | `osint_raw` / `osint_derived` 两个存储分区 **不存在** |
| R-P173 | GROUNDED | `nt_world/osint/harvest/{email_harvester,cert_transparency,subdomain_harvester,harvest_engine}.rs` | robots.txt 遵守未逐行验证（harvest_engine 内有命中，未确认执行语义） |
| R-P174 | NOT-GROUNDED | `confidence_score` 5 hits 全为调用点（`nt_scoring`/`nt_memory_search`）；`correlation` 无 pub 定义 | 一次性写死的置信度加权**未实现**；R-P174 是三条元规则，无单一落点 |
| R-P175 | GROUNDED | `nt_world/osint/ad_graph/{graph,analysis,attack_path,ad_node}.rs` + `find_paths` | annex 原文 `nt_world::ad_graph` 差一层；read-only bind 语义未验 |
| R-P176 | GROUNDED | `l3_embodiment::nt_shield::nt_shield_stealth_net::proxy_pool::global_pool`（实证：`bin/proxy_daemon.rs:7` 编译期使用） | 指数退避/UA 轮换未逐条验 |
| R-P177 | GROUNDED | `DataSovereigntyProof` @ privacy.rs:48；`nt_world/osint/report.rs:93 risk_level()` | 报告分级**已有**；凭据/token 剥离规则待验 |
| R-P178 | NOT-GROUNDED | `multi_source_evidence` 0 hits；`fusion` 无 pub 定义（`community_fusion` 是另一模块） | ≥3 源融合 + 矛盾标记**未实现** |

**统计：5 GROUNDED / 1 PARTIAL / 2 NOT-GROUNDED（共 8 条）。**
⛔ 本表是「能力在仓内的位置」，不是「规则被执行」的证明（R-GRAN-1：读签名 ≠ 读调用点）。

## §3 激活条件（PARKED → 强制条款的路径）

1. R-P172 补齐 `osint_raw`/`osint_derived` 分区，或显式记录"并入 evidence_store 单区"的决策。
2. R-P174/R-P178 实现 `correlation::confidence_score()` 与 `fusion::multi_source_evidence()`
   （或显式废弃并修订正文——⛔ 不得静默保留未实现引用）。
3. 每条规则的实施须带回调证据（爬取日志含 provenance 字段、限速计数器命中 429 退避路径）。
4. 激活时同步更新 `NEOTRIX-STD-1.0.md` Annex B 状态行与本文 §2 台账。

## §4 修订记录

| 版本 | 日期 | 变更 |
|---|---|---|
| 1.0 | 2026-10-13 | 初版：park 落地 + 8 条 grounding 取证（5/1/2） |

[Verify: `grep -c "^### R-P1" docs/standards/NT-STD-1.1-OSINT.md` = 8]
[Verify: `grep -c "GROUNDED" docs/standards/NT-STD-1.1-OSINT.md` ≥ 5（grounding 台账非空）]
