#!/usr/bin/env python3
"""断言主体判定器：从一行文本里挑出「被断言的那个 token」。

为什么要有这个工具
------------------
`plugins/scripts/check-doc-claims.sh` 抓的是「文档声称 X 零消费者，但代码里其实有 X 的消费者」。
2026-10-21 实测该门**误报**：被反驳的行是一张能力表（M5 行），那一行里有 5 个反引号 token
（`background.js:…` / `nt_feel/salesperson_profiling.rs:283 …` / `nt_agent/presets.rs:171` /
`draft_reply` / `nt_agent` / `salesperson_profiling.rs` / `generate_profile`），
而门对**每个 token 独立判定** ⇒ 把行里顺带提到的模块名 `nt_agent` 当成了被断言对象
（它当然有 24 个消费者）⇒ 报「声称 nt_agent 零消费者」。

真正的断言是：「`salesperson_profiling.rs` 的 `generate_profile` 实测零生产消费者」
⇒ 被断言主体是**离断言短语最近的 token**（`generate_profile`，距离 5 字符），
且它是**符号**不是文件 ⇒ 本门（只查文件级消费者）不适用 ⇒ 该行不该判红。

判据（本工具的唯一口径，shell 侧也从此处取短语表）
--------------------------------------------------
1. 找出行内所有「断言短语」出现位置（短语表见 PHRASES）。
2. 找出所有**反引号 token** 及其位置，过滤规则与门一致：
   - 剥掉 `:NNN` / `:NN-NNN` 行号后缀；
   - 只保留「以 .rs 结尾」或「纯标识符」两类（其余不是仓内路径候选）。
3. 对每个断言短语，取**距离最近的** token（同距并列时全取）⇒ 它才是被断言主体。
   距离定义：token 区间与短语区间之间的字符间隔（相邻即 0）。
4. 输出被断言主体（每行一个）。**不做兜底回退** —— 若最近 token 不可判定，
   就不该退而求其次去判更远的 token（那正是本次误报的成因）。

用法
----
    printf '%s\n' "$line" | python3 plugins/scripts/ops/nt_claim_subject.py
    python3 plugins/scripts/ops/nt_claim_subject.py --phrases     # 打印短语表（shell 侧单一来源）
    python3 plugins/scripts/ops/nt_claim_subject.py --selftest    # 自证
"""

from __future__ import annotations

import argparse
import re
import sys

# 断言短语表（**唯一来源**：shell 门通过 `--phrases` 取这份表，避免两侧漂移）
PHRASES = [
    "零生产消费者",
    "零调用方",
    "无生产消费者",
    "无生产调用方",
    "未接生产",
    "未被生产",
    "没有任何生产",
    "零外部消费者",
]

TOKEN_RE = re.compile(r"`([^`\n]+)`")
LINE_SUFFIX_RE = re.compile(r":[0-9]+(-[0-9]+)?$")
BARE_IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")


def is_candidate(token: str) -> bool:
    """与门一致的候选过滤：剥行号后缀后，须是 .rs 路径或纯标识符。"""
    t = LINE_SUFFIX_RE.sub("", token.strip())
    return bool(t.endswith(".rs") or BARE_IDENT_RE.match(t))


def normalize(token: str) -> str:
    """剥掉行号后缀并去掉多余空白（保留路径本体）。"""
    t = LINE_SUFFIX_RE.sub("", token.strip())
    return re.sub(r"\s+", " ", t).strip()


def distance(a: tuple, b: tuple) -> int:
    """两个区间的字符间隔（相邻即 0；不重叠时取最近端点之差）。"""
    a0, a1 = a
    b0, b1 = b
    if a1 < b0:
        return b0 - a1
    if b1 < a0:
        return a0 - b1
    return 0


