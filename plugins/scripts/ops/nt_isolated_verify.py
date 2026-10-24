#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""nt_isolated_verify.py — 隔离验证器：在「干净检出 + 只放我声明的路径」的隔离树里跑命令，产出机器可读裁决。

## 要解决的病

共享工作树里多个窗口并行改同一批文件 ⇒ 在工作树里跑门/跑测试，失败可能来自
**别人在途的 WIP**，结论不可归因。本仓此前的标准做法是手工三步：

    git archive HEAD | tar -x -C <tmp>     # 造干净树
    # 只把我声明的路径的 diff 打进去
    cd <tmp> && <跑门 / 跑测试>

本窗一轮里手工搭了 5 次这样的树，每搭一次都是一段易错的 shell。
⇒ 把三步脚本化，并把结论变成机器可读 JSON。

## 契约（照 ADR-RUST-PYTHON-SEAM：nt_ 前缀 + --selftest + 退出码 0/1/2）

- 只用标准库。**不跑 cargo 逻辑判断** —— 只负责「造树 → 打补丁 → 跑给定命令 → 汇总裁决」。
- **只读 git**（git archive / git diff / git rev-parse / git ls-files）：不改工作树、
  不 git add、不提交、不删 worktree。
- 退出码：0 通过 / 1 违例（--strict 下命令失败）/ 2 **判据无法判定**。
  读不到真源、目录空、声明集为空、补丁打不上 ⇒ 宁可 rc=2 也不许假绿。
- stdout **只有 JSON**（所有人读的信息都进 JSON，不在 stdout 混散文）；告警走 stderr。

## 隔离边界（本工具保证什么）

1. 隔离树 = `git archive <commit>` 解出来的快照（不含 .git，不含未跟踪文件）。
2. 树里相对基线的差异**只允许**出现在声明集路径上：
   - 补丁路径必须落在声明集内（否则 rc=2）；
   - 打完后重新扫描整棵树，出现在声明集之外的变化同样 rc=2。
3. 命令在树内执行，CARGO_TARGET_DIR 指向临时目录 ⇒ 不污染共享 target/。

## 已知边界（如实声明，不假装覆盖）

- 隔离树**不是 git 仓库**（无 .git）⇒ 依赖 git 上下文的门（git ls-files 等）在树内会失败。
  本工具刻意不建 git worktree（那会写仓库的 .git/worktrees，与「只读 git」冲突）。
- 二进制文件：已跟踪的走 git 的 binary patch（--binary）；**未跟踪的二进制新文件**走直拷
  （不进 patch 文本），直拷路径同样受声明集约束。
- 符号链接：按链接目标记入树清单；链接变化会被检出。
- submodule：git archive 只导出 gitlink（空目录）⇒ 树内没有 submodule 内容。
- rename：git diff 可能呈现为「删除 + 新增」⇒ 新旧两个路径都必须落在声明集内。
- Windows：假定有 git / tar / bash；路径一律用 POSIX 分隔符。
- 补丁里出现 `..` 路径成分 ⇒ 判越界（rc=2）。

## 用法

    python3 plugins/scripts/ops/nt_isolated_verify.py \\
        --declared /tmp/paths.txt --from-worktree --run "bash plugins/scripts/check-x.sh" --strict

    python3 plugins/scripts/ops/nt_isolated_verify.py --selftest
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

SCHEMA = "nt_isolated_verify/1"
EXIT_PASS = 0
EXIT_VIOLATION = 1
EXIT_INDETERMINATE = 2
DEFAULT_TAIL = 40
KIND_ALIVE = "活态"
KIND_DEAD = "死态"


class Indeterminate(Exception):
    """判据无法判定 ⇒ 退出码 2（真源读不到 / 声明集为空 / 补丁打不上 / 隔离被破坏）。"""


def warn(message: str) -> None:
    """告警一律走 stderr —— stdout 只允许有 JSON。"""
    sys.stderr.write(message.rstrip("\n") + "\n")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


# ── 声明集 ────────────────────────────────────────────────────────

def parse_declared(path: Path) -> List[str]:
    """读声明集文件：每行一个路径；容许空行与整行 # 注释。

    注意：行内注释**不**支持（路径本身可能含 #）。返回去重且保持原序的相对路径。
    """
    if not path.is_file():
        raise Indeterminate("声明集文件不存在或不是普通文件: %s" % path)
    try:
        raw = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise Indeterminate("声明集文件读不了: %s (%s)" % (path, exc))
    out: List[str] = []
    for lineno, line in enumerate(raw.splitlines(), 1):
        text = line.strip()
        if not text or text.startswith("#"):
            continue
        if text.startswith("/"):
            raise Indeterminate(
                "声明集第 %d 行是绝对路径: %s（必须是相对仓库根的路径）" % (lineno, text))
        parts = [p for p in text.split("/") if p not in ("", ".")]
        if any(p == ".." for p in parts):
            raise Indeterminate("声明集第 %d 行越出仓库根: %s" % (lineno, text))
        norm = "/".join(parts)
        if not norm:
            continue
        if norm not in out:
            out.append(norm)
    return out


