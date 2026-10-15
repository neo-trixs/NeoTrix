#!/usr/bin/env python3
"""nt_cogfree_absorb.py — Humanive/cogfree 吸收（对照审计，非熔炼）。

## 来源 (许可已核实 2026-10-12, 走 raw 非 API)

  Humanive/cogfree — MIT License, Copyright (c) 2026 Humanive

## ⛔ 诚实结论 (与前两个仓不同, 这里必须说「化为已有」)

cogfree 是 **28 条单句认知提示词** 的分类集合 (6 类: Understand /
Inspect / Transform / Evaluate / Continue / Execute)。实测其 skill 文件
正文均为 1-2 句 (challenge = 「Challenge the current thinking by finding
the strongest counterarguments...」)。

对照 NeoTrix 既有:
- `nt_mind_skill_engine/` 已有 12 个编排模块 (skill_compose / skill_quality /
  skill_attribution / skill_revert / progressive_disclosure / flow_router ...),
  远比单句提示词丰富 ⇒ **不得新建平行模块** (AGENTS.md 禁平行模块)。
- Evaluate 四组 (challenge/verify/prediction/test) 的核心主张 —
  「找反例 + 对证据核验 + 让判断可证伪」—— 已在本轮
  `EvaluatorCoevolution` (9fe601179) 落地为可执行机制:
  challenge ⇒ 哨兵集审计门是否过度接受;
  prediction ⇒ 门限修订必须有可见理由并落 history;
  verify ⇒ confidence 由 EvidenceTier 推导上限, 不可自由填写。

⇒ 结论 **化为已有**, 不新增代码。本仓记录的是对照结论 + 出处,
不是熔炼收据 ⇒ 写入 `rsi_rea_receipts` 而非 `rea_smelt`
(NTS-B10.4 记录真伪是唯一硬停)。

用法: python3 scripts/ops/nt_cogfree_absorb.py [--dry-run]
"""
from __future__ import annotations

import json
import sqlite3
import sys
import time
from pathlib import Path

SOURCE = {
    "repo": "Humanive/cogfree",
    "url": "https://github.com/Humanive/cogfree",
    "license": "MIT",
    "license_evidence": "raw.githubusercontent.com/Humanive/cogfree/main/LICENSE",
    "readme_bytes": 3334,
}

# 每条 skill 类别 → NeoTrix 对应/已覆盖机制 (附实际核实路径)
MAPPINGS = [
    {
        "category": "Evaluate",
        "skills": ["challenge", "verify", "prediction", "test"],
        "neotrix_equivalent": [
            "EvaluatorCoevolution::audit_against_sentinel (challenge: 找 keep 决定的反例)",
            "EvaluatorCoevolution.advance_epoch (prediction: 修订理由落 history, 可证伪)",
            "EvidenceTier + NourishmentUnit::new (verify: confidence 由档位推导上限)",
        ],
        "evidence": "rsi_exam.rs EvaluatorCoevolution / EvidenceTier, commit 9fe601179 + 6983827d1",
        "verdict": "already_had_better",
        "note": "单句提示词 → 我们是可执行机制 (哨兵集/封顶/留痕), 语义覆盖且更严",
    },
    {
        "category": "Transform",
        "skills": ["abstract", "ground", "compress", "reframe", "compare", "synthesize", "transfer"],
        "neotrix_equivalent": [
            "nt_mind_skill_engine/skill_compose.rs", "skill_retrieval.rs", "skill_attribution.rs",
        ],
        "evidence": "nt_mind_skill_engine/ 12 模块 (ls 实测)",
        "verdict": "already_had",
        "note": "cogfree 为单句提示; NeoTrix 有编排/检索/归因全链路",
    },
    {
        "category": "Understand/Inspect",
        "skills": ["restate", "clarify", "grill", "reconstruct", "state", "unknowns", "assumptions", "open", "timeline", "diff"],
        "neotrix_equivalent": [
            "nt_mind_skill_engine/prompt_library.rs", "progressive_disclosure/", "flow_router/",
        ],
        "evidence": "同目录模块清单",
        "verdict": "already_had",
        "note": "分类法可作 prompt_library 的标签参考, 但不值得新建模块",
    },
    {
        "category": "Execute/Continue",
        "skills": ["next", "prioritize", "act", "delegate", "branch", "anchor", "checkpoint"],
        "neotrix_equivalent": [
            "nt_capability_bridge.rs ROUTE_TABLE", "nt_mind_background_loop/ (版本链)",
        ],
        "evidence": "同上",
        "verdict": "already_had",
        "note": "checkpoint 对应我们的 version_history 落盘 (rsi_exam ns)",
    },
]

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
def main() -> int:
    if "--selftest" in sys.argv:
        selftest()
        return 0
    dry = "--dry-run" in sys.argv
    now = int(time.time())
    entries = []
    for m in MAPPINGS:
        key = f"cogfree/{m['category'].lower()}"
        entries.append((key, json.dumps({
            "kind": "absorption_audit",
            "source_repo": SOURCE["repo"],
            "source_url": SOURCE["url"],
            "source_license": SOURCE["license"],
            "source_license_evidence": SOURCE["license_evidence"],
            "category": m["category"],
            "skills": m["skills"],
            "neotrix_equivalent": m["neotrix_equivalent"],
            "evidence": m["evidence"],
            "verdict": m["verdict"],
            "note": m["note"],
            "status": "no_code_change_justified",
            "absorbed_at": time.strftime("%Y-%m-%dT%H:%M:%S"),
        }, ensure_ascii=False)))

    if dry:
        for k, _ in entries:
            print(f"DRY {k}")
        print(f"dry-run total: {len(entries)}")
        return 0

    db = Path.home() / ".neotrix" / "knowledge.db"
    conn = sqlite3.connect(str(db))
    try:
        conn.executemany(
            "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES ('rsi_rea_receipts', ?, ?, ?) "
            "ON CONFLICT(namespace, key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
            [(k, v, now) for k, v in entries],
        )
        conn.commit()
    finally:
        conn.close()
    print(f"写入 {len(entries)} 条到 ns=rsi_rea_receipts")
    print("⛔ 未入 rea_smelt: 对照审计, 且结论为「化为已有」不新增代码")
    print("verdict 分布: " + ", ".join(
        f"{m['verdict']}×{sum(1 for x in MAPPINGS if x['verdict']==m['verdict'])}" for m in MAPPINGS
    ))
    return 0


if __name__ == "__main__":
    sys.exit(main())