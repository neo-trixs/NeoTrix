#!/usr/bin/env python3
"""E4 长检门 v1（RULER-grounded 长上下文检索门）。

方法论（RULER 2404.06654 的有界子集，非其完整 13 任务）：
  配置 A = MQ-NIAH（多查询：8 个互异 key，各 1 值，全取=无遗漏召回）；
  配置 B = MV-NIAH（多值：1 个 key 挂 4 值，全取）。
  针脚按分数深度铺放（含 0.5 中段 + 0.9+ 晚段，覆盖 lost-in-middle 与晚段），
  干草堆掺 MK 式硬干扰项（同形 key-number 行，key 永不被问）。
通过线：12/12 精确命中。单样本（n=1）—— 本门是**筛选器**，不是 benchmark 主张；
  失手只判 FAIL 不做归因，不重跑（重跑即挑结果）。

口径：
  --selftest  离线自证：确定性（同种子同哈希）+ 针脚深度落点 +  scorer 对
              标准答案 PASS、对错答案 FAIL（三向，零残留 /tmp 以外不写盘）。
  --run       实测：同草堆前缀连发两问（服务端 slot 缓存使第二问只走后缀），
              成绩单写 models/training/e4_last.json（证据链）。

用法：
  python3 models/training/nt_e4_longctx.py --selftest
  python3 models/training/nt_e4_longctx.py --run [--endpoint URL] [--tokens-min N]
"""
import argparse
import hashlib
import json
import random
import sys
import urllib.request

SEED = 20261016
A_KEYS = ["QUORBLE", "FLINTEX", "VOMBRAL", "ZENTHIC",
          "PLOCKER", "DRUVANE", "SKALMIR", "WREETH"]
A_DEPTHS = [0.05, 0.20, 0.35, 0.50, 0.60, 0.75, 0.88, 0.97]
B_KEY = "SIGNAL"
B_DEPTHS = [0.12, 0.45, 0.68, 0.93]
TOK_MIN_DEFAULT = 95000
TOK_MAX_DEFAULT = 105000

_FILL = [
    "Harbor ledgers record tide, timber and tariff in equal measure.",
    "The night cartographer charts streets that only appear in rain.",
    "Glass orchards bloom along the meridian of quiet houses.",
    "A committee of sparrows audits the morning crumb supply.",
    "Copper bells count the hours between ferry departures.",
    "The archive smells of cedar, ink and patient dust.",
    "Lantern keepers trade rumors with the moths at dusk.",
    "Stone bridges remember every footstep since the thaw.",
    "The baker folds starlight into the second batch of loaves.",
    "River clerks stamp each passing cloud before noon.",
    "Brass telescopes watch the harbor for returning ships.",
    "The museum of small hours opens only on foggy Tuesdays.",
    "Ink merchants argue about the blueness of yesterday.",
    "The lighthouse keeper collects echoes in labeled jars.",
    "Wooden gears turn slowly beneath the quiet millpond.",
    "Paper cranes migrate south before the first frost.",
    "The conductor tunes the station clock to birdsong.",
    "Salt merchants weigh the sea one spoonful at a time.",
    "The observatory cat sleeps through every meteor shower.",
    "Candle makers render moonlight into winter stock.",
    "The map room floor is tiled with obsolete coastlines.",
    "Ferrymen memorize the river in three different dialects.",
    "The clock tower pigeons hold their parliament at dawn.",
    "Gardeners prune the hedges into questions and answers.",
    "The print shop sets type for proclamations nobody reads.",
    "Umbrella menders forecast weather by the ache in springs.",
    "The night train carries letters addressed to the tide.",
    "Beekeepers negotiate pollination treaties each spring.",
    "The observatory dome opens like a sleepy eyelid.",
    "Chimney swifts deliver the evening news in spirals.",
]


def _rng(seed=SEED):
    return random.Random(seed)