def declared_dirs(repo: Path, declared: Sequence[str], tree: Optional[Path]) -> List[str]:
    """声明集里哪些是目录（目录声明覆盖其下所有文件）。"""
    dirs: List[str] = []
    for rel in declared:
        if (repo / rel).is_dir() or (tree is not None and (tree / rel).is_dir()):
            dirs.append(rel)
    return dirs


# ── git 只读封装 ───────────────────────────────────────────────────

def run_git(repo: Path, args: Sequence[str], env: Optional[Dict[str, str]] = None) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", *args], cwd=str(repo), capture_output=True, text=True,
        errors="replace", env=env or os.environ.copy())


def resolve_commit(repo: Path, rev: str) -> str:
    proc = run_git(repo, ["rev-parse", "--verify", "%s^{commit}" % rev])
    if proc.returncode != 0:
        raise Indeterminate("提交 %s 解析不了: %s" % (rev, (proc.stderr or "").strip()))
    sha = proc.stdout.strip()
    if not sha:
        raise Indeterminate("提交 %s 解析不出 sha" % rev)
    return sha


def path_exists_in_commit(repo: Path, sha: str, rel: str) -> bool:
    return run_git(repo, ["cat-file", "-e", "%s:%s" % (sha, rel)]).returncode == 0


def is_tracked(repo: Path, rel: str) -> bool:
    return run_git(repo, ["ls-files", "--error-unmatch", "--", rel]).returncode == 0


# ── 隔离树 ────────────────────────────────────────────────────────

