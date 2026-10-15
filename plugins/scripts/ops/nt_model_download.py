#!/usr/bin/env python3
"""nt_model_download — 模型权重下载的零编译能力脚本。

R-P79 生产接线：与 `nt-model-download`（Rust bin）同语义的 Python 镜像，
HF resolve → 流式落盘 models/ → LFS oid（= 内容 SHA-256）校验 → `.done` 幂等。

为什么要有这个脚本（而非只留 Rust bin）：
- `cargo test --bin nt-model-download` 再小也要链接整个 `neotrix` lib
  （tokio/reqwest/chromiumoxide/ort…，数分钟），而它的 5 个单测全是纯函数
  （url 形状 / 预设表 / 参数解析 / 落点规则），零 I/O。
- 本脚本只用标准库（urllib/hashlib/argparse），零构建、<0.5s 启动，
  与仓内 100+ `nt_*.py` 同模式（见 `nt_hf_rows_download.py` 头注“零构建即可跑”）。
- 分工：日常拉权重/验证用本脚本；Rust bin 保留为类型化门（CI/审计口径）。

用法（项目根执行）:
  python3 plugins/scripts/ops/nt_model_download.py --preset qwen35-9b-q4km [--out models/qwen35-9b-uncensored]
  python3 plugins/scripts/ops/nt_model_download.py --repo OWNER/NAME --file a.gguf [--sha256 OID] --out models/xxx
  python3 plugins/scripts/ops/nt_model_download.py --preset qwen35-9b-q4km --dry-run   # 只打印 URL/尺寸，不下载
  python3 plugins/scripts/ops/nt_model_download.py --selftest

退出码：0 全成 / 1 下载或校验失败 / 2 用法错。
幂等：已存在且 `<dest>.done` 标记完整即跳过；`--force` 删 `.done` 重下。
"""
import argparse
import hashlib
import os
import sys
import urllib.request

PRESET_NAME = "qwen35-9b-q4km"
PRESET_REPO = "HauhauCS/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive"
PRESET_REVISION = "main"
PRESET_OUT_DIR = os.path.join("models", "qwen35-9b-uncensored")
PRESET_Q4KM = "Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-Q4_K_M.gguf"
PRESET_Q4KM_SHA256 = "2ca636d9e81d3d23ca9b60c234fe185d30ec082eeba69ce770fdb0c76559a4f5"
PRESET_Q4KM_SIZE = 5627044224
PRESET_MMPROJ = "mmproj-Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-BF16.gguf"
PRESET_MMPROJ_SHA256 = "05f662501f8bd45607b079723a3e238a4e888fd085a10a53f4057a0e250f6934"
PRESET_MMPROJ_SIZE = 921704448

UA = "NeoTrix/0.23 (nt_model_download.py)"
CHUNK = 1 << 20  # 1MiB 流式写 + 同步算 sha256
MAX_ATTEMPTS = 4  # 每文件最多 4 次（含续传），仍不满则报失败


def size_ok(actual, expected):
    """尺寸门：expected=0 表未知（通用 --repo/--file 模式），未知即放行靠 sha256 兜底。"""
    return expected <= 0 or actual == expected


def parse_content_range(value):
    """`bytes 100-200/5627…` → (start, total)；解析失败返回 (None, None)。"""
    try:
        units, _, rest = value.partition(" ")
        if units.strip().lower() != "bytes":
            return (None, None)
        range_part, _, total = rest.partition("/")
        start, _, _end = range_part.partition("-")
        return (int(start), int(total))
    except (ValueError, AttributeError):
        return (None, None)


def hf_resolve_url(repo, revision, filename):
    return "https://huggingface.co/%s/resolve/%s/%s" % (
        repo.strip().strip("/"), revision.strip(), filename.strip())


def preset_9b_q4km(out_dir):
    out = out_dir.strip() or PRESET_OUT_DIR
    return (PRESET_REPO, PRESET_REVISION, out, [
        (PRESET_Q4KM, PRESET_Q4KM_SHA256, PRESET_Q4KM_SIZE),
        (PRESET_MMPROJ, PRESET_MMPROJ_SHA256, PRESET_MMPROJ_SIZE),
    ])


