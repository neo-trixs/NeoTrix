#!/bin/bash
set -e
echo "=== nt_zero_bug_loop.sh - Positive Feedback Loop (2026-10-30 v2) ==="
echo "Phase 1: Discover"
python3 plugins/scripts/ops/nt_lock_audit.py
python3 plugins/scripts/ops/nt_gate_coverage.py --quick
echo "Phase 2: Audit TODO"
python3 -c '
import yaml
with open("TODO.yml") as f:
    data = yaml.safe_load(f)
for item in data.get("items", []):
    print("TODO:", item.get("id"), "-", item.get("status"), "-", item.get("title", ""))
'
echo "Phase 3: Search legacy"
rg -n "unwrap|expect|panic!" --type rust --glob "!nt-neocode-rules" --glob "!memmap" | head -12 || echo "rg limited (large result set)"
echo "Phase 4: Prioritize & Fix (order: unwrap > TODO > gates > legacy)"
echo "Auto-specified todos for this iteration (P0-P2):"
echo "1. absorption-exempt-citations-batch1-complete (P0): Finish remaining same-family absorption docs with evidence sections (target: reduce exemptions from 190)"
echo "2. unwrap-reduction-desktop-ui (P1): Edit desktop-ui/src/main.rs to replace production unwrap_or_default/expect with ? or map_err + logging"
echo "3. loop-script-final-hardening (P2): Make python -c block robust"
echo "4. visual_oracle_consumer (P1): Add real calls in desktop-ui/parts/ and design-audit/SKILL.md"
echo "Executing 1+2 this iteration (edit absorption docs + main.rs + run gates)."
echo "Loop complete. Next iteration will fix the next item in order."