def build_tree(repo: Path, sha: str, tree: Path, tmpbase: Path) -> None:
    """造隔离树：git archive <sha> 解到 tree 目录（只读 git，不改工作树）。"""
    env = os.environ.copy()
    # 禁止 git 向上找仓库：树必须被当成独立快照（否则 git apply 会去动真仓库的索引）。
    env["GIT_CEILING_DIRECTORIES"] = str(tmpbase)
    archive = tmpbase / "snapshot.tar"
    with open(archive, "wb") as fh:
        proc = subprocess.run(["git", "archive", "--format=tar", sha], cwd=str(repo),
                              stdout=fh, stderr=subprocess.PIPE, env=env)
    if proc.returncode != 0:
        raise Indeterminate("git archive 失败(rc=%s): %s"
                            % (proc.returncode, (proc.stderr or b"").decode("utf-8", "replace").strip()))
    with open(archive, "rb") as fh:
        untar = subprocess.run(["tar", "-x", "-C", str(tree)], stdin=fh,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    if untar.returncode != 0:
        raise Indeterminate("解包失败(rc=%s): %s"
                            % (untar.returncode, untar.stderr.decode("utf-8", "replace").strip()))
    if not any(tree.iterdir()):
        raise Indeterminate("隔离树是空的（解包后没有任何条目）")


def file_digest(path: Path) -> str:
    digest = hashlib.sha1()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def tree_manifest(root: Path) -> Dict[str, str]:
    """整棵树的清单：相对路径 -> 内容指纹（文件 sha1 / 符号链接目标）。"""
    out: Dict[str, str] = {}
    stack = [root]
    while stack:
        current = stack.pop()
        try:
            entries = list(os.scandir(current))
        except OSError:
            continue
        for entry in entries:
            path = Path(entry.path)
            rel = path.relative_to(root).as_posix()
            if entry.is_symlink():
                try:
                    out[rel] = "l:" + os.readlink(path)
                except OSError:
                    out[rel] = "l:unreadable"
            elif entry.is_dir(follow_symlinks=False):
                stack.append(path)
            elif entry.is_file(follow_symlinks=False):
                out[rel] = "f:" + file_digest(path)
            else:
                out[rel] = "o:other"
    return out


def manifest_diff(before: Dict[str, str], after: Dict[str, str]) -> List[str]:
    changed = set()
    for key in set(before) | set(after):
        if before.get(key) != after.get(key):
            changed.add(key)
    return sorted(changed)


# ── 命令输出解析：提取真正被编译的 crate ─────────────────────────────────

_RE_CHECKING = re.compile(r"\bChecking\s+([A-Za-z0-9_.\-]+)")
_RE_COMPILING = re.compile(r"\bCompiling\s+([A-Za-z0-9_.\-]+)")


def _extract_compiled_targets(records: List[Dict[str, Any]]) -> List[str]:
    """从命令运行输出里提取 cargo 实际编译过的 crate 名。

    cargo 输出形如：
      Checking nt_foo v0.1.0 (/path/to/nt_foo)
      Compiling nt_bar v0.2.0
    只统计出现在「正在编译/检查」语句里的 crate；`Finished` 不计入
    （它只表示本轮完成，不代表本次构建了这个 crate）。

    返回去重后的 crate 名列表。调用方拿到这个列表，即可自证
    「rc=0 不是因为所有目标都被缓存跳过了」。
    """
    found: set[str] = set()
    for rec in records:
        output = rec.get("output", "") or ""
        for m in _RE_CHECKING.finditer(output):
            found.add(m.group(1))
        for m in _RE_COMPILING.finditer(output):
            found.add(m.group(1))
    return sorted(found)


# ── 补丁路径解析与边界判定 ─────────────────────────────────────────

RE_DIFF_GIT = re.compile(r"^diff --git (.+)$")


def strip_diff_prefix(raw: str) -> str:
    text = raw.strip()
    if len(text) >= 2 and text.startswith('"') and text.endswith('"'):
        text = text[1:-1]
    if text in ("/dev/null",):
        return ""
    for prefix in ("a/", "b/"):
        if text.startswith(prefix):
            text = text[len(prefix):]
            break
    while text.startswith("./"):
        text = text[2:]
    return text


def patch_paths(patch_text: str) -> List[str]:
    """抽出补丁触及的路径。

    只认文件头（diff --git 行，以及不在 hunk 里的 --- / +++ 行）⇒ 补丁正文里
    恰好长得像文件头的内容行（删掉的 "-- foo" 会显示成 "--- foo"）不会被误判。
    """
    found: List[str] = []

    def add(candidate: str) -> None:
        if candidate and candidate not in found:
            found.append(candidate)

    in_hunk = False
    for line in patch_text.splitlines():
        if line.startswith("diff --git "):
            in_hunk = False
            rest = line[len("diff --git "):]
            cut = rest.find(" b/")
            if cut > 0:
                add(strip_diff_prefix(rest[:cut]))
                add(strip_diff_prefix(rest[cut + 1:]))
            else:
                add(strip_diff_prefix(rest))
        elif line.startswith("@@"):
            in_hunk = True
        elif not in_hunk and (line.startswith("--- ") or line.startswith("+++ ")):
            add(strip_diff_prefix(line[4:]))
    return found


def paths_within_declared(paths: Sequence[str], declared: Sequence[str],
                          dirs: Sequence[str]) -> Tuple[bool, List[str]]:
    """补丁路径是否全部落在声明集内。返回 (是否全部落在内, 越界路径列表)。

    这是本工具的隔离判据核心。变异测试的目标就在这里：把返回值改成恒真，
    则自证里的「补丁含声明集外路径」死态必须变红。
    """
    declared_set = set(declared)
    dir_set = set(dirs)
    offending: List[str] = []
    for path in paths:
        if path in declared_set:
            continue
        if any(path == d or path.startswith(d + "/") for d in dir_set):
            continue
        offending.append(path)
    return (not offending), offending


# ── 补丁来源：工作树 / 补丁文件 ───────────────────────────────────

def is_binary_file(path: Path) -> bool:
    try:
        with open(path, "rb") as fh:
            return b"\x00" in fh.read(8000)
    except OSError:
        return False


def collect_worktree_files(repo: Path, rel: str) -> List[str]:
    """声明项若是目录 ⇒ 展开成其下所有文件（工作树视角）。"""
    target = repo / rel
    if not target.is_dir():
        return [rel]
    out: List[str] = []
    for path in sorted(target.rglob("*")):
        if path.is_symlink() or path.is_file():
            out.append(path.relative_to(repo).as_posix())
    return out


def worktree_patch(repo: Path, base_sha: str, declared: Sequence[str]) -> Tuple[str, List[str]]:
    """从工作树取「声明集路径相对 base_sha」的差异。

    注意：逐个路径取 `git diff -- <path>`，**不**用整体 `git diff` 输出
    （整体输出会把他人的 WIP 一并带进隔离树）。
    返回 (补丁文本, 需要直拷的未跟踪二进制文件列表)。
    """
    chunks: List[str] = []
    direct_copies: List[str] = []
    for entry in declared:
        for rel in collect_worktree_files(repo, entry):
            if is_tracked(repo, rel):
                proc = run_git(repo, ["diff", "--binary", base_sha, "--", rel])
                if proc.returncode != 0:
                    raise Indeterminate("git diff 失败（路径 %s）: %s" % (rel, (proc.stderr or "").strip()))
                if proc.stdout:
                    chunks.append(proc.stdout)
                continue
            source = repo / rel
            if not source.exists():
                # 文件被从索引里删掉（staged rm）⇒ 工作树里没有它，但基线提交里有
                # ⇒ 用「基线提交 vs 工作树」的差异（删除补丁）表达这次删除。
                if path_exists_in_commit(repo, base_sha, rel):
                    proc = run_git(repo, ["diff", "--binary", base_sha, "--", rel])
                    if proc.returncode != 0:
                        raise Indeterminate("git diff 失败（路径 %s）: %s"
                                            % (rel, (proc.stderr or "").strip()))
                    if proc.stdout:
                        chunks.append(proc.stdout)
                    continue
                # 既不在提交里也不在工作树里 ⇒ 声明可疑（多半是打错路径）
                raise Indeterminate("声明的路径在工作树与提交里都不存在: %s" % rel)
            if is_binary_file(source):
                direct_copies.append(rel)
                continue
            proc = run_git(repo, ["diff", "--no-index", "--binary", "--", "/dev/null", rel])
            if proc.returncode not in (0, 1):
                raise Indeterminate("git diff --no-index 失败（路径 %s，rc=%s）: %s"
                                    % (rel, proc.returncode, (proc.stderr or "").strip()))
            if proc.stdout:
                chunks.append(proc.stdout)
    return "".join(chunks), direct_copies


def apply_patch(tree: Path, patch_text: str, tmpbase: Path) -> None:
    """把补丁打进隔离树。打不上 ⇒ rc=2（判据没生效，不是违例）。"""
    if not patch_text.strip():
        return
    patch_file = tmpbase / "inject.patch"
    patch_file.write_bytes(patch_text.encode("utf-8", "surrogateescape"))
    env = os.environ.copy()
    env["GIT_CEILING_DIRECTORIES"] = str(tmpbase)
    proc = subprocess.run(["git", "apply", "--whitespace=nowarn", "-p1", "--", str(patch_file)],
                          cwd=str(tree), capture_output=True, text=True,
                          errors="replace", env=env)
    if proc.returncode != 0:
        raise Indeterminate("补丁打不上（rc=%s）: %s"
                            % (proc.returncode, ((proc.stderr or "") + (proc.stdout or "")).strip()))


def copy_direct(tree: Path, repo: Path, rels: Sequence[str]) -> None:
    """未跟踪的二进制文件直拷进隔离树（路径已受声明集约束）。"""
    for rel in rels:
        source = repo / rel
        target = tree / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)


