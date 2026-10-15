#!/usr/bin/env python3
"""nt_awesome_rsi_rea_absorb.py — awesome-rsi / awesome-reverse-engineering 吸收。

## 吸收来源 (许可已核实, 2026-10-12)

  lobehub/awesome-rsi                 LICENSE: CC0 1.0 Universal (公共领域)
  morluto/awesome-reverse-engineering LICENSE: CC0 1.0 Universal (公共领域)

CC0: 无署名义务 / 无限制 / 可自由熔炼。⛔ 但「自由许可」≠「已完成熔炼」——
本脚本只记录**已核实的对照结论**, 能力落地仍需逐条做 (见输出建议)。

## ⛔ 命名空间语义纪律 (NTS-B10.4 记录真伪是唯一硬停)

写入 `rsi_rea_receipts` namespace, **不是** `rea_smelt`:
- `rea_smelt` 语义 = 「REA 已成功熔炼某仓并留下收据」(我们真做过的事)
- 本脚本写的是「对照审计结论」—— 我们读了 awesome list,
  并**核实了 NeoTrix 的能力边界**。这是审计, 不是熔炼。

若混入 rea_smelt, 等于宣称「我们熔炼了 lobehub/awesome-rsi」,
而实际只是读了它的 README。语义不同, 强度不同, 必须分开。

## 对照审计方法 (非凭印象, 逐条 grep 证伪)

每条 gap 结论都附「证伪命令」。本轮实际执行并记录的证伪结果:
- `edit_budget|anneal` 在 nt_mind + capability-tree 全树 → 唯一命中是
  `seal_enhanced.rs:366` 注释里的 `cosine annealing`, **与 edit budget 无关**
  ⇒ 断言「无 annealed edit budget」成立 (假阳性已排除)
- `radare2|ghidra|binary_ninja|ida_pro` 全树 → 唯一命中是
  `nt_resource_ingester.rs:857` 一条**关于 rizin/cutter 这个外部仓的
  描述元数据**, 非我方能力 ⇒ 断言「REA 未接任何逆向引擎」成立

用法: python3 scripts/ops/nt_awesome_rsi_rea_absorb.py [--dry-run]
"""
from __future__ import annotations

import json
import sqlite3
import sys
import time
from pathlib import Path

SOURCES = {
    "awesome_rsi": {
        "repo": "lobehub/awesome-rsi",
        "url": "https://github.com/lobehub/awesome-rsi",
        "license": "CC0-1.0",
        "license_evidence": "raw.githubusercontent.com/lobehub/awesome-rsi/main/LICENSE",
    },
    "awesome_re": {
        "repo": "morluto/awesome-reverse-engineering",
        "url": "https://github.com/morluto/awesome-reverse-engineering",
        "license": "CC0-1.0",
        "license_evidence": "raw.githubusercontent.com/morluto/awesome-reverse-engineering/main/LICENSE",
    },
}

