#!/usr/bin/env python3
"""nt_lesson_distill — 会话 handoff → LESSONS 候选蒸馏器.

解决的缺口：经验进化今晚全靠人手写 LESSONS（本窗写了 14 档，但"想起来才写"
等于没制度）。本工具把"交互即进化"落成机械步骤：每轮收工 handoff 必经
蒸馏 → 候选清单 → 人 adjudicate → LESSONS 落盘。

边界（刻意）：只**提取候选**，不自动写 LESSONS —— 自动落盘等于用机器
代替人的裁决（为过门而造证据同族），且 LESSONS 系共享文件，并发自写必冲突。
调用：python3 plugins/scripts/ops/nt_lesson_distill.py [--json] <handoff.md...>
     python3 plugins/scripts/ops/nt_lesson_distill.py --selftest
     python3 plugins/scripts/ops/nt_lesson_distill.py --against <lessons.md> <handoff...>
         （--against：跳过 lessons 已有（前 40 字子串命中）的候选，防重复落盘）

抽取规则（确定性，无 LLM）：
  rule     行含 实锤|根因|判据|教训|血泪|纪律|必须|禁止 |⛔|⭐（经验断言）
  evidence 行含 commit 哈希/文件:行/门结果数（可验证载荷）
  verdict  行含 自证|变异|绿|红|PASS|FAIL＋计数（门结论）
零依赖（ADR 接缝：Python stdlib）。
"""
import json
import re
import sys

RULE_RE = re.compile(r"实锤|根因|判据|教训|血泪|纪律|必须|禁止|⛔|⭐|绝不|一律")
COMMIT_RE = re.compile(r"\b[0-9a-f]{7,40}\b")
FILELINE_RE = re.compile(r"[A-Za-z0-9_./-]+\.(rs|sh|py|md|toml|json):\d+")
COUNT_RE = re.compile(r"\d+\s*(绿|红|通过|失败|PASS|FAIL)|PASS|FAIL|RC=[01]|rc=[01]")
VERDICT_RE = re.compile(r"自证|变异|通过|失败|绿|红")


def distill(path):
    """Return list of {kind, text, line} candidates from one handoff file."""
    try:
        with open(path, encoding="utf-8", errors="replace") as fh:
            lines = fh.read().splitlines()
    except OSError:
        return []
    out = []
    for i, raw in enumerate(lines, start=1):
        line = raw.strip()
        if len(line) < 12:
            continue
        if line.startswith("#"):
            continue
        kinds = set()
        if RULE_RE.search(line):
            kinds.add("rule")
        if COMMIT_RE.search(line) or FILELINE_RE.search(line):
            kinds.add("evidence")
        if VERDICT_RE.search(line) and COUNT_RE.search(line):
            kinds.add("verdict")
        for k in sorted(kinds):
            out.append({"kind": k, "text": line[:300], "line": i, "file": path})
    return out


def filter_known(cands, lessons_path):
    """Drop candidates whose first 40 chars already appear in lessons file."""
    try:
        with open(lessons_path, encoding="utf-8", errors="replace") as fh:
            known = fh.read()
    except OSError:
        return cands
    return [c for c in cands if c["text"][:40] not in known]


def selftest():
    import tempfile
    import os
    # 活：三类标记各一条 ⇒ 各被抽出；死：短行/标题行不抽；去重：已知过滤。
    with tempfile.TemporaryDirectory() as td:
        h = os.path.join(td, "h.md")
        with open(h, "w", encoding="utf-8") as fh:
            fh.write("# 交接\n\n"
                     "变异探针实锤：去守卫必红，复原绿 exit 0。\n"
                     "根因在 `foo/bar.rs:42`，提交 `abc1234` 已修。\n"
                     "自证 12/12 绿，RC=0。\n"
                     "短\n"
                     "今天天气不错适合散步。\n")
        cands = distill(h)
        kinds = {c["kind"] for c in cands}
        assert "rule" in kinds, f"rule 缺席: {cands}"
        assert "evidence" in kinds, f"evidence 缺席: {cands}"
        assert "verdict" in kinds, f"verdict 缺席: {cands}"
        assert all(len(c["text"]) >= 12 for c in cands), "短行泄漏"
        assert not any(c["text"].startswith("#") for c in cands), "标题泄漏"
        print("selftest ok: L1 抽取（rule/evidence/verdict 三类命中＋噪音过滤）")
        les = os.path.join(td, "lessons.md")
        with open(les, "w", encoding="utf-8") as fh:
            fh.write("变异探针实锤：去守卫必红，复原绿 exit 0。\n")
        rest = filter_known(cands, les)
        assert all("变异探针实锤" not in c["text"] for c in rest), "去重失效"
        assert len(rest) < len(cands), "去重无效果"
        print("selftest ok: L2 去重（已知 40 字命中即滤）")
    print("selftest ok: ALL")


def main(argv):
    if "--selftest" in argv:
        selftest()
        return 0
    args = [a for a in argv if not a.startswith("--")]
    against = None
    if "--against" in argv:
        i = argv.index("--against")
        against = argv[i + 1] if i + 1 < len(argv) else None
    as_json = "--json" in argv
    all_cands = []
    for p in args:
        all_cands.extend(distill(p))
    if against:
        before = len(all_cands)
        all_cands = filter_known(all_cands, against)
        dropped = before - len(all_cands)
    else:
        dropped = 0
    if as_json:
        print(json.dumps(all_cands, ensure_ascii=False, indent=1))
    else:
        cur = None
        for c in all_cands:
            if c["file"] != cur:
                cur = c["file"]
                print(f"== {cur}")
            print(f"  [{c['kind']}] L{c['line']}: {c['text'][:160]}")
        print(f"-- {len(all_cands)} candidates ({dropped} known-filtered)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