# ── 命令执行 ──────────────────────────────────────────────────────

def command_env(tmpbase: Path, target_dir: Path) -> Dict[str, str]:
    """继承调用方环境，但把 CARGO_TARGET_DIR 指向隔离临时目录。

    注意：隔离树里没有 .git ⇒ 用 GIT_CEILING_DIRECTORIES 切断向上查找，
    保证树内的 git 命令碰不到真仓库。
    """
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(target_dir)
    env["GIT_CEILING_DIRECTORIES"] = str(tmpbase)
    cargo_bin = os.path.join(os.path.expanduser("~"), ".cargo", "bin")
    if os.path.isdir(cargo_bin) and cargo_bin not in env.get("PATH", "").split(os.pathsep):
        env["PATH"] = cargo_bin + os.pathsep + env.get("PATH", "")
    return env


def run_commands(tree: Path, commands: Sequence[str], tail: int,
                 env: Dict[str, str], timeout: float) -> List[Dict[str, Any]]:
    records: List[Dict[str, Any]] = []
    for command in commands:
        started = time.monotonic()
        try:
            proc = subprocess.run(["bash", "-lc", command], cwd=str(tree), env=env,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  timeout=timeout if timeout and timeout > 0 else None)
            output = proc.stdout.decode("utf-8", "replace") if proc.stdout else ""
            rc = proc.returncode
        except subprocess.TimeoutExpired as exc:
            raw = exc.stdout or b""
            output = raw.decode("utf-8", "replace") if isinstance(raw, bytes) else raw
            rc = 124
        duration = round(time.monotonic() - started, 3)
        lines = output.splitlines()
        records.append({
            "cmd": command,
            "rc": rc,
            "duration_s": duration,
            "tail": "\n".join(lines[-tail:]) if tail and tail > 0 else "\n".join(lines),
            "tail_lines": len(lines[-tail:]) if tail and tail > 0 else len(lines),
        })
    return records


# ── 主流程 ────────────────────────────────────────────────────────

@dataclass
class Config:
    root: str = ""
    commit: str = "HEAD"
    declared: str = ""
    from_worktree: bool = False
    patch: str = ""
    baseline_only: bool = False
    run: List[str] = field(default_factory=list)
    tail: int = DEFAULT_TAIL
    timeout: float = 0.0
    keep: bool = False
    strict: bool = False


