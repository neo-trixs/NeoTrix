#!/usr/bin/env python3
"""全量微调验收：base vs 全量模型在同分布上的 PPL-loss 对比.
用法: python3 models/training/eval_full.py --model models/minimind-3-neotrix-v2 [--data ..] [--n 100]
delta<-0.05 判 INFUSED（学到东西），否则 FLAT。

长度感知分列（I3，EfficientThink M2 奖励表离线化，只评分不改 verdict）：
  python3 models/training/eval_full.py --length-aware --selftest
  python3 models/training/eval_full.py --length-aware --from-ab-report models/training/ab_next_report.md
该模式仅用 stdlib（不碰 torch/transformers），PPL 原路不受影响。
详见 docs/architecture/ABSORPTION-EFFICIENTTHINK-ANTISTALL-2026-10-15.md §3-I3。
"""
import argparse
import json
import os
import random
import re

try:
    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer
    _HAS_TORCH = True
except ImportError:  # --length-aware 模式不需要 torch；PPL 路径缺 torch 时显式报错
    _HAS_TORCH = False


def ppl(model, tok, texts, max_len=256):
    model.eval()
    tot, n = 0.0, 0
    with torch.no_grad():
        for t in texts:
            ids = tok.encode(t, truncation=True, max_length=max_len)
            if len(ids) < 8:
                continue
            inp = torch.tensor([ids])
            tot += model(input_ids=inp, labels=inp).loss.item()
            n += 1
    return tot / max(1, n)


# ── I3：M2 奖励表离线化（EfficientThink Coder390；只评分，不改任何 verdict）──
# 短对(<24K)+1.05 / 长对+1.0 / 短错-0.2 / 错24–48K-0.5 / 错≥48K-0.7 /
# 94K帽有错答-0.9 / 空答-1.0。罚只落错轨迹（长对仍正奖励）。
SHORT_TOK = 24000
MID_TOK = 48000


def length_reward(correct, n_tokens, empty=False, hit_cap=False):
    """M2 分值。correct: True/False/None（None=未判分→返回 None，不计入均值）。
    hit_cap 仅指 94K 推理帽有错答（-0.9）；小 max_new 打满不算（见调用方注释）。"""
    if correct is None:
        return None
    if empty:
        return -1.0
    if correct:
        return 1.05 if n_tokens < SHORT_TOK else 1.0
    if hit_cap:
        return -0.9
    if n_tokens < SHORT_TOK:
        return -0.2
    if n_tokens < MID_TOK:
        return -0.5
    return -0.7


def auto_label(length, repeat):
    """ab_next 报告自带规则的机械化（报告小结原话：len<5 视为拒答/塌缩；
    repeat 越低越好）。返回 (correct, empty)；判不出的给 None（未判分，不编造）。"""
    if length == 0:
        return (False, True)
    if length < 5:
        return (False, False)
    if repeat is not None and repeat >= 0.95:
        return (False, False)
    return (None, False)


def parse_ab_report(path):
    """解析 ab_next_report.md 的 `- full/next: len=L repeat=R` 行（不读 gen 正文，
    len/repeat 已记录）。返回 [{id, model, len, repeat}]。"""
    rows = []
    cur_p = "P?"
    with open(path, encoding="utf-8") as f:
        for line in f:
            s = line.strip()
            m = re.match(r"## (P\d+):", s)
            if m:
                cur_p = m.group(1)
                continue
            m = re.match(r"- (full|next): len=(\d+) repeat=([\d.]+)", s)
            if m:
                rows.append({"id": f"{cur_p}-{m.group(1)}", "model": m.group(1),
                             "len": int(m.group(2)), "repeat": float(m.group(3))})
    return rows


def score_rows(rows):
    """行需含 len（字符数，上界估计≈token：CJK 1字≈1tok，latin 高估但同管线可比；
    tier 阈值粗到 24K，本量级不敏感）。返回 (明细, {model: (均值, 已判分n)})。"""
    detail, agg = [], {}
    for r in rows:
        correct, empty = (r["correct"], r.get("empty", False)) if "correct" in r \
            else auto_label(r["len"], r.get("repeat"))
        rw = length_reward(correct, r["len"], empty=empty)
        detail.append({**r, "correct": correct, "empty": empty, "reward": rw})
        if rw is not None:
            s, n = agg.get(r["model"], (0.0, 0))
            agg[r["model"]] = (s + rw, n + 1)
    means = {m: (round(s / n, 3), n) for m, (s, n) in agg.items()}
    return detail, means


