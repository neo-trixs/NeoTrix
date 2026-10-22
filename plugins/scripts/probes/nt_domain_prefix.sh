#!/usr/bin/env bash
# 探针：向注册表注入一个「id 前缀与 domain 指向不同域」的新节点，
# 门必须从 PASS 变 FAIL 并指名该节点；移除注入后必须回到 PASS。
# 全程只在临时目录里动，不碰仓库内任何文件。
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
GATE="plugins/scripts/ops/nt_domain_prefix.py"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/nt_domain_prefix_probe.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

cd "$ROOT" || exit 1

# 对照：不注入时必须 PASS
python3 "$GATE" --root . >/dev/null 2>&1
if [ $? -ne 0 ]; then
  echo "probe FAIL: 对照运行已红（门本身有问题，不是注入生效）"
  exit 1
fi

python3 - "$TMP/inj.json" <<'PY'
import io, json, sys
d = json.load(io.open(".neotrix/capability_registry.json", encoding="utf-8"))
d["nodes"].append({"id": "nt_probe_bogus::x::y", "domain": "core"})
io.open(sys.argv[1], "w", encoding="utf-8").write(json.dumps(d, ensure_ascii=False))
PY

OUT="$(python3 "$GATE" --root . --registry "$TMP/inj.json" 2>&1)"
RC=$?
if [ "$RC" -ne 1 ]; then
  echo "probe FAIL: 注入后门 rc=${RC}（期望 1）"
  echo "$OUT" | tail -3
  exit 1
fi
case "$OUT" in
  *nt_probe_bogus*) ;;
  *)
    echo "probe FAIL: 注入后门变红了，但没指名注入的节点"
    exit 1
    ;;
esac
echo "probe ok: 注入新漂移 ⇒ FAIL 且指名；对照 ⇒ PASS"
exit 0