def detect_root(explicit: str) -> Path:
    if explicit:
        root = Path(explicit).expanduser()
        if not root.is_dir():
            raise Indeterminate("仓库根目录不存在: %s" % root)
        return root.resolve()
    proc = subprocess.run(["git", "rev-parse", "--show-toplevel"],
                          capture_output=True, text=True, errors="replace")
    if proc.returncode != 0:
        raise Indeterminate("当前目录不在 git 仓库里，且没给 --root")
    return Path(proc.stdout.strip()).resolve()


def run_tool(cfg: Config) -> Tuple[int, Dict[str, Any]]:
    """跑一次隔离验证。返回 (退出码, 裁决 JSON)。"""
    result: Dict[str, Any] = {
        "schema": SCHEMA,
        "commit": None,
        "commit_requested": cfg.commit,
        "declared_paths": [],
        "patch_source": None,
        "patch_paths": [],
        "applied_files": [],
        "commands": [],
        "verdict": "indeterminate",
        "rc": EXIT_INDETERMINATE,
        "strict": bool(cfg.strict),
        "reason": "",
        "tree": None,
        "generated_at": now_iso(),
    }
    tmpbase: Optional[Path] = None
    try:
        repo = detect_root(cfg.root)

        # 1) 声明集：没有它就没有「只放我声明的路径」的边界。
        if not cfg.declared:
            raise Indeterminate("没给 --declared：没有声明集就没有「只放我声明的路径」的边界")
        declared = parse_declared(Path(cfg.declared).expanduser())
        if not declared:
            raise Indeterminate("声明集解析后为空：没有「我声明的路径」")
        result["declared_paths"] = declared

        # 2) 至少一条命令。
        if not cfg.run:
            raise Indeterminate("没给 --run：至少要有一条命令才能产出裁决")

        # 3) 补丁来源：三选一（工作树 / 补丁文件 / 显式基线自检）。
        sources = [bool(cfg.from_worktree), bool(cfg.patch), bool(cfg.baseline_only)]
        if sum(1 for s in sources if s) != 1:
            raise Indeterminate("补丁来源必须三选一：--from-worktree / --patch / --baseline-only")

        # 4) 基线提交。
        sha = resolve_commit(repo, cfg.commit)
        result["commit"] = sha

        for rel in declared:
            if not (repo / rel).exists() and not path_exists_in_commit(repo, sha, rel):
                raise Indeterminate("声明的路径在工作树与提交里都不存在: %s" % rel)

        # 5) 造隔离树。
        tmpbase = Path(tempfile.mkdtemp(prefix="nt-iso-verify-"))
        tree = tmpbase / "tree"
        tree.mkdir()
        target_dir = tmpbase / ".target"
        target_dir.mkdir()
        build_tree(repo, sha, tree, tmpbase)

        before = tree_manifest(tree)

        # 6) 取补丁。
        direct_copies: List[str] = []
        if cfg.from_worktree:
            result["patch_source"] = "worktree"
            patch_text, direct_copies = worktree_patch(repo, sha, declared)
        elif cfg.patch:
            result["patch_source"] = "patch-file"
            patch_path = Path(cfg.patch).expanduser()
            if not patch_path.is_file():
                raise Indeterminate("补丁文件不存在或不是普通文件: %s" % patch_path)
            try:
                patch_text = patch_path.read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError) as exc:
                raise Indeterminate("补丁文件读不了: %s (%s)" % (patch_path, exc))
        else:
            result["patch_source"] = "baseline-only"
            patch_text = ""

        touched = patch_paths(patch_text)
        result["patch_paths"] = touched

        # 7) 补丁路径必须落在声明集内（隔离的第一道边界）。
        dirs = declared_dirs(repo, declared, tree)
        ok, offending = paths_within_declared(touched, declared, dirs)
        if not ok:
            raise Indeterminate("补丁触及声明集之外的路径（隔离被破坏）: %s" % ", ".join(offending))

        # 8) 打补丁。
        apply_patch(tree, patch_text, tmpbase)
        copy_direct(tree, repo, direct_copies)

        # 9) 第二道边界：整棵树重扫，声明集之外的变化同样判不可归因。
        after = tree_manifest(tree)
        changed = manifest_diff(before, after)
        result["applied_files"] = changed
        ok, offending = paths_within_declared(changed, declared, dirs)
        if not ok:
            raise Indeterminate("隔离树里出现声明集之外的变化（隔离被破坏）: %s" % ", ".join(offending))
        if cfg.keep:
            result["tree"] = str(tree)

        # 10) 跑命令。
        env = command_env(tmpbase, target_dir)
        result["commands"] = run_commands(tree, cfg.run, cfg.tail, env, cfg.timeout)

        # 闸1：跑完命令后再取一次树清单，与打补丁后的快照比对。
        # 运行途中若树被外部改过（比如他窗在 WIP 时把文件同步进隔离树），
        # cargo 指纹可能把「没编译」的目标当新鲜跳过 ⇒ 判定不可归因。
        after_cmd = tree_manifest(tree)
        changed_during_cmd = manifest_diff(after, after_cmd)
        result["tree_changed_during_command"] = changed_during_cmd
        if changed_during_cmd:
            raise Indeterminate(
                "隔离树在命令运行途中被改过 ⇒ 判定不可归因：%s"
                % ", ".join(sorted(changed_during_cmd))
            )

        # 闸2：从命令输出里提取真正被编译的 crate，供调用方自证「不是被跳过的绿」。
        compiled_targets = _extract_compiled_targets(result["commands"])
        result["compiled_targets"] = sorted(set(compiled_targets))

        failed = [c for c in result["commands"] if c["rc"] != 0]
        if failed:
            result["verdict"] = "fail"
            result["rc"] = EXIT_VIOLATION if cfg.strict else EXIT_PASS
        else:
            result["verdict"] = "pass"
            result["rc"] = EXIT_PASS
    except Indeterminate as exc:
        result["verdict"] = "indeterminate"
        result["rc"] = EXIT_INDETERMINATE
        result["reason"] = str(exc)
    finally:
        if tmpbase is not None:
            if cfg.keep:
                result["tree"] = result["tree"] or str(tmpbase)
            else:
                try:
                    shutil.rmtree(tmpbase)
                except OSError as exc:
                    # 清理失败只告警：清理结果不是判据结果，不许把 rc 变成 1。
                    warn("[nt_isolated_verify] 临时树清理失败（不影响裁决）: %s" % exc)
    return int(result["rc"]), result


