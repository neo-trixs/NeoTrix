#!/usr/bin/env python3
"""nt_verify_copy.py — 保目录层级的拷贝 + 逐个哈希校验（验收用）

用法:
  python3 plugins/scripts/ops/nt_verify_copy.py --worktree <路径> --file <仓库相对路径> \
      [--file <仓库相对路径> ...] [--from <仓库根>]
  python3 plugins/scripts/ops/nt_verify_copy.py --selftest

## 为什么需要这个工具

本窗实测踩到的坑：在验收 worktree 里用 `cp A B "$WT/src/"` 这种写法，
会把 `src/bin/neobot.rs` 拷成 `src/neobot.rs`（目录层级被吃掉）。
后果不是「拷贝失败」这种显式报错，而是**验收时编的是 HEAD 的旧文件**：
文件确实在、但内容是旧的 => 那一半等于没验。
而提交归属门只看**文件集**，看不到「这个文件的内容对不对」=> 抓不到。

所以拷贝本身必须**机器可证**：
  1. 目录层级按仓库相对路径**原样保留**（目标 = <worktree>/<同相对路径>）；
  2. 拷完**逐个校验**：目标存在 且 目标内容哈希 == 源内容哈希；
  3. 任一环节失败 => 退出码非 0 且**点名**是哪个文件。

## 额外输出：相对 HEAD 的差异摘要

每个文件额外给出「相对 HEAD 版本的行级差异（新增/删除行数）」，
用来一眼看出**这次带进去的到底是什么**（相对已提交状态到底改了多少）。
基线优先取 worktree 自己的 HEAD；worktree 不是 git 仓库时退到 --from 源仓的 HEAD。

## 契约（ADR-RUST-PYTHON-SEAM §3）

`nt_` 前缀 + `--selftest` + 退出码 0/1/2（0 全部落位且哈希一致 /
1 落位或校验失败 / 2 用法错）。只用标准库，零构建即可跑。

## 已知边界（如实声明，不假装覆盖）

- 只处理**普通文件**；符号链接按链接本身处理（跟随复制），子模块目录不展开。
- 只读文件内容做哈希，不做编译/测试判定；本工具只回答「带进去的东西对不对」。
- 差异摘要按行计数，非二进制文件才给行数；二进制文件给字节数。
"""
import argparse
import difflib
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile

EXIT_OK = 0
EXIT_FAIL = 1
EXIT_USAGE = 2

# 行级差异的上限：超过则只报字节数，避免把超大二进制读进内存
MAX_DIFF_BYTES = 8 * 1024 * 1024


# ── 基础工具 ──────────────────────────────────────────────────────

def sha256_file(path):
    """流式算文件 sha256。"""
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def read_bytes(path, limit=MAX_DIFF_BYTES):
    """读文件内容；超过 limit 返回 None（二进制/超大走字节口径）。"""
    try:
        if os.path.getsize(path) > limit:
            return None
        with open(path, "rb") as fh:
            return fh.read()
    except OSError:
        return None