def dest_for(out, filename, multi):
    # 与 Rust `dest_for` 同口径：多文件或 out 非 .gguf 路径 → join；单文件且 out 本身是 .gguf → 直用。
    if multi or not out.endswith(".gguf"):
        return os.path.join(out, filename)
    return out


def done_marker(dest):
    # Rust 侧兼容两种形态：`<dest>.done` 与 `stem.gguf.done`，此处统一用 `<dest>.done`。
    return dest + ".done"


def is_done(dest):
    try:
        with open(done_marker(dest), encoding="utf-8") as fh:
            return fh.read().strip() == "ok"
    except OSError:
        return False


def mark_done(dest):
    with open(done_marker(dest), "w", encoding="utf-8") as fh:
        fh.write("ok")


def clear_done(dest):
    try:
        os.remove(done_marker(dest))
    except OSError:
        pass


def download_one(url, dest, expected_size=0):
    """流式下载；支持 Range 续传 + 尺寸门 + 重试。

    2026-10-15 实测教训：urllib 对 CDN 提前 EOF 的短读不抛异常，
    首版无尺寸校验直接把 4.4G/5.6G 的截断文件当完整（GGUF 魔数正常，
    x-linked-size/ETag 证实上游未变）。故尺寸已知时必须强制相等，
    不满即续传/重试，不写 `.done`。
    """
    import time as _time
    last_err = "unknown"
    for attempt in range(1, MAX_ATTEMPTS + 1):
        try:
            existing = os.path.getsize(dest) if os.path.exists(dest) else 0
            if expected_size > 0 and existing > expected_size:
                os.remove(dest)  # 本地比上游大：脏文件，从头来
                existing = 0
            if size_ok(existing, expected_size) and existing > 0:
                return  # 已完整（调用方再做 sha256 终验）
            headers = {"User-Agent": UA}
            if existing > 0:
                headers["Range"] = "bytes=%d-" % existing
            req = urllib.request.Request(url, headers=headers)
            with urllib.request.urlopen(req, timeout=120) as resp:
                status = getattr(resp, "status", 200)
                if existing > 0 and status == 206:
                    start, _total = parse_content_range(resp.headers.get("Content-Range", ""))
                    if start is None or start != existing:
                        existing = 0  # 服务端偏移对不上：从头来
                    mode = "ab" if existing > 0 else "wb"
                else:
                    # 200（含服务端无视 Range 全量返回）：必须重写，否则 ab 会拼坏文件。
                    existing = 0
                    mode = "wb"
                with open(dest, mode) as fh:
                    while True:
                        buf = resp.read(CHUNK)
                        if not buf:
                            break
                        fh.write(buf)
            actual = os.path.getsize(dest)
            if size_ok(actual, expected_size):
                return
            last_err = "size %d != expected %d (attempt %d/%d)" % (
                actual, expected_size, attempt, MAX_ATTEMPTS)
        except Exception as e:  # noqa: BLE001 — 记因重试，不中断整批
            last_err = "%s (attempt %d/%d)" % (str(e)[:150], attempt, MAX_ATTEMPTS)
        _time.sleep(min(2 ** attempt, 8))
    raise RuntimeError("download incomplete: %s" % last_err)


def verify_sha256(dest, expected):
    if not expected.strip():
        return True
    h = hashlib.sha256()
    with open(dest, "rb") as fh:
        while True:
            buf = fh.read(CHUNK)
            if not buf:
                break
            h.update(buf)
    return h.hexdigest().lower() == expected.strip().lower()

