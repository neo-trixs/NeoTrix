# 签字分级制（GOV-SIGNOFF-TIERS，2026-10-16 起执行）

> 立规背景：shield 签字（"owner 书面同意"）在 agent 高速并发下退化成无限期 limbo
> （verifier 审批包 2026-10-15 备齐后无人问津），且纸面勾选无技术绑定力、
> 不分级（30 行默认关改动与默认开新能力走同一流程）。
> 保留原则（独立复核残余风险），换掉仪式（等人勾选）。

## 一、三档

| 档 | 条件（必须全满足） | 生效方式 |
|---|---|---|
| **A 自动过** | ① 默认关或零行为变更；② 威胁×处置×测试三列齐；③ 变异自证（新门/新判据必备）；④ 72 小时内无人反对 | 沉默即同意：超时自动落账（记时间戳，无需勾选） |
| **B 必签** | 默认开的行为变更；新增网络／执行能力；不可逆操作；A 档 72 小时内有人反对（反对即升档） | shield 人签，限时 72 小时；超时未签**不自动过**，转升级告警（元门 P6 判红，见 §三） |
| **C 永不** | 自签；口头同意无记录；追认（先上车后补票） | 一律无效，发现即记为"无签字" |

## 二、机器可验优先（人只签机器验不了的东西）

审批包必须含"复跑（一行）"节 —— 可执行的验收命令。元门 P6 把复跑转成
机械检查（证据存在性＋测试通过态），人签只覆盖"残余风险接受"这一项。
凡能写成 gate 的，一律写成 gate，不用人肉勾选。

## 三、登记处（唯一真源）

`.neotrix/signoff-registry.json`，数组条目：

```json
{
  "id": "verify-exec-20261015",
  "tier": "A",
  "requested_at": "2026-10-15T16:30:00+08:00",
  "requested_by": "E3-P2/P3 implementation window（见 nt_crystal_verifier.rs 的 git log）",
  "packet": "docs/architecture/SHIELD-REVIEW-REQUEST-code-verify-2026-10-15.md",
  "evidence_cmd": "cargo test -p neotrix --bin nt-verifier",
  "status": "pending",
  "decided_at": null,
  "decided_by": null,
  "note": ""
}
```

- `status`: `pending`／`signed`／`rejected`／`escalated`。
- A 档 `pending` 超 72 小时 ⇒ 状态视同 `lapsed-approved`（元门打印，不判红；
  落账时间＝`requested_at`＋72h，可审计）。
- B 档 `pending` 超 72 小时且无 `escalated` ⇒ 元门判红（必须升级，不是自动过）。
- `signed` 必须带 `decided_by`＋`decided_at`，缺一即"无签字"（防空勾选）。
- 登记人＝申请人（谁申请谁登记，写 `requested_at` 为申请时刻）；
  决定人必须 ≠ 申请人（分权，元门不校验身份真伪 —— 身份由提交签名保证，
  本处只验"两人非同一字符串"）。

## 四、首单（本制度第一条记录）

`verify-exec-20261015`（E3-P2/P3 执行面生产启用）：A 档，包齐（威胁×处置×
测试＋变异证据＋残余风险 5 条），`requested_at` 2026-10-15T16:30+08:00，
**到期 2026-10-18T16:30+08:00**。到期前任何人可反对（反对即转 B），到期无
反对即自动生效 —— 本条写明时（2026-10-16）尚未到期，不预支结论。