def git_toplevel(path):
    """path 所在的 git 仓库根；不是仓库则返回 None。"""
    try:
        r = subprocess.run(
            ["git", "-C", path, "rev-parse", "--show-toplevel"],
            capture_output=True, text=True, timeout=30,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    return r.stdout.strip() if r.returncode == 0 and r.stdout.strip() else None


def git_head_bytes(repo, rel):
    """取 HEAD 里某路径的原始字节；不在 HEAD 则返回 None。"""
    try:
        r = subprocess.run(
            ["git", "-C", repo, "show", "HEAD:" + rel],
            capture_output=True, timeout=30,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    return r.stdout if r.returncode == 0 else None


def git_head_sha(repo):
    """HEAD 短 sha，仅用于报告里标注基线。"""
    try:
        r = subprocess.run(
            ["git", "-C", repo, "rev-parse", "--short", "HEAD"],
            capture_output=True, text=True, timeout=30,
        )
    except (OSError, subprocess.SubprocessError):
        return "?"
    return r.stdout.strip() if r.returncode == 0 and r.stdout.strip() else "?"


def git_numstat(old_bytes, new_bytes):
    """用 git 自己的 diff 引擎算 (新增行数, 删除行数)。

    为什么不用 difflib 直接算：git 用 Myers 算法，difflib 的
    SequenceMatcher 对齐方式不同 => 同一个文件算出的增删行数与
    `git diff --numstat` 不一致（实测 120 个文件里 13 个对不上）。
    差异摘要的价值在于「和 git 看到的对得上」，所以优先借用 git 引擎：
    `git diff --no-index --numstat` 不需要仓库上下文，能直接比两个文件。

    git 不可用时返回 None，交给 difflib 兜底。
    """
    tmpdir = tempfile.mkdtemp(prefix="nt_verify_copy_numstat_")
    try:
        old_path = os.path.join(tmpdir, "old")
        new_path = os.path.join(tmpdir, "new")
        with open(old_path, "wb") as fh:
            fh.write(old_bytes)
        with open(new_path, "wb") as fh:
            fh.write(new_bytes)
        try:
            r = subprocess.run(
                ["git", "diff", "--no-index", "--numstat", old_path, new_path],
                capture_output=True, text=True, timeout=60,
            )
        except (OSError, subprocess.SubprocessError):
            return None
        # 有差异时 git diff --no-index 的退出码是 1（不是失败）
        if r.returncode not in (0, 1):
            return None
        out = r.stdout.strip()
        if not out:
            # 两文件完全相同 => git 不输出任何 numstat 行（rc=0）=> 差异为 0/0
            if r.returncode == 0:
                return (0, 0)
            return None
        parts = out.split("\n")[0].split("\t")
        if len(parts) < 2 or not parts[0].isdigit() or not parts[1].isdigit():
            return None  # 二进制文件（git 输出 "-\t-"）
        return int(parts[0]), int(parts[1])
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)


def line_delta(old_bytes, new_bytes):
    """两段文本的行级差异 (新增行数, 删除行数)。

    口径与 git diff --numstat 一致：replace 计「删旧 + 加新」，
    insert 只加，delete 只删。

    注意必须用 splitlines(keepends=True)：末尾换行符本身是差异的一部分。
    git 会把「文件末尾有无换行」算成一行改动，而不带 keepends 的 splitlines
    会把 "x" 与 "x\\n" 当成同一行 => 少报一行（实测与 git --numstat 差 1）。

    这是 git 不可用时的兜底路径；正常走 git_numstat（git 自己的引擎）。
    """
    old_lines = old_bytes.decode("utf-8", "replace").splitlines(keepends=True)
    new_lines = new_bytes.decode("utf-8", "replace").splitlines(keepends=True)
    matcher = difflib.SequenceMatcher(a=old_lines, b=new_lines, autojunk=False)
    added = deleted = 0
    for tag, i1, i2, j1, j2 in matcher.get_opcodes():
        if tag == "equal":
            continue
        if tag in ("replace", "delete"):
            deleted += i2 - i1
        if tag in ("replace", "insert"):
            added += j2 - j1
    return added, deleted


def is_binary(data):
    return b"\x00" in data


# ── 拷贝与校验 ────────────────────────────────────────────────────

def copy_preserving_hierarchy(src, dst):
    """把 src 拷到 dst（dst 的父目录自动创建，含中间层）。

    返回 (ok, err)。失败时把半成品清掉，不留脏目标。
    """
    tmp = dst + ".nt_verify_copy.tmp"
    try:
        parent = os.path.dirname(dst)
        if parent:
            os.makedirs(parent, exist_ok=True)
        shutil.copy2(src, tmp)
        os.replace(tmp, dst)
        # mtime 置成当前时间：验收 worktree 里 cargo 按 mtime 判新鲜度，
        # 沿用源文件的旧 mtime 会让增量编译认为「没变」=> 又是验旧文件。
        os.utime(dst, None)
        return True, ""
    except OSError as e:
        try:
            os.remove(tmp)
        except OSError:
            pass
        msg = e.strerror if e.strerror else str(e)
        return False, "%s（%s）" % (msg, getattr(e, "filename", "") or dst)


def verify_pair(src, dst):
    """校验目标存在且内容哈希等于源。

    返回 (ok, detail)。detail 含 exists / src_hash / dst_hash / reason。
    """
    detail = {"exists": False, "src_hash": None, "dst_hash": None, "reason": ""}
    if not os.path.isfile(dst):
        detail["reason"] = "目标不存在或不是普通文件"
        return False, detail
    detail["exists"] = True
    try:
        detail["src_hash"] = sha256_file(src)
        detail["dst_hash"] = sha256_file(dst)
    except OSError as e:
        detail["reason"] = "读取失败: %s" % (e.strerror or str(e))
        return False, detail
    if detail["src_hash"] != detail["dst_hash"]:
        detail["reason"] = "哈希不一致（目标可能被截断或被覆盖）"
        return False, detail
    return True, detail


def pick_baseline(worktree, from_root, rel):
    """选差异摘要的基线。

    优先 worktree 自己的 HEAD（真验收场景：worktree 是本仓的 git worktree，
    且可能停在另一个分支上 => 该 worktree 的 HEAD 才是「验收前的样子」）；
    worktree 不是 git 仓库时退到 --from 源仓的 HEAD。

    返回 (base_bytes 或 None, 基线描述)。
    """
    wt_repo = git_toplevel(worktree)
    if wt_repo:
        data = git_head_bytes(wt_repo, rel)
        if data is not None:
            # worktree 就落在源仓里 => 其实是同一个 HEAD，标签要说准
            same_repo = os.path.realpath(wt_repo) == os.path.realpath(from_root)
            label = "源仓 HEAD" if same_repo else "worktree HEAD"
            return data, "%s %s" % (label, git_head_sha(wt_repo))
    data = git_head_bytes(from_root, rel)
    if data is not None:
        return data, "源仓 HEAD %s" % git_head_sha(from_root)
    return None, "无基线"


def process_one(from_root, worktree, rel):
    """处理一个文件：拷贝 + 校验 + 差异摘要。

    返回结果 dict：ok / rel / src / dst / detail / baseline / diff 描述 / error。
    """
    src = os.path.join(from_root, rel)
    dst = os.path.join(worktree, rel)
    result = {
        "ok": False, "rel": rel, "src": src, "dst": dst,
        "detail": {}, "baseline": "", "diff": "", "error": "",
        "added": None, "deleted": None,
    }
    if not os.path.isfile(src):
        result["error"] = "源文件不存在或不是普通文件: %s" % src
        return result
    ok, err = copy_preserving_hierarchy(src, dst)
    if not ok:
        result["error"] = "目标写入失败: %s: %s" % (dst, err)
        return result
    ok, detail = verify_pair(src, dst)
    result["detail"] = detail
    if not ok:
        result["error"] = "校验失败: %s: %s" % (rel, detail["reason"])
        return result

    base, base_desc = pick_baseline(worktree, from_root, rel)
    result["baseline"] = base_desc
    new_bytes = read_bytes(dst)
    if base is None:
        # HEAD 里没这个路径（新增文件）=> 全部行算新增
        if new_bytes is None:
            result["diff"] = "基线缺失且文件过大，只报字节数"
        else:
            n = len(new_bytes.decode("utf-8", "replace").splitlines())
            result["added"], result["deleted"] = n, 0
            result["diff"] = "+%d -%d（HEAD 无此路径，新文件）" % (n, 0)
    elif new_bytes is None:
        result["diff"] = "内容过大或二进制，只报字节数"
    elif is_binary(base) or is_binary(new_bytes):
        result["diff"] = "二进制文件，字节数 %d -> %d（行级不适用）" % (
            len(base), len(new_bytes))
    else:
        delta = git_numstat(base, new_bytes)
        if delta is None:
            # git 不可用或结果不可解析 => 退到 difflib 兜底（口径可能与 git 略有差）
            added, deleted = line_delta(base, new_bytes)
            result["diff"] = "+%d -%d（difflib 兜底口径）" % (added, deleted)
        else:
            added, deleted = delta
            result["diff"] = "+%d -%d" % (added, deleted)
        result["added"], result["deleted"] = added, deleted
    result["ok"] = True
    return result


def report(result):
    """把单个文件的结果打印出来（点名到相对路径）。"""
    print("文件: %s" % result["rel"])
    print("  落位: %s -> %s" % (result["src"], result["dst"]))
    if not result["ok"]:
        print("  错误: %s" % result["error"])
        return
    detail = result["detail"]
    print("  哈希: 源 %s  目标 %s  一致"
          % (detail["src_hash"][:16], detail["dst_hash"][:16]))
    # 机器可解析的一行：新增/删除行数（不可算时给 NA）
    print("  差异(基线 %s): %s" % (result["baseline"], result["diff"]))
    print("  行级: 新增 %s 删除 %s"
          % (result["added"] if result["added"] is not None else "NA",
             result["deleted"] if result["deleted"] is not None else "NA"))


# ── 命令行 ────────────────────────────────────────────────────────

def default_from_root():
    """默认源仓根：当前目录所在 git 仓库；不在仓库里则退到本脚本所在仓库。"""
    cwd_repo = git_toplevel(os.getcwd())
    if cwd_repo:
        return cwd_repo
    here = os.path.dirname(os.path.abspath(__file__))
    return os.path.dirname(os.path.dirname(os.path.dirname(here)))


def validate_rel(rel):
    """仓库相对路径校验：非空、非绝对、不含 .. 越界。返回 (ok, 原因)。"""
    if not rel or not rel.strip():
        return False, "路径为空"
    if os.path.isabs(rel):
        return False, "路径必须是仓库相对路径，不能是绝对路径: %s" % rel
    parts = rel.replace("\\", "/").split("/")
    if ".." in parts:
        return False, "路径不得含 .. 越界: %s" % rel
    return True, ""


def build_parser():
    ap = argparse.ArgumentParser(
        prog="nt_verify_copy.py",
        description="保目录层级地把仓库文件拷进 worktree，并逐个做哈希校验",
        epilog=(
            "退出码: 0=全部落位且哈希一致  1=落位或校验失败  2=用法错\n"
            "示例: nt_verify_copy.py --worktree /path/to/wt "
            "--file crates/neotrix-neobot/src/nt_tool_exec.rs"
        ),
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    ap.add_argument("--worktree", help="目标 worktree 根目录（不存在则创建）")
    ap.add_argument(
        "--file", action="append", default=[], metavar="REL",
        help="仓库相对路径，可重复给多个",
    )
    ap.add_argument(
        "--from", dest="from_root", default=None, metavar="DIR",
        help="源仓库根（默认当前仓库）",
    )
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检")
    return ap


def run_copy(from_root, worktree, rels):
    """主流程：逐个拷贝 + 校验 + 打印。返回 (rc, 失败文件列表)。"""
    print("[nt_verify_copy] 源仓根   = %s" % from_root)
    print("[nt_verify_copy] worktree = %s" % worktree)
    print("[nt_verify_copy] 文件数   = %d" % len(rels))
    try:
        os.makedirs(worktree, exist_ok=True)
    except OSError as e:
        print("错误: worktree 根目录不可创建: %s: %s"
              % (worktree, e.strerror or str(e)))
        return EXIT_FAIL, ["<worktree>"]
    landed = 0
    failed = []
    for rel in rels:
        result = process_one(from_root, worktree, rel)
        report(result)
        if result["ok"]:
            landed += 1
        else:
            failed.append(rel)
    print("汇总: 共 %d 个文件，落位并校验通过 %d，失败 %d"
          % (len(rels), landed, len(failed)))
    if failed:
        print("失败清单: %s" % ", ".join(failed))
        return EXIT_FAIL, failed
    return EXIT_OK, failed


def main(argv=None):
    ap = build_parser()
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    if not args.worktree:
        ap.error("必须给 --worktree")
    if not args.file:
        ap.error("必须给至少一个 --file")

    for rel in args.file:
        ok, why = validate_rel(rel)
        if not ok:
            ap.error(why)

    from_root = args.from_root or default_from_root()
    if not os.path.isdir(from_root):
        ap.error("--from 指向的目录不存在: %s" % from_root)

    rc, _failed = run_copy(from_root, os.path.abspath(args.worktree), args.file)
    return rc


# ── 自检（合成夹具，证明本工具会红）──────────────────────────────

def _write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def _check(label, ok, detail=""):
    """打印一条自检结论并返回是否通过。"""
    print("[%s] %s%s" % ("PASS" if ok else "FAIL", label,
                         (" — " + detail) if detail else ""))
    return ok


def _hashes_match(detail):
    """两个哈希是否**都取到了**且相等。

    不能只写 detail["src_hash"] == detail["dst_hash"]：
    两边都没取到时 None == None 成立 => 哈希根本没算出来也会判「一致」。
    所以必须额外要求非空。
    """
    src_h = detail.get("src_hash")
    dst_h = detail.get("dst_hash")
    return bool(src_h) and bool(dst_h) and src_h == dst_h


def selftest():
    """合成夹具六态自证。

    活态1: 拷 src/bin/x.rs => 目标必须在 src/bin/ 下（不是 src/），哈希一致
    活态2: 拷多个文件（含嵌套路径）=> 全部落位
    死态1: 目标内容被改坏（模拟拷贝失败/被截断）=> 哈希校验必须判红
    死态1b: 源内容被改坏 => 哈希校验同样必须判红
    死态2: 目标目录不可写（chmod 500）=> 必须报错退出，不能静默跳过
    死态3: 源文件不存在 => 必须报错并点名该路径，不能静默跳过
    """
    print("=== nt_verify_copy SELFTEST ===")
    results = []
    tmp = tempfile.mkdtemp(prefix="nt_verify_copy_selftest_")
    try:
        repo = os.path.join(tmp, "repo")
        wt = os.path.join(tmp, "wt")
        # 造一棵像仓库的目录树（普通目录，不需要 git worktree）
        _write(os.path.join(repo, "src", "bin", "x.rs"), "fn main() {}\n// x\n")
        _write(os.path.join(repo, "src", "lib.rs"), "pub fn lib() {}\n")
        _write(os.path.join(repo, "crates", "demo", "src", "deep.rs"), "// deep\n")

        # 活态1: 单文件，目录层级必须原样保留
        r = process_one(repo, wt, "src/bin/x.rs")
        expected = os.path.join(wt, "src", "bin", "x.rs")
        flattened = os.path.join(wt, "src", "x.rs")
        same_hash = _hashes_match(r["detail"])
        results.append(_check(
            "活态1 单文件层级保留",
            r["ok"] and os.path.isfile(expected) and not os.path.exists(flattened)
            and same_hash,
            "期望 %s，实际存在=%s，扁平落点存在=%s，哈希一致=%s"
            % (expected, os.path.isfile(expected), os.path.exists(flattened),
               same_hash)))

        # 活态2: 多个文件（含嵌套路径），全部落位
        rels = ["src/lib.rs", "crates/demo/src/deep.rs", "src/bin/x.rs"]
        per_rel = []
        for rel in rels:
            rr = process_one(repo, wt, rel)
            landed = os.path.isfile(os.path.join(wt, rel))
            same = _hashes_match(rr["detail"])
            per_rel.append((rel, landed, same, rr["ok"]))
        results.append(_check(
            "活态2 多文件（含嵌套）全部落位",
            all(landed and same and ok for _r, landed, same, ok in per_rel),
            "逐个: %s" % ", ".join(
                "%s(落位=%s,哈希一致=%s,结论=%s)" % (rel, landed, same, ok)
                for rel, landed, same, ok in per_rel)))

        # 死态1: 目标被截断/改坏 => 哈希校验必须判红
        src1 = os.path.join(repo, "src", "bin", "x.rs")
        dst1 = os.path.join(wt, "src", "bin", "x.rs")
        if not os.path.isfile(dst1):
            # 前一步没落位（层级被吃掉等）=> 直接判红，不往下走（避免误报成别的原因）
            results.append(_check(
                "死态1 截断目标必须判红", False,
                "前置失败：目标本就不存在 %s" % dst1))
        else:
            with open(dst1, "w", encoding="utf-8") as fh:
                fh.write("fn main() {}\n")  # 截断：少了最后一行
            ok_trunc, det_trunc = verify_pair(src1, dst1)
            # 判红还不够：两个哈希必须**都取到且不相等**
            #（否则「哈希没算出来」会被当成「一致」蒙混过关）
            two_hashes = bool(det_trunc["src_hash"]) and bool(det_trunc["dst_hash"])
            differ = two_hashes and det_trunc["src_hash"] != det_trunc["dst_hash"]
            results.append(_check(
                "死态1 截断目标必须判红",
                (not ok_trunc) and differ,
                "源哈希 %s，目标哈希 %s，两哈希都取到=%s，不相等=%s，结论=%s"
                % ((det_trunc["src_hash"] or "-")[:16],
                   (det_trunc["dst_hash"] or "-")[:16], two_hashes, differ,
                   det_trunc["reason"])))
        # 源侧被改坏同样必须判红
        src2 = os.path.join(tmp, "src2.rs")
        dst2 = os.path.join(tmp, "dst2.rs")
        _write(src2, "aaa\n")
        _write(dst2, "aaa\n")
        ok_src, det_src = verify_pair(src2, dst2)
        with open(src2, "w", encoding="utf-8") as fh:
            fh.write("bbb\n")  # 源被改坏
        ok_src2, det_src2 = verify_pair(src2, dst2)
        results.append(_check(
            "死态1b 源被改坏必须判红",
            ok_src and not ok_src2 and _hashes_match(det_src),
            "改坏前一致=%s（哈希取到=%s），改坏后一致=%s，原因=%s"
            % (ok_src, _hashes_match(det_src), ok_src2, det_src2["reason"])))

        # 死态2: 目标目录不可写 => 必须报错，不能静默跳过
        locked = os.path.join(tmp, "locked")
        os.makedirs(locked, exist_ok=True)
        mode = 0o500
        os.chmod(locked, mode)
        mechanism = "chmod 500"
        probe_ok = True
        try:
            with open(os.path.join(locked, ".probe"), "w") as fh:
                fh.write("x")
            probe_ok = False
            os.remove(os.path.join(locked, ".probe"))
        except OSError:
            probe_ok = False
        if probe_ok:
            # 当前身份能绕过权限位（root）=> 换一种同样能触发写失败的机制
            os.chmod(locked, 0o700)
            shutil.rmtree(locked)
            os.makedirs(os.path.join(locked, "src"), exist_ok=True)
            _write(os.path.join(locked, "src", "bin"), "占位：src/bin 是普通文件\n")
            mechanism = "父路径被普通文件占据（当前身份可绕过权限位）"
        r2 = process_one(repo, locked, "src/bin/x.rs")
        # 端到端：同样的失败必须让命令行退出码非 0，且报告点名
        cli = subprocess.run(
            [sys.executable, os.path.abspath(__file__),
             "--worktree", locked, "--file", "src/bin/x.rs", "--from", repo],
            capture_output=True, text=True, timeout=120,
        )
        cli_out = cli.stdout + cli.stderr
        # 判据要能区分「拷贝步骤自己报了写失败」和「下游校验碰巧也失败了」：
        # 只断言「失败」的话，把拷贝错误吞掉（静默跳过）也能蒙混过关。
        copy_reported = "写入失败" in (r2["error"] or "") and "写入失败" in cli_out
        results.append(_check(
            "死态2 目标不可写必须报错退出",
            (not r2["ok"]) and cli.returncode != 0
            and "src/bin/x.rs" in cli_out and copy_reported,
            "机制=%s，单文件结论=%s，命令行 rc=%d，报错含文件名=%s，"
            "拷贝步骤自身报了写失败=%s"
            % (mechanism, r2["error"] or "无", cli.returncode,
               "src/bin/x.rs" in cli_out, copy_reported)))
        os.chmod(locked, 0o700)

        # 死态3: 源文件不存在 => 必须报错并点名该路径，不得静默跳过
        missing_rel = "no/such/file.rs"
        r3 = process_one(repo, wt, missing_rel)
        cli3 = subprocess.run(
            [sys.executable, os.path.abspath(__file__),
             "--worktree", wt, "--file", missing_rel, "--from", repo],
            capture_output=True, text=True, timeout=120,
        )
        cli3_out = cli3.stdout + cli3.stderr
        # 判据分两层：单文件层必须点名相对路径；命令行层必须 rc 非 0 且点名。
        # 只断言「失败」的话，把源缺失当成「跳过」也能蒙混过关。
        named_single = missing_rel in (r3["error"] or "")
        named_cli = missing_rel in cli3_out
        results.append(_check(
            "死态3 源文件不存在必须报错点名",
            (not r3["ok"]) and named_single
            and cli3.returncode != 0 and named_cli,
            "单文件结论=%s，点名相对路径=%s；命令行 rc=%d，点名=%s"
            % (r3["error"] or "无", named_single, cli3.returncode, named_cli)))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    passed = sum(1 for r in results if r)
    print("自检小结: %d/%d 通过" % (passed, len(results)))
    return EXIT_OK if passed == len(results) else EXIT_FAIL


if __name__ == "__main__":
    sys.exit(main())