def emit(result: Dict[str, Any], json_path: str) -> None:
    payload = json.dumps(result, ensure_ascii=False, indent=2, sort_keys=False)
    if json_path:
        path = Path(json_path).expanduser()
        try:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(payload + "\n", encoding="utf-8")
        except OSError as exc:
            # 落盘失败只告警：裁决本身没变，stdout 仍是同一份 JSON。
            warn("[nt_isolated_verify] 裁决 JSON 落盘失败（不影响 stdout 的同一份 JSON）: %s" % exc)
    sys.stdout.write(payload + "\n")


# ── 自证（合成夹具） ──────────────────────────────────────────────

def build_fixture(root: Path) -> None:
    """合成一个 git 仓库夹具：两次提交、两个文本文件。不写仓库、不跑 cargo、不联网。"""
    root.mkdir(parents=True, exist_ok=True)

    def git(*args: str) -> None:
        proc = subprocess.run(["git", *args], cwd=str(root), capture_output=True,
                              text=True, errors="replace")
        if proc.returncode != 0:
            raise RuntimeError("夹具 git %s 失败: %s" % (" ".join(args), proc.stderr))

    git("init", "-q", ".")
    git("config", "user.email", "iso-verify@example.invalid")
    git("config", "user.name", "iso-verify")
    git("config", "commit.gpgsign", "false")
    (root / "a.txt").write_text("one\ntwo\n", encoding="utf-8")
    (root / "b.txt").write_text("bee\n", encoding="utf-8")
    git("add", "-A")
    git("commit", "-qm", "base")
    (root / "a.txt").write_text("one\nTWO\n", encoding="utf-8")
    git("add", "-A")
    git("commit", "-qm", "second")


def _fixture(base: Path, name: str) -> Path:
    root = base / name
    build_fixture(root)
    return root


def _check_state(name: str, kind: str, expect_rc: int, cfg: Config,
                 extra: Optional[Dict[str, Tuple[Any, Any]]] = None) -> Dict[str, Any]:
    """跑一个自证态并核对期望。

    extra 的每个键是 (期望值, 取值函数) —— 取值函数从裁决 JSON 里取实际值。
    """
    rc, result = run_tool(cfg)
    checks: Dict[str, Any] = {}
    ok = rc == expect_rc
    checks["rc"] = "ok" if ok else "want %s got %s" % (expect_rc, rc)
    if extra:
        for key, (want, getter) in extra.items():
            got = getter(result)
            passed = want == got
            checks[key] = "ok" if passed else "want %r got %r" % (want, got)
            ok = ok and passed
    return {
        "name": name,
        "kind": kind,
        "expect_rc": expect_rc,
        "actual_rc": rc,
        "verdict": result.get("verdict"),
        "reason": result.get("reason", ""),
        "applied_files": result.get("applied_files", []),
        "checks": checks,
        "ok": ok,
    }


PATCH_CONFLICT = """diff --git a/a.txt b/a.txt
--- a/a.txt
+++ b/a.txt
@@ -1,2 +1,2 @@
 one
-two
+THREE
"""

PATCH_OUTSIDE = """diff --git a/b.txt b/b.txt
--- a/b.txt
+++ b/b.txt
@@ -1 +1 @@
-bee
+BUZZ
"""


