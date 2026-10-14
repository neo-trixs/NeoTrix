# 门读写分级（T16，defending-harness H5 熔炼，2026-10-13）

分级标准（仅一条）：**跑不跑目标代码 / 写不写工作树**。selftest 落在 `$TMP` / `tempfile` 内的写一律豁免（`trap` 回收）；`/tmp` 探针 worktree 与 `/tmp` 日志豁免。8 门皆不跑生产目标代码（bisect/mutate 跑的是门/探针脚本；mutate 的 python 改工作树 `.rs` 已计入 write）。

| 门 | 级别 | 写路径 | 证据（file:line grep 命中） |
|---|---|---|---|
| plugins/scripts/check-fanout.sh | read-only | 无（写仅 $TMP，豁免） | check-fanout.sh:121 `TMP="$(mktemp -d)"`；:122 `trap 'rm -rf "$TMP"'`；:131/:135/:139/:143 `> "$TMP/$PLUGIN_RS"`；:171–:191 同式第二套夹具 |
| plugins/scripts/check-state-hygiene.sh | read-only | 无（写仅 $TMP，豁免） | check-state-hygiene.sh:99 `mktemp -d`；:100 `trap 'rm -rf'`；:101 `mkdir -p "$TMP/…"`；:104/:109/:114/:120 `> "$TMP/$PLUGIN_RS"` |
| plugins/scripts/check-privilege.sh | read-only | 无（写仅 $TMP/world-*，豁免） | check-privilege.sh:131 `mktemp -d`；:137/:193/:250 `mkdir -p "$W/…"`；:138/:162/:194/:219/:251/:276 `cat > "$W/$GUARDRAILS"` / `cat > "$W/$PAYLOAD_GUARD"` |
| plugins/scripts/check-crystal-plugins.sh | read-only | 无（写仅 $TMP，豁免） | check-crystal-plugins.sh:103 `mktemp -d`；:107 `mkdir -p "$TMP/core/plugins"`；:108/:111/:112/:115 `> "$TMP/…"`；:117 `>"$TMP/out"`（自调输出重定向） |
| plugins/scripts/ops/check_plugin_manifest.py | read-only | 无（写仅 tempfile 夹具，豁免；主路径只读+打印） | check_plugin_manifest.py:351 `TemporaryDirectory()`；:356/:360/:363/:366/:368/:370/:373 `open(…,"w")` 全在 tmp root；主路径 `check()` 无写 |
| plugins/scripts/ops/nt_bisect_gate.sh | read-only | 无工作树写（探针 worktree + 日志全在 /tmp，豁免） | nt_bisect_gate.sh:90 `_wt="/tmp/nt-bisect-$$-…"`；:91 `worktree add --detach "$_wt"`；:98 `worktree remove --force "$_wt"`；:95–96/100/105/110/116 `/tmp…log` 写删成对；:213 `mktemp -d /tmp/ntbs-selftest-…`；:230/:232/:234/:254 `> marker.txt`（迷你仓内） |
| plugins/scripts/ops/nt_mutate_probe.sh | **write**（变异探针类，必须走 nt_mutate_probe 纪律） | 工作树目标文件 `$MFILE`（瞬时改写，`cp` 快照还原 + hash 验还原）＋ `/tmp` bak | nt_mutate_probe.sh:83 `mktemp /tmp/nt-mutate-….bak`；:84 `cp "$target_file" "$bak"`；:85 `python3 "$mutate_py"`（改工作树 `.rs`）；:92 `cp "$bak" "$target_file"`；:94–99 hash 失配 ⇒ FAIL 还原破坏 |
| plugins/scripts/ops/nt_worktree_gate.sh | **write**（仅 clean/prune；check 只读） | clean：各 worktree `target/`；prune：仓内 `$REPO/.neotrix/worktree-salvage/*.patch` ＋ `worktree remove` | nt_worktree_gate.sh:26 `SALVAGE_ROOT=…$REPO/.neotrix/worktree-salvage`；:137 `rm -rf "$d/target"`；:152 `mkdir -p "$SALVAGE_ROOT"`；:155 `diff > "$_pf"`；:204 `worktree remove --force`；:206 `worktree prune` |

结论行：write 档清单 = `nt_mutate_probe.sh`（变异探针类，必须走 nt_mutate_probe 纪律：快照→施变异→探针→`cp` 还原→hash 验还原，⛔ 禁 `git checkout --`）＋ `nt_worktree_gate.sh`（clean/prune 子命令；check 只读）。其余 6 门均为 read-only。

Verify 行（可复跑计数，模式 `mktemp|mkdir -p|printf .*>|cat *>|>>|cp "|mv |rm -rf|rm -f|worktree add|worktree remove|open\(.*"w"|TemporaryDirectory|diff >`）：

```sh
for f in plugins/scripts/check-fanout.sh plugins/scripts/check-state-hygiene.sh plugins/scripts/check-privilege.sh plugins/scripts/check-crystal-plugins.sh plugins/scripts/ops/check_plugin_manifest.py plugins/scripts/ops/nt_bisect_gate.sh plugins/scripts/ops/nt_mutate_probe.sh plugins/scripts/ops/nt_worktree_gate.sh; do echo "== $f"; rg -c 'mktemp|mkdir -p|printf .*>|cat *>|>>|cp "|mv |rm -rf|rm -f|worktree add|worktree remove|open\(.*"w"|TemporaryDirectory|diff >' "$f"; done
# 实测 2026-10-14：fanout 14 / hygiene 7 / privilege 11 / crystal 7 / manifest 8 / bisect 15 / mutate 14 / worktree 8
```