def selftest():
    u = hf_resolve_url("HauhauCS/Qwen3.5-9B-X", "main", "a.gguf")
    assert u == "https://huggingface.co/HauhauCS/Qwen3.5-9B-X/resolve/main/a.gguf", u
    repo, rev, out, jobs = preset_9b_q4km("")
    assert repo == PRESET_REPO and rev == "main"
    assert out == PRESET_OUT_DIR, out
    assert len(jobs) == 2 and "Q4_K_M" in jobs[0][0] and jobs[1][0].startswith("mmproj-")
    assert jobs[0][1] == PRESET_Q4KM_SHA256 and jobs[1][1] == PRESET_MMPROJ_SHA256
    assert dest_for("models/x", "a.gguf", True) == os.path.join("models/x", "a.gguf")
    assert dest_for("models/x/a.gguf", "a.gguf", False) == "models/x/a.gguf"
    # 尺寸门 + Content-Range 解析（截断教训的回归口径）
    assert size_ok(5, 0) and size_ok(5, 5) and not size_ok(4, 5)
    assert parse_content_range("bytes 100-200/5627") == (100, 5627)
    assert parse_content_range("junk") == (None, None)
    print("selftest ok: url/preset/dest_for/size 门同 Rust 单测口径")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="nt_model_download")
    ap.add_argument("--preset", default="")
    ap.add_argument("--repo", default="")
    ap.add_argument("--revision", default=PRESET_REVISION)
    ap.add_argument("--file", action="append", default=[])
    ap.add_argument("--sha256", action="append", default=[])
    ap.add_argument("--out", default="")
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args(argv)

    if args.selftest:
        selftest()
        return 0

    if args.preset:
        if args.preset != PRESET_NAME:
            print("未知预设 %s（仅支持 %s）" % (args.preset, PRESET_NAME), file=sys.stderr)
            return 2
        repo, revision, out, jobs = preset_9b_q4km(args.out or PRESET_OUT_DIR)
    else:
        if not args.repo.strip() or not args.file or not args.out.strip():
            ap.print_usage(sys.stderr)
            return 2
        if args.sha256 and len(args.sha256) != len(args.file):
            print("--sha256 个数必须与 --file 一一对应（或都不给）", file=sys.stderr)
            return 2
        repo, revision, out = args.repo, args.revision, args.out
        jobs = [(f, args.sha256[i] if i < len(args.sha256) else "", 0)
                for i, f in enumerate(args.file)]

    multi = len(jobs) > 1
    try:
        os.makedirs(out, exist_ok=True)
    except OSError as e:
        print("建输出目录失败 %s: %s" % (out, e), file=sys.stderr)
        return 1

    if args.dry_run:
        for filename, sha, size in jobs:
            print("%s -> %s  size=%d sha=%s" % (
                hf_resolve_url(repo, revision, filename),
                dest_for(out, filename, multi), size, (sha[:12] + "…") if sha else "(none)"))
        return 0

    ok, fail = 0, 0
    for filename, sha, size in jobs:
        url = hf_resolve_url(repo, revision, filename)
        dest = dest_for(out, filename, multi)
        if args.force:
            clear_done(dest)
        print("[nt-model-download.py] %s -> %s" % (url, dest))
        if not args.force and is_done(dest) and os.path.exists(dest):
            print("[nt-model-download.py] 跳过（.done 完整） %s" % filename)
            ok += 1
            continue
        try:
            download_one(url, dest, size)
        except Exception as e:  # noqa: BLE001 — 单文件失败记数，不中断整批
            print("[nt-model-download.py] 下载失败 %s: %s" % (filename, str(e)[:200]),
                  file=sys.stderr)
            fail += 1
            continue
        actual = os.path.getsize(dest) if os.path.exists(dest) else -1
        if size > 0 and not size_ok(actual, size):
            print("[nt-model-download.py] 尺寸不符 %s：本地 %d ≠ 上游 %d（截断/坏块，未写 .done）"
                  % (filename, actual, size), file=sys.stderr)
            fail += 1
            continue
        if verify_sha256(dest, sha):
            if sha.strip():
                print("[nt-model-download.py] 校验通过 %s (LFS oid 一致)" % filename)
            mark_done(dest)
            ok += 1
        else:
            print("[nt-model-download.py] 校验不符 %s：本地 SHA-256 ≠ 上游 LFS oid %s"
                  % (filename, sha), file=sys.stderr)
            fail += 1
    print("[nt-model-download.py] 成 %d / 败 %d，落点 %s" % (ok, fail, out))
    return 1 if fail else 0


if __name__ == "__main__":
    sys.exit(main())