def selftest_states(base: Path) -> List[Dict[str, Any]]:
    states: List[Dict[str, Any]] = []

    # 活态 1：声明集正确 + 补丁可打 + 命令过 ⇒ rc=0，树里只多出声明的那一个文件。
    repo = _fixture(base, "s01")
    (repo / "a.txt").write_text("one\nTWO-EDIT\n", encoding="utf-8")
    decl = base / "s01-declared.txt"
    decl.write_text("# 我声明的路径\na.txt\n", encoding="utf-8")
    cfg = Config(root=str(repo), declared=str(decl), from_worktree=True,
                 run=["true"], strict=True)
    states.append(_check_state("s01-worktree-patch-pass", KIND_ALIVE, EXIT_PASS, cfg, {
        "verdict": ("pass", lambda r: r.get("verdict")),
        "applied_files": (["a.txt"], lambda r: r.get("applied_files")),
    }))

    # 活态 2：advisory 模式下命令失败 ⇒ 进程 rc=0，但裁决里 verdict 必须是 fail。
    repo = _fixture(base, "s02")
    decl = base / "s02-declared.txt"
    decl.write_text("a.txt\n", encoding="utf-8")
    cfg = Config(root=str(repo), declared=str(decl), from_worktree=True,
                 run=["false"], strict=False)
    states.append(_check_state("s02-advisory-failure-reported", KIND_ALIVE, EXIT_PASS, cfg, {
        "verdict": ("fail", lambda r: r.get("verdict")),
    }))

    # 活态 3：两条命令都过 ⇒ 两条都进裁决。
    repo = _fixture(base, "s03")
    decl = base / "s03-declared.txt"
    decl.write_text("a.txt\n", encoding="utf-8")
    cfg = Config(root=str(repo), declared=str(decl), from_worktree=True,
                 run=["true", "echo second"], strict=True)
    states.append(_check_state("s03-two-commands-pass", KIND_ALIVE, EXIT_PASS, cfg, {
        "command_count": (2, lambda r: len(r.get("commands", []))),
    }))

    # 死态 4：补丁与基线冲突（打不上）⇒ rc=2。
    repo = _fixture(base, "s04")
    decl = base / "s04-declared.txt"
    decl.write_text("a.txt\n", encoding="utf-8")
    patch = base / "s04-conflict.patch"
    patch.write_text(PATCH_CONFLICT, encoding="utf-8")
    cfg = Config(root=str(repo), declared=str(decl), patch=str(patch),
                 run=["true"], strict=True)
    states.append(_check_state("s04-patch-conflict", KIND_DEAD, EXIT_INDETERMINATE, cfg))

    # 死态 5：声明集文件只有注释与空行 ⇒ 解析后为空 ⇒ rc=2。
    repo = _fixture(base, "s05")
    decl = base / "s05-declared.txt"
    decl.write_text("# 只有注释\n\n# 另一行注释\n", encoding="utf-8")
    cfg = Config(root=str(repo), declared=str(decl), from_worktree=True,
                 run=["true"], strict=True)
    states.append(_check_state("s05-declared-empty", KIND_DEAD, EXIT_INDETERMINATE, cfg))

    # 死态 6：没给 --declared ⇒ rc=2（不许「没声明就当全声明」）。
    repo = _fixture(base, "s06")
    cfg = Config(root=str(repo), declared="", from_worktree=True,
                 run=["true"], strict=True)
    states.append(_check_state("s06-no-declared", KIND_DEAD, EXIT_INDETERMINATE, cfg))

    # 死态 7：补丁触及声明集之外的路径 ⇒ rc=2（隔离被破坏）。
    repo = _fixture(base, "s07")
    decl = base / "s07-declared.txt"
    decl.write_text("a.txt\n", encoding="utf-8")
    patch = base / "s07-outside.patch"
    patch.write_text(PATCH_OUTSIDE, encoding="utf-8")
    cfg = Config(root=str(repo), declared=str(decl), patch=str(patch),
                 run=["true"], strict=True)
    states.append(_check_state("s07-patch-outside-declared", KIND_DEAD, EXIT_INDETERMINATE, cfg))

    # 死态 8：没给 --run ⇒ rc=2。
    repo = _fixture(base, "s08")
    decl = base / "s08-declared.txt"
    decl.write_text("a.txt\n", encoding="utf-8")
    cfg = Config(root=str(repo), declared=str(decl), from_worktree=True, run=[], strict=True)
    states.append(_check_state("s08-no-run", KIND_DEAD, EXIT_INDETERMINATE, cfg))

    # 死态 9：命令失败 + --strict ⇒ rc=1（违例），裁决 verdict=fail。
    repo = _fixture(base, "s09")
    decl = base / "s09-declared.txt"
    decl.write_text("a.txt\n", encoding="utf-8")
    cfg = Config(root=str(repo), declared=str(decl), from_worktree=True,
                 run=["exit 3"], strict=True)
    states.append(_check_state("s09-command-failed-strict", KIND_DEAD, EXIT_VIOLATION, cfg, {
        "verdict": ("fail", lambda r: r.get("verdict")),
    }))

    return states