def subject_of_line(line: str) -> list:
    """返回该行的被断言主体 token 列表（可能为空：没有短语或没有候选）。"""
    phrases = []
    for ph in PHRASES:
        start = 0
        while True:
            i = line.find(ph, start)
            if i < 0:
                break
            phrases.append((i, i + len(ph)))
            start = i + len(ph)
    if not phrases:
        return []
    tokens = []
    for m in TOKEN_RE.finditer(line):
        raw = m.group(1)
        if not is_candidate(raw):
            continue
        tokens.append((m.start(1), m.end(1), normalize(raw)))
    if not tokens:
        return []
    picked = []
    for p in phrases:
        best = None
        best_d = None
        for t in tokens:
            d = distance((t[0], t[1]), p)
            if best_d is None or d < best_d:
                best, best_d = t, d
        if best is None:
            continue
        for t in tokens:  # 同距并列全取
            if distance((t[0], t[1]), p) == best_d and t[2] not in [x[2] for x in picked]:
                picked.append(t)
    return [t[2] for t in picked]


def selftest() -> int:
    """自证：最近 token 判定 / 同距并列 / 无短语 / 无候选 / 远端 token 不被误选。"""
    failures = []

    def check(name, cond, detail=""):
        if cond:
            print(f"  OK: {name}")
        else:
            failures.append(name)
            print(f"  FAIL: {name} {detail}")

    # ① 真实误报样本（2026-10-21 实测的 M5 行）：主体应是 generate_profile，而不是 nt_agent
    real = (
        "| M5 | **输出语言优先级**：用户设置 > 买家语言 > 短确认消息继承上一条有效语言；"
        "最终 lock 覆盖一切（`background.js:147-181`） | `nt_feel/salesperson_profiling.rs:283 "
        "detect_language_preference`；`nt_agent/presets.rs:171` 已有 `draft_reply` | "
        "`nt_agent` trade 能力卡（**注意**：`salesperson_profiling.rs` 的 `generate_profile` "
        "实测**零生产消费者**，不得以其为落点） |"
    )
    got = subject_of_line(real)
    check("误报样本：主体取最近的 generate_profile", got == ["generate_profile"], str(got))
    check("误报样本：远端 nt_agent 不被选中", "nt_agent" not in got, str(got))

    # ② 单 token 行：主体就是它
    one = "- `foo_bar.rs` 实测零生产消费者。"
    check("单 token 行取它", subject_of_line(one) == ["foo_bar.rs"], str(subject_of_line(one)))

    # ③ 断言在 token **之后**（反向距离）
    after = "- 该文件 `zzz_module.rs` 实测零生产消费者。"
    check("断言在 token 之后也能取到", subject_of_line(after) == ["zzz_module.rs"], str(subject_of_line(after)))

    # ④ 同距并列 ⇒ 全取（短语正好夹在两个 token 中间 ⇒ 两侧距离都是 0）
    tie = "- `aa_one.rs`零生产消费者`bb_two.rs`"
    tie_got = subject_of_line(tie)
    check("同距并列全取", set(tie_got) == {"aa_one.rs", "bb_two.rs"}, str(tie_got))
    # ④b 短语紧贴其一 ⇒ 只取那一个（不是同距）
    near = "- `aa_one.rs` 与 `bb_two.rs` 零生产消费者。"
    near_got = subject_of_line(near)
    check("非同距时只取最近者", near_got == ["bb_two.rs"], str(near_got))

    # ⑤ 没有断言短语 ⇒ 空
    check("无断言短语 ⇒ 空", subject_of_line("- `some.rs` 的说明") == [])

    # ⑥ 有短语但没有候选 token（只有非路径 token）⇒ 空
    check("无候选 token ⇒ 空", subject_of_line("- 纯散文描述，零生产消费者") == [])

    # ⑦ 非候选 token 被过滤（带空格的长句不是路径）
    check("长句 token 被过滤", subject_of_line("- `this is a sentence` 零生产消费者") == [])

    # ⑧ 行号后缀被剥掉
    check("行号后缀剥除", subject_of_line("- `mod_x.rs:283` 零生产消费者") == ["mod_x.rs"],
          str(subject_of_line("- `mod_x.rs:283` 零生产消费者")))

    if failures:
        sys.stderr.write(f"自证失败：{failures}\n")
        return 1
    print("自证通过（8 类判据各自判对）")
    return 0


def main(argv: list) -> int:
    ap = argparse.ArgumentParser(description="断言主体判定器")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--phrases", action="store_true", help="打印短语表（shell 侧单一来源）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()
    if args.phrases:
        print("|".join(PHRASES))
        return 0

    for raw in sys.stdin.read().splitlines():
        for tok in subject_of_line(raw):
            print(tok)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