# 每条 gap = 已核实的对照结论。evidence 必须是**实际执行过的证伪命令**及其结果。
GAPS = [
    {
        "id": "rsi-edit-budget-annealed",
        "side": "RSI",
        "title": "RRSI 的 temporally annealed edit budget 我们只学了 pruner 一半",
        "source_ref": "awesome-rsi §Harness & Scaffold Evolution (arXiv 2609.24972)",
        "neotrix_now": "RsiCycle 仅有静态 min_transfer_ratio=0.8; 无 per-cycle 编辑预算",
        "gap": "无时间退火的编辑预算 ⇒ proposer 可在同一 cycle 反复改 harness, 靠 pruner 事后筛而非事前限",
        "severity": "high",
        "evidence": "rg -n 'edit_budget|anneal' nt_mind+capability-tree 全树 ⇒ 唯一命中 seal_enhanced.rs:366 注释 'cosine annealing', 与 edit budget 无关 (假阳性已排除)",
        "proposal": "RsiCycle 增 max_edits_per_cycle, 按 cycle 序号退火 (如 budget = base / (1 + k*cycle_idx)); 超额提案直接不进入 kept 评估",
        "status": "superseded_implemented",
        "superseded_by": "rsi_exam.rs EditBudget (struct+budget_for_epoch+explored_penalty+seen_sources; run_cycle 内预算裁剪 kept, 超额标 budget-trimmed 非丢弃); 单测 test_edit_budget_anneals_monotonically / test_run_cycle_trims_to_budget_not_discards / test_budget_trim_does_not_leak_into_experience_payloads 钉住 (2026-10-14 复核)",
    },
    {
        "id": "rsi-evaluator-coevolution",
        "side": "RSI",
        "title": "评估准则本身没有进入搜索循环 (Red Queen)",
        "source_ref": "awesome-rsi §Evolutionary (Red Queen Gödel Machine, arXiv 2606.26294)",
        "neotrix_now": "min_transfer_ratio 是常量, 由代码写死",
        "gap": "门是常量 ⇒ 若 harness 演化朝『骗高 transfer_ratio』方向走, 我们无对手制衡 —— misevolution (2509.26354) 描述的正是这条漂移路径",
        "severity": "high",
        "evidence": "rg -n 'epoch|evaluator.*evolve|utility.*revise' nt_mind ⇒ 仅 guardian.rs / engine.rs / skillopt.rs 的无关用法; RsiCycle 无 epoch/utility 概念",
        "proposal": "引入 epoch: epoch 内 min_transfer_ratio 冻结; epoch 边界由 held-out 哨兵集重估 utility。并对 kept 改进做『同任务成败对照』(ModularRSI 2609.14857 的定位法), 而非只看 transfer_ratio",
        "status": "superseded_implemented",
        "superseded_by": "rsi_exam.rs EvaluatorCoevolution (epoch/threshold/threshold_bounds/max_step/history; frozen_threshold epoch 内冻结; audit_against_sentinel+advance_epoch 只在 epoch 边界修订); evaluator 状态经 KB rsi_exam/evaluator 跨 cycle 持久化 (handlers_maintenance.rs §3.6 + nt_rsi_cycle.rs 同语义恢复); 单测 test_evaluator_* 钉住冻结/收紧/边界 (2026-10-14 复核)",
    },
    {
        "id": "rsi-modular-localization",
        "side": "RSI",
        "title": "Strengthen 是全节点动作, 不定位故障模块",
        "source_ref": "awesome-rsi §Harness (ModularRSI, arXiv 2609.14857)",
        "neotrix_now": "kept ⇒ Strengthen(nt_mind::rsi_exam) 单一节点",
        "gap": "harness 分多模块演化时, 不知道是哪个模块坏了 ⇒ 无法做针对性修补, 也无法让无用模块停止消耗预算",
        "severity": "medium",
        "evidence": "rg -ln 'localize|blame|which module' nt_mind+capability-tree ⇒ 零命中",
        "proposal": "EvolutionRecord 加 fault_localization 字段: 同任务上对比 kept/discarded 的差异模块, 记录嫌疑模块而非全体",
        "status": "superseded_implemented",
        "superseded_by": "rsi_exam.rs FaultLocalization (suspect_module/confidence_drop/per_module; localize_fault 对比 visible/hidden 两侧模块置信度落差, 两侧 <2 样本不参与 fail-closed); RsiCycleReport.fault_localization 携带; 单测 test_fault_localization_* 钉住可判定/单样本拒判/无可比 None (2026-10-14 复核)",
    },
    {
        "id": "rea-no-real-engine",
        "side": "REA",
        "title": "REA 只做『读代码+写收据』, 未接任何真实逆向引擎",
        "source_ref": "awesome-re §AI-assisted analysis (全部经 MCP)",
        "neotrix_now": "exp_absorb 写 rea_smelt 收据; 熔炼对象是源码仓",
        "gap": "二进制/固件域完全未覆盖; 且我们『吸收过』 rizin/cutter 却未接引擎 —— 导出≠调用的又一实例",
        "severity": "high",
        "evidence": "rg -n 'radare2|ghidra|binary_ninja|ida_pro' neotrix-core/src ⇒ 唯一命中 nt_resource_ingester.rs:857, 是一条关于 rizin/cutter 外部仓的描述元数据, 非我方能力",
        "proposal": "REA 增设二进制通道: 经 MCP 接 rizin/radare2(Ghidra 反编译), 先补最成熟且许可宽松的 rizin; 二进制证据强度高于源码推断, 应进 ProofAuthority 高档",
    },
    {
        "id": "rea-evidence-strength-ladder",
        "side": "REA",
        "title": "收据缺少证据强度分级",
        "source_ref": "awesome-re §Start here / §Native analysis (证据逐级递进)",
        "neotrix_now": "nourishment confidence 是单一 f64, 由调用方自行填写",
        "gap": "『看了 README 就写 0.9』与『真跑了反编译得到地址』不可区分 ⇒ 高置信度可被轻易伪造, 门就形同虚设",
        "severity": "high",
        "evidence": "rsi_exam.rs NourishmentUnit.confidence 为裸 f64, 无来源类型约束; nourishment_from_*_kv 只做 clamp 不做分级校验",
        "proposal": "收据加 evidence_tier 枚举 (Observed/RanTool/Disassembled/Debugged), confidence 必须由 tier 推导上限, 而非自由填写 —— 让伪造高置信度在结构上不可能",
        "status": "superseded_implemented",
        "superseded_by": "rsi_exam.rs EvidenceTier (Observed 0.35/Analyzed 0.70/ToolExecuted 0.80/RuntimeVerified 0.92 单调; NourishmentUnit::new 唯一构造入口强制封顶); nourishment_from_*_kv 读取端按来源定档 (rea_smelt→Analyzed, trendshift→Observed, binary→RuntimeVerified); 单测 test_nourishment_confidence_always_capped_by_tier 钉住 (2026-10-14 复核)",
    },
]