def selftest(json_path: str = "") -> int:
    base = Path(tempfile.mkdtemp(prefix="nt-iso-selftest-"))
    try:
        states = selftest_states(base)
    finally:
        shutil.rmtree(base, ignore_errors=True)
    alive = [s for s in states if s["kind"] == KIND_ALIVE]
    dead = [s for s in states if s["kind"] == KIND_DEAD]
    failed = [s for s in states if not s["ok"]]
    summary = {
        "schema": SCHEMA + "/selftest",
        "states": states,
        "alive_states": len(alive),
        "dead_states": len(dead),
        "total_states": len(states),
        "failed_states": len(failed),
        "verdict": "pass" if not failed else "fail",
        "rc": EXIT_PASS if not failed else EXIT_VIOLATION,
        "generated_at": now_iso(),
    }
    for state in states:
        detail = " ".join("%s=%s" % (key, value) for key, value in state["checks"].items())
        sys.stderr.write("[%s] %-32s expect rc=%s actual rc=%s  %s  %s\n" % (
            state["kind"], state["name"], state["expect_rc"], state["actual_rc"],
            "OK" if state["ok"] else "MISMATCH", detail))
    sys.stderr.write("自证汇总：%d 活态 + %d 死态 = %d 态，不符合预期 %d 态\n" % (
        len(alive), len(dead), len(states), len(failed)))
    payload = json.dumps(summary, ensure_ascii=False, indent=2)
    if json_path:
        Path(json_path).expanduser().write_text(payload + "\n", encoding="utf-8")
    sys.stdout.write(payload + "\n")
    return int(summary["rc"])


# ── 命令行入口 ────────────────────────────────────────────────────

def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="nt_isolated_verify.py",
        description="隔离验证器：干净检出 + 只放我声明的路径 => 机器可读裁决")
    parser.add_argument("--root", default="", help="仓库根目录（默认：当前目录的 git 顶层）")
    parser.add_argument("--commit", default="HEAD", help="基线提交（默认 HEAD）")
    parser.add_argument("--declared", default="", help="声明集文件：每行一个路径")
    parser.add_argument("--from-worktree", action="store_true",
                        help="补丁来源：工作树相对 --commit 的差异（只取声明集路径）")
    parser.add_argument("--patch", default="", help="补丁来源：unified diff 文件")
    parser.add_argument("--baseline-only", action="store_true",
                        help="补丁来源：显式不注入补丁（基线自检模式）")
    parser.add_argument("--run", action="append", default=[],
                        help="在隔离树内执行的命令（可重复）")
    parser.add_argument("--json", default="", help="裁决 JSON 落盘路径")
    parser.add_argument("--tail", type=int, default=DEFAULT_TAIL,
                        help="每条命令保留的输出尾部行数（默认 %d）" % DEFAULT_TAIL)
    parser.add_argument("--timeout", type=float, default=0.0,
                        help="单条命令超时秒数（0 = 不限）")
    parser.add_argument("--keep", action="store_true", help="保留临时隔离树（路径写进 JSON）")
    parser.add_argument("--strict", action="store_true", help="命令失败 => 退出码 1")
    parser.add_argument("--selftest", action="store_true",
                        help="合成夹具自证（死态判红 + 活态判绿）")
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    args = build_parser().parse_args(list(argv) if argv is not None else None)
    if args.selftest:
        return selftest(args.json)
    cfg = Config(root=args.root, commit=args.commit, declared=args.declared,
                 from_worktree=args.from_worktree, patch=args.patch,
                 baseline_only=args.baseline_only, run=list(args.run),
                 tail=args.tail, timeout=args.timeout,
                 keep=args.keep, strict=args.strict)
    try:
        rc, result = run_tool(cfg)
    except Exception as exc:  # 预期外的异常 = 判据没跑完 ⇒ rc=2（不许当绿，也不许当违例）
        rc = EXIT_INDETERMINATE
        result = {
            "schema": SCHEMA,
            "commit": None,
            "commit_requested": args.commit,
            "declared_paths": [],
            "patch_source": None,
            "patch_paths": [],
            "applied_files": [],
            "commands": [],
            "verdict": "indeterminate",
            "rc": EXIT_INDETERMINATE,
            "strict": bool(args.strict),
            "reason": "工具内部异常: %r" % (exc,),
            "tree": None,
            "generated_at": now_iso(),
        }
    emit(result, args.json)
    return rc


if __name__ == "__main__":
    sys.exit(main())