def length_aware_selftest():
    """新门自证：9 个互异 cell 全覆盖；任一分值写错必红（期望值两两不同构）。"""
    cases = [
        # (correct, n, empty, hit_cap, 期望)
        (True, 100, False, False, 1.05),     # 短对
        (True, 30000, False, False, 1.0),    # 长对（仍正奖励，不压长推理）
        (False, 100, False, False, -0.2),    # 短错
        (False, 30000, False, False, -0.5),  # 错 24–48K
        (False, 60000, False, False, -0.7),  # 错 ≥48K
        (False, 94208, False, True, -0.9),   # 94K 帽有错答
        (False, 0, True, False, -1.0),       # 空答（压倒一切）
        (True, 0, True, False, -1.0),        # 空答即使判对也罚（空即无答）
        (None, 100, False, False, None),     # 未判分→不计入
    ]
    for i, (c, n, e, h, want) in enumerate(cases):
        got = length_reward(c, n, empty=e, hit_cap=h)
        assert got == want, f"cell#{i} 期望 {want} 实际 {got}"
    # auto_label 边界：0空 / <5塌缩 / ≥0.95复读 / 其余未判分
    assert auto_label(0, 1.0) == (False, True)
    assert auto_label(4, 0.5) == (False, False)
    assert auto_label(60, 1.0) == (False, False)
    assert auto_label(67, 0.567) == (None, False)
    print(f"selftest PASS: {len(cases)} reward cells + 4 label boundaries", flush=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=False, default=None, help="全量微调输出目录（PPL 模式必填）")
    ap.add_argument("--base", default="models/minimind-3")
    ap.add_argument("--data", default="models/training/pretrain_clean.jsonl")
    ap.add_argument("--n", type=int, default=100)
    ap.add_argument("--seed", type=int, default=11)
    ap.add_argument("--length-aware", action="store_true", help="I3 离线分列模式（stdlib only）")
    ap.add_argument("--from-ab-report", default=None, help="解析 ab_next_report.md 的 len/repeat 行并打分")
    ap.add_argument("--scores-in", default=None, help="通用输入 JSONL（{id,model,len,repeat?,correct?}）")
    ap.add_argument("--scores-out", default=None, help="分列明细落盘 JSONL")
    ap.add_argument("--selftest", action="store_true", help="M2 表边界自证")
    args = ap.parse_args()

    if args.length_aware:
        if args.selftest:
            length_aware_selftest()
            return
        if args.scores_in:
            rows = [json.loads(l) for l in open(args.scores_in, encoding="utf-8") if l.strip()]
        elif args.from_ab_report:
            rows = parse_ab_report(args.from_ab_report)
            if not rows:
                print(f"no rows parsed from {args.from_ab_report}", flush=True)
                return
        else:
            ap.error("--length-aware 需要 --selftest / --from-ab-report / --scores-in 之一")
        detail, means = score_rows(rows)
        for d in detail:
            print(f"{d['id']}: model={d['model']} len={d['len']} "
                  f"repeat={d.get('repeat')} correct={d['correct']} reward={d['reward']}", flush=True)
        n_ungraded = sum(1 for d in detail if d["reward"] is None)
        print(f"means(graded only)={json.dumps(means, ensure_ascii=False)} "
              f"ungraded={n_ungraded}/{len(detail)} (只评分，不改 verdict)", flush=True)
        if args.scores_out:
            with open(args.scores_out, "w", encoding="utf-8") as f:
                for d in detail:
                    f.write(json.dumps(d, ensure_ascii=False) + "\n")
            print(f"... scored -> {args.scores_out}", flush=True)
        return

    if not _HAS_TORCH:
        raise SystemExit("PPL 模式需要 torch+transformers（--length-aware 模式不需要）")
    if not args.model:
        ap.error("--model 必填（PPL 模式）")

    base = args.base if os.path.isabs(args.base) else os.path.join(os.getcwd(), args.base)
    model = args.model if os.path.isabs(args.model) else os.path.join(os.getcwd(), args.model)
    data = args.data if os.path.isabs(args.data) else os.path.join(os.getcwd(), args.data)

    random.seed(args.seed)
    rows = []
    for line in open(data, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        try:
            t = json.loads(line).get("text", "")
        except json.JSONDecodeError:
            continue
        if t and t.strip():
            rows.append(t.strip())
    texts = random.sample(rows, min(args.n, len(rows)))
    print(f"texts={len(texts)}", flush=True)

    tok = AutoTokenizer.from_pretrained(base, trust_remote_code=True)
    m0 = AutoModelForCausalLM.from_pretrained(base, trust_remote_code=True)
    l0 = ppl(m0, tok, texts)
    print(f"base PPL-loss: {l0:.3f}", flush=True)
    del m0

    m1 = AutoModelForCausalLM.from_pretrained(model, trust_remote_code=True)
    l1 = ppl(m1, tok, texts)
    print(f"full PPL-loss: {l1:.3f}", flush=True)
    print(f"delta: {l0 - l1:+.3f} ({'INFUSED' if l1 < l0 - 0.05 else 'FLAT'})", flush=True)


if __name__ == "__main__":
    main()
