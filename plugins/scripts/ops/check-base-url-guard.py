#!/usr/bin/env python3
"""check-base-url-guard.py —— 端点出网白名单门（SSRF 最小闭环）的**接线门**。

背景
----
`docs/architecture/misc/governance/DIRECTION-RECOMMENDATIONS-2026-10-21.md` §1
（用户已按推荐采纳）要求：provider 的 base_url 不得指向私有/链路本地/组播/CGNAT 段，
http 只允许本机回环，自建内网模型经**显式白名单**放行。

判据（为什么这个门不是「文件存在就绿」）
------------------------------------
守卫本体 `crates/neotrix-neobot/src/nt_base_url_guard.rs` 的单测只能证明
**纯函数**判得对，证明不了**它接在写路径上**。本门查的是接线：

G1 守卫模块存在且导出 `classify_base_url`。
G2 `Provider::validate_with_allowlist` 真的调用了 `classify_base_url`。
G3 provider 行的**唯一写入口** `upsert_provider` 调用了 `provider.validate()`
    （否则守卫是死代码：写库绕过了它）。
G4 `providers` 表的 INSERT **只**出现在 `nt_store_providers.rs`
    （出现第二处 = 绕过写入口 = 守卫失效）。
G5 `pair_core` 在**探活之前**调用了守卫
    （顺序反了 = 拒绝发生在一个已经发出的请求之后 ⇒ 守卫晚了）。

⛔ 本门**不**跑 cargo（构建慢且会与他窗抢锁）；判据全是源码接线事实。

用法
----
    python3 plugins/scripts/ops/check-base-url-guard.py            # 只读判定
    python3 plugins/scripts/ops/check-base-url-guard.py --selftest # 自证能红
    python3 plugins/scripts/ops/check-base-url-guard.py --strict   # 有违规 exit 1

纪律（本仓教训，见 RUST-STANDARDS.md §17.11）
------------------------------------------
· 「报 PASS 比报东西更危险」⇒ `--selftest` 必须能在合成夹具上**见红**。
· 否定断言（"INSERT 只出现在一处"）必须**无截断**枚举 + 计数，不许 `head`。
· macOS bash 3.2 无 `mapfile` ⇒ 本脚本用 Python，不踩那个坑。
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))

GUARD_REL = "crates/neotrix-neobot/src/nt_base_url_guard.rs"
PROVIDER_REL = "crates/neotrix-neobot/src/nt_provider.rs"
STORE_REL = "crates/neotrix-neobot/src/nt_store/nt_store_providers.rs"
CORE_REL = "crates/neotrix-neobot/src/nt_core.rs"
# 内置端点自举的落点：允许 INSERT OR IGNORE，但**必须**是字面回环常量。
SEED_REL = "crates/neotrix-neobot/src/nt_store/mod.rs"
# 允许清单：路径 -> 该语句附近必须出现的字面量（字面量 = 不可被变量/配置替换）。
SEED_ALLOWED = {SEED_REL: ("http://127.0.0.1",)}


def read(rel: str, root: str) -> str:
    path = os.path.join(root, rel)
    if not os.path.exists(path):
        return ""
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        return fh.read()


def strip_rust_comments(text: str) -> str:
    """去掉行注释与块注释。

    理由：门扫生产接线时，文档注释里提到某个符号**不算**接线
    （本仓铁律：注释/散文命中是误报源）。
    """
    out = []
    i = 0
    n = len(text)
    in_str = False
    while i < n:
        ch = text[i]
        if in_str:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
            continue
        if ch == '"':
            in_str = True
            out.append(ch)
            i += 1
            continue
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j == -1 else j
            continue
        if text.startswith("/*", i):
            j = text.find("*/", i + 2)
            i = n if j == -1 else j + 2
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def code(rel: str, root: str) -> str:
    return strip_rust_comments(read(rel, root))


def occurrences(haystack: str, needle: str) -> int:
    """无截断计数（否定断言的唯一可信口径）。"""
    if not needle:
        return 0
    return haystack.count(needle)


def find_files_with(root: str, rel_dir: str, needle: str) -> list[str]:
    """在目录里逐文件枚举含 needle 的文件（无截断）。"""
    hits = []
    base = os.path.join(root, rel_dir)
    for dirpath, _dirnames, filenames in os.walk(base):
        for name in sorted(filenames):
            if not name.endswith(".rs"):
                continue
            full = os.path.join(dirpath, name)
            rel = os.path.relpath(full, root)
            try:
                with open(full, "r", encoding="utf-8", errors="replace") as fh:
                    body = fh.read()
            except OSError:
                continue
            if needle in strip_rust_comments(body):
                hits.append(rel)
    return sorted(hits)


def check(root: str) -> list[tuple[str, bool, str]]:
    """返回 [(判据号, 通过?, 说明)]。"""
    results: list[tuple[str, bool, str]] = []

    guard_src = code(GUARD_REL, root)
    provider_src = code(PROVIDER_REL, root)
    store_src = code(STORE_REL, root)
    core_src = code(CORE_REL, root)

    # G1 守卫模块存在且导出判定函数
    has_guard = bool(guard_src) and "pub fn classify_base_url" in guard_src
    results.append(
        (
            "G1",
            has_guard,
            f"{GUARD_REL} 存在且导出 classify_base_url"
            if has_guard
            else f"{GUARD_REL} 缺失或没有 pub fn classify_base_url",
        )
    )

    # G2 Provider 校验路径真的调用守卫
    validate_calls = occurrences(provider_src, "classify_base_url")
    has_validate_with = "pub fn validate_with_allowlist" in provider_src
    g2 = has_validate_with and validate_calls >= 1
    results.append(
        (
            "G2",
            g2,
            f"Provider::validate_with_allowlist 调用 classify_base_url x{validate_calls}"
            if g2
            else (
                "Provider::validate_with_allowlist 未调用 classify_base_url"
                f"（validate_with_allowlist 存在={has_validate_with}，"
                f"调用数={validate_calls}）"
            ),
        )
    )

    # G3 唯一写入口调用 validate
    g3 = "upsert_provider" in store_src and occurrences(store_src, "provider.validate()") >= 1
    results.append(
        (
            "G3",
            g3,
            "upsert_provider 调用 provider.validate()"
            if g3
            else "upsert_provider 未调用 provider.validate() ⇒ 守卫不在写路径上",
        )
    )

    # G4 providers 表 INSERT 只有一处（绕过写入口 = 守卫失效）
    insert_sites = find_files_with(root, "crates/neotrix-neobot/src", "INSERT INTO providers")
    g4 = insert_sites == [STORE_REL]
    results.append(
        (
            "G4",
            g4,
            f"INSERT INTO providers 只在 {STORE_REL}"
            if g4
            else f"INSERT INTO providers 出现在 {insert_sites}（多处 = 绕过写入口）",
        )
    )

    # G4b 另一种写入写法（INSERT OR IGNORE INTO providers）也必须被看见。
    # 依据：2026-10-21 非作者读指出 G4 只搜字面量 `INSERT INTO providers`，
    # 看不见 `INSERT OR IGNORE INTO providers`（今天在内置端点自举处，硬编码回环常量，
    # 无实际绕过，但门在它声称守的不变式上有盲区）。
    # 判据：允许清单内的点，其语句附近必须出现**字面回环常量**（不得来自变量/配置）。
    or_ignore_sites = find_files_with(
        root, "crates/neotrix-neobot/src", "INSERT OR IGNORE INTO providers"
    )
    g4b_bad = []
    for rel in or_ignore_sites:
        need = SEED_ALLOWED.get(rel)
        if need is None:
            g4b_bad.append(f"{rel}（不在允许清单）")
            continue
        content = read(rel, root)
        idx = content.find("INSERT OR IGNORE INTO providers")
        window = content[max(0, idx - 200) : idx + 500]
        if not any(lit in window for lit in need):
            g4b_bad.append(f"{rel}（语句附近无字面回环 {need} ⇒ 种子 URL 可被替换）")
    g4b = not g4b_bad
    results.append(
        (
            "G4b",
            g4b,
            f"INSERT OR IGNORE 出现 {len(or_ignore_sites)} 处，均为字面回环常量"
            if g4b
            else f"INSERT OR IGNORE 越界：{g4b_bad}",
        )
    )

    # G5 pair_core 在探活之前调守卫
    pair_pos = core_src.find("pub fn pair_core")
    probe_pos = core_src.find("probe(", pair_pos) if pair_pos >= 0 else -1
    guard_pos = core_src.find("classify_base_url", pair_pos) if pair_pos >= 0 else -1
    if pair_pos < 0:
        g5 = False
        why = "找不到 pair_core"
    elif guard_pos < 0:
        g5 = False
        why = "pair_core 未调用 classify_base_url ⇒ 探活先于守卫（守卫晚了）"
    elif probe_pos < 0:
        g5 = False
        why = "找不到 pair_core 里的 probe 调用（判据失配，需人工复核）"
    elif guard_pos < probe_pos:
        g5 = True
        why = "pair_core 先守卫后探活"
    else:
        g5 = False
        why = "pair_core 里守卫在 probe 之后 ⇒ 拒绝发生得太晚"
    results.append(("G5", g5, why))

    return results


def remove_guard_block(lines: list[str]) -> tuple[list[str], bool]:
    """按大括号配平摘掉 `if let ...BaseUrlVerdict::Deny { reason } =` 整块。

    为什么不用正则：源码形态一变正则就静默不匹配 ⇒ 变异「不成立」却报 PASS
    （本仓教训：变异必须命中被测分支，否则什么也证明不了）。
    """
    start = None
    for i, line in enumerate(lines):
        if "BaseUrlVerdict::Deny" in line and "if let" in line:
            start = i
            break
    if start is None:
        return lines, False
    # 块的开括号在**下一行**（`if let ... =` 换行后单独一行 `{`）。
    # 不能从 `if let` 那行开始数大括号 —— 那行自带 `{ reason }`，净深度为 0，
    # 会把块尾误判成块首（变异「不成立」却报 PASS，本仓踩过三次的坑）。
    open_at = None
    for i in range(start + 1, len(lines)):
        if lines[i].strip() == "{":
            open_at = i
            break
    if open_at is None:
        return lines, False
    depth = 0
    end = None
    for i in range(open_at, len(lines)):
        depth += lines[i].count("{") - lines[i].count("}")
        if depth <= 0:
            end = i
            break
    if end is None:
        return lines, False
    return lines[:start] + lines[end + 1 :], True


def selftest() -> int:
    """自证：夹具「守卫接上了」判绿；夹具「守卫被摘掉」必须判红。"""
    failures = []

    # --- 夹具 1：完整接线 ⇒ 必须全绿 -------------------------------------
    with tempfile.TemporaryDirectory() as tmp:
        root = os.path.join(tmp, "repo")
        for rel in (GUARD_REL, PROVIDER_REL, STORE_REL, CORE_REL, SEED_REL):
            dst = os.path.join(root, rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(os.path.join(REPO, rel), dst)
        good = check(root)
        bad = [r for r in good if not r[1]]
        if bad:
            failures.append(f"夹具1（完整接线）应全绿，实际红于：{bad}")
        else:
            print("selftest: 夹具1（完整接线）判绿 —— 通过")

        # --- 夹具 2：摘掉 validate 里的守卫调用 ⇒ 必须判红 ----------------
        prov = os.path.join(root, PROVIDER_REL)
        with open(prov, "r", encoding="utf-8") as fh:
            lines = fh.readlines()
        mutated, removed = remove_guard_block(lines)
        if not removed:
            failures.append("夹具2：无法定位守卫调用块（源码形态变了，变异不成立）")
        else:
            with open(prov, "w", encoding="utf-8") as fh:
                fh.writelines(mutated)
            res = check(root)
            red = [r[0] for r in res if not r[1]]
            if "G2" not in red:
                failures.append(f"夹具2（摘掉守卫调用）应见红，实际判据红于：{red}")
            else:
                print("selftest: 夹具2（摘掉守卫调用）判红于 G2 —— 通过")
            # 还原，供后续夹具使用
            with open(prov, "w", encoding="utf-8") as fh:
                fh.writelines(lines)

        # --- 夹具 3：内置自举的种子 URL 换成非回环 ⇒ G4b 必须判红 ---------
        seed = os.path.join(root, SEED_REL)
        with open(seed, "r", encoding="utf-8") as fh:
            seed_text = fh.read()
        mutated_seed = seed_text.replace("http://127.0.0.1:3000/v1", "http://10.1.2.3:3000/v1")
        if mutated_seed == seed_text:
            failures.append("夹具3：未能在种子里定位回环字面量（源码形态变了，变异不成立）")
        else:
            with open(seed, "w", encoding="utf-8") as fh:
                fh.write(mutated_seed)
            res = check(root)
            red = [r[0] for r in res if not r[1]]
            if "G4b" not in red:
                failures.append(f"夹具3（种子 URL 非回环）应见红于 G4b，实际红于：{red}")
            else:
                print("selftest: 夹具3（种子 URL 换非回环）判红于 G4b —— 通过")
            with open(seed, "w", encoding="utf-8") as fh:
                fh.write(seed_text)

        # --- 夹具 4：新增一处不在允许清单的 OR IGNORE 写入 ⇒ G4b 判红 ----
        rogue_rel = "crates/neotrix-neobot/src/nt_store/nt_store_rogue_seed.rs"
        rogue = os.path.join(root, rogue_rel)
        os.makedirs(os.path.dirname(rogue), exist_ok=True)
        with open(rogue, "w", encoding="utf-8") as fh:
            fh.write(
                "// 合成夹具：越界的内置种子写法（不在允许清单）\n"
                'let _ = conn.execute("INSERT OR IGNORE INTO providers(name,base_url) '
                "VALUES('x','http://169.254.169.254/v1')\", []);\n"
            )
        res = check(root)
        red = [r[0] for r in res if not r[1]]
        if "G4b" not in red:
            failures.append(f"夹具4（越界 OR IGNORE 写入）应见红于 G4b，实际红于：{red}")
        else:
            print("selftest: 夹具4（越界 OR IGNORE 写入）判红于 G4b —— 通过")
        os.remove(rogue)

    if failures:
        for f in failures:
            print(f"selftest FAIL: {f}")
        return 1
    print("selftest: 4/4 通过")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="端点出网白名单门（SSRF 最小闭环）接线判定")
    ap.add_argument("--selftest", action="store_true", help="自证本门能判红（合成夹具）")
    ap.add_argument("--strict", action="store_true", help="有违规则 exit 1")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    results = check(REPO)
    failed = 0
    for gid, ok, why in results:
        mark = "PASS" if ok else "FAIL"
        if not ok:
            failed += 1
        print(f"{mark} {gid}: {why}")
    print(f"[base-url-guard] {len(results) - failed}/{len(results)} 判据通过")
    if failed and args.strict:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