def build_haystack(n_seg=1100, seed=SEED):
    """返回 (segments, a_pairs, b_vals, distractors)。针脚按分数深度插入。"""
    rng = _rng(seed)
    vals = rng.sample(range(50000, 60000), len(A_KEYS) + len(B_DEPTHS))
    a_pairs = list(zip(A_KEYS, [str(v) for v in vals[:len(A_KEYS)]]))
    b_vals = [str(v) for v in vals[len(A_KEYS):]]
    distract_pool = sorted(rng.sample(range(10000, 50000), 64))
    segs = []
    for i in range(n_seg):
        s1 = _FILL[rng.randrange(len(_FILL))]
        s2 = _FILL[rng.randrange(len(_FILL))]
        segs.append(f"[seg-{i:04d}] {s1} {s2}")
    used = {str(v) for _, v in a_pairs} | set(b_vals)
    dkeys = [f"DKEY-{k:02d}" for k in range(64)]
    di = 0
    for i in range(0, n_seg, max(1, n_seg // 64)):
        if di < 64:
            segs[i] += f" Registry note {dkeys[di]} {distract_pool[di]}."
            di += 1
    assert not (set(distract_pool) & used), "干扰值撞答案值"
    for (key, val), d in zip(a_pairs, A_DEPTHS):
        pos = min(n_seg - 1, int(n_seg * d))
        segs[pos] += f" Official dispatch code {key} {val}."
    for val, d in zip(b_vals, B_DEPTHS):
        pos = min(n_seg - 1, int(n_seg * d))
        segs[pos] += f" Official dispatch code {B_KEY} {val}."
    return segs, a_pairs, b_vals


def haystack_text(segs):
    return "\n".join(segs)


QA = ("Below is a registry log. List ALL eight dispatch codes as "
      "`KEY VALUE` lines, one per line, no extra text.\n"
      "Keys: " + ", ".join(A_KEYS) + ".")
QB = (f"Below is a registry log. List ALL values for dispatch code {B_KEY} "
      f"as `VALUE` lines, one per line, no extra text.")


def score(answer, a_pairs, b_vals):
    """返回 (hits, total, 明细)。精确子串命中，大小写敏感（针脚全大写+纯数字）。"""
    detail = {}
    for key, val in a_pairs:
        ok = (key in answer) and (val in answer)
        detail[f"A:{key}"] = ok
    for val in b_vals:
        detail[f"B:{B_KEY}:{val}"] = val in answer
    hits = sum(1 for v in detail.values() if v)
    return hits, len(detail), detail


def aggregate_samples(details):
    """多样本聚合（pass@k 纪律，GRAM intake 落地）：PASS 当且仅当每样本全中。

    details 为每样本的明细 dict 列表。空列表 ⇒ (0, 0, False)（无证据即 FAIL）。
    返回 (每针脚命中样本数, 样本数, 是否PASS)。
    """
    if not details:
        return {}, 0, False
    per_needle = {}
    for d in details:
        for k, v in d.items():
            per_needle.setdefault(k, []).append(1 if v else 0)
    counts = {k: sum(v) for k, v in per_needle.items()}
    passed = all(all(v) for v in per_needle.values())
    return counts, len(details), passed


def _post(endpoint, payload, timeout):
    req = urllib.request.Request(
        endpoint.rstrip("/") + "/v1/chat/completions",
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.load(r)


def tokenize(endpoint, text, timeout=120):
    req = urllib.request.Request(
        endpoint.rstrip("/") + "/tokenize",
        data=json.dumps({"content": text}).encode(),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return len(json.load(r)["tokens"])


def fit_haystack(endpoint, tok_min, tok_max, timeout=300):
    """二进制裁段数，使 tokenize 落入 [tok_min, tok_max]；返回 (segs, ntok)。"""
    lo, hi, best = 200, 6000, None
    while lo <= hi:
        mid = (lo + hi) // 2
        segs, _, _ = build_haystack(mid)
        n = tokenize(endpoint, haystack_text(segs), timeout)
        if n < tok_min:
            lo = mid + 1
        elif n > tok_max:
            best = (mid, n)
            hi = mid - 1
        else:
            return segs, n
    if best is None:
        raise RuntimeError("裁不到目标带（服务端 tokenizer 异常？）")
    segs, _, _ = build_haystack(best[0])
    return segs, best[1]


def cmd_run(endpoint, tok_min, tok_max, samples=1):
    segs, a_pairs, b_vals = None, None, None
    base, _, _ = build_haystack(1100)
    # 先按 1100 段试水，超带则二进制裁
    n0 = tokenize(endpoint, haystack_text(base))
    if tok_min <= n0 <= tok_max:
        segs, ntok = base, n0
    else:
        segs, ntok = fit_haystack(endpoint, tok_min, tok_max)
    # 针脚在最终段数下重建（深度按最终长度算）
    segs, a_pairs, b_vals = build_haystack(len(segs))
    hay = haystack_text(segs)
    ntok = tokenize(endpoint, hay)
    out = {"hay_tokens": ntok, "n_seg": len(segs), "samples": samples, "qs": []}
    all_details = []
    for s in range(max(1, samples)):
        pair_answers = []
        for q in (QA, QB):
            body = {"messages": [{"role": "user", "content": hay + "\n\n" + q}],
                    "temperature": 0, "max_tokens": 512}
            resp = _post(endpoint, body, timeout=1200)
            ans = resp["choices"][0]["message"]["content"]
            pair_answers.append(ans)
            out["qs"].append({"sample": s, "q": q[:60], "answer": ans,
                              "prompt_tokens": resp.get("usage", {}).get("prompt_tokens"),
                              "finish": resp["choices"][0].get("finish_reason")})
        joined = "\n".join(pair_answers)
        _, _, detail = score(joined, a_pairs, b_vals)
        all_details.append(detail)
    counts, n, passed = aggregate_samples(all_details)
    out.update({"per_needle_hits": counts, "hits": sum(counts.values()),
                "total": len(counts) * n if n else 0,
                "verdict": "PASS" if passed else "FAIL"})
    with open("models/training/e4_last.json", "w") as f:
        json.dump(out, f, ensure_ascii=False, indent=1)
    for k in sorted(counts):
        print(f"{counts[k]}/{n} {k}")
    print(f"E4-VERDICT: {out['verdict']} ({out['hits']}/{out['total']}) @ {ntok} hay-tokens x{n}")
    return 0 if passed else 1


def cmd_selftest():
    # 1) 确定性：同种子同哈希
    h1 = hashlib.sha256(haystack_text(build_haystack(60)[0]).encode()).hexdigest()
    h2 = hashlib.sha256(haystack_text(build_haystack(60)[0]).encode()).hexdigest()
    assert h1 == h2, "同种子必须同草堆"
    # 2) 针脚落点：8A+4B 全在、深度单调
    segs, a_pairs, b_vals = build_haystack(200)
    assert len(a_pairs) == 8 and len(b_vals) == 4
    for (k, v), d in zip(a_pairs, A_DEPTHS):
        assert f"{k} {v}" in segs[min(199, int(200 * d))]
    # 3) scorer：标准答案 PASS、错答案 FAIL
    good = "\n".join(f"{k} {v}" for k, v in a_pairs) + "\n" + "\n".join(b_vals)
    h, t, _ = score(good, a_pairs, b_vals)
    assert (h, t) == (12, 12), (h, t)
    bad = "QUORBLE 00000\nnothing here"
    h, t, _ = score(bad, a_pairs, b_vals)
    assert h < t, "错答案必须 FAIL"
    # 4) 干扰值与答案值不交（构造期 assert 已保，此处复核口径）
    assert len({v for _, v in a_pairs} | set(b_vals)) == 12
    # 5) pass@k 聚合：全样本全中才 PASS；一样本一针脚 miss 即 FAIL；空即 FAIL
    full = {f"k{i}": True for i in range(12)}
    c, n, ok = aggregate_samples([dict(full), dict(full)])
    assert ok and n == 2 and all(v == 2 for v in c.values())
    bad1 = dict(full)
    bad1["k3"] = False
    c, n, ok = aggregate_samples([dict(full), bad1])
    assert not ok and c["k3"] == 1 and n == 2
    c, n, ok = aggregate_samples([])
    assert (c, n, ok) == ({}, 0, False)
    print("selftest ok: 确定性 + 落点 + scorer双向 + 值域不交 + pass@k聚合三向")
    return 0


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--run", action="store_true")
    ap.add_argument("--endpoint", default="http://127.0.0.1:8089")
    ap.add_argument("--tokens-min", type=int, default=TOK_MIN_DEFAULT)
    ap.add_argument("--tokens-max", type=int, default=TOK_MAX_DEFAULT)
    ap.add_argument("--samples", type=int, default=1,
                    help="pass@k 采样数（每样本 QA+QB 各一问；PASS 须每样本 12/12）")
    a = ap.parse_args(argv)
    if a.selftest:
        return cmd_selftest()
    if a.run:
        return cmd_run(a.endpoint, a.tokens_min, a.tokens_max, a.samples)
    ap.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