# REA 侧可直接熔炼的工具清单 (CC0 list 推荐, 各自许可需单独核实后才算已熔炼)
TOOLING = [
    {"name": "rizin", "use": "反汇编/二进制分析 (MCF-2.0 方向)", "via": "MCP", "license": "LGPL-3.0(待核实)"},
    {"name": "radare2", "use": "CLI 二进制分析", "via": "MCP", "license": "LGPL-3.0(待核实)"},
    {"name": "Ghidra MCP Server", "use": "反编译 + 重命名", "via": "MCP", "license": "待核实"},
    {"name": "angr", "use": "符号执行 (防过拟合验证)", "via": "python", "license": "BSD-2(待核实)"},
    {"name": "Unicorn", "use": "CPU 仿真", "via": "lib", "license": "GPL-2.0(待核实)"},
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
    for g in GAPS:
        for src_name, src in SOURCES.items():
            if g["side"] == "RSI" and src_name != "awesome_rsi":
                continue
            if g["side"] == "REA" and src_name != "awesome_re":
                continue
            key = f"{g['side'].lower()}/{g['id']}"
            # R2 记录诚实: 状态来自每条 gap 自带 status (缺省 audited_not_implemented);
            # 已落地项带 superseded_by (符号级落地证据), 写库时一并透出, 不再
            # 把"已实现"写成"未实现" (NTS-B10.4)。
            rec = {
                "kind": "gap_audit",
                "side": g["side"],
                "title": g["title"],
                "source_repo": src["repo"],
                "source_url": src["url"],
                "source_license": src["license"],
                "source_license_evidence": src["license_evidence"],
                "source_ref": g["source_ref"],
                "neotrix_now": g["neotrix_now"],
                "gap": g["gap"],
                "severity": g["severity"],
                "evidence": g["evidence"],
                "proposal": g["proposal"],
                "status": g.get("status", "audited_not_implemented"),
                "absorbed_at": time.strftime("%Y-%m-%dT%H:%M:%S"),
            }
            if "superseded_by" in g:
                rec["superseded_by"] = g["superseded_by"]
            entries.append((key, json.dumps(rec, ensure_ascii=False)))
    for t in TOOLING:
        key = f"rea/tooling/{t['name'].lower().replace(' ', '-')}"
        entries.append((key, json.dumps({
            "kind": "tooling_candidate",
            "name": t["name"],
            "use": t["use"],
            "via": t["via"],
            "license": t["license"],
            "source_repo": "morluto/awesome-reverse-engineering",
            "source_license": "CC0-1.0",
            "status": "candidate_license_unverified",
            "absorbed_at": time.strftime("%Y-%m-%dT%H:%M:%S"),
        }, ensure_ascii=False)))

    if dry:
        for k, v in entries:
            print(f"DRY {k}")
        print(f"\ndry-run total: {len(entries)} entries")
        return 0

    db = Path.home() / ".neotrix" / "knowledge.db"
    if not db.exists():
        print(f"KB not found: {db}", file=sys.stderr)
        return 1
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
    print("\n核心建议 (按 severity; superseded 项已落地, 不再是缺口):")
    for g in sorted(GAPS, key=lambda x: {"high": 0, "medium": 1}[x["severity"]]):
        st = g.get("status", "audited_not_implemented")
        print(f"  [{g['severity']:6}] [{g['side']}] {g['id']} status={st}")
        print(f"           提案: {g['proposal'][:100]}...")
    print(f"\n⛔ 未入 rea_smelt: 本次是对照审计, 非熔炼收据")
    return 0


if __name__ == "__main__":
    sys.exit(main())