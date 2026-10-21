#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""提交归属门：commit 的文件集必须落在本窗声明的路径集内（2026-10-21 建门）

## 这道门防什么退化

本仓多个 agent 窗口共享**同一个工作树**（也共享同一个 index）。事故机制：

    git commit --only <路径...>

`--only` 取的是这些路径在**工作树**里的内容，**无视 index** ⇒ 同一个文件里
别窗尚未提交的改动会**跟着进你的 commit**。这不是推演，是活样本：

- `4959cf453`（用 `--only` 提交 `.github/workflows/ci.yml`）⇒ 夹带了别窗未提交的
  `neobot-cli-e2e` job（约 28 行）。
- `3227f2671`（用 `--only` 提交同一个 ci.yml）⇒ 又夹带了别窗未提交的
  `Discipline-marker integrity gate` 步。

两次内容都没丢（仍在 HEAD 里、CI 可解析），但**归属被混在一起** ⇒ 只能靠人写
「归属说明」段落兜着 ⇒ 复发型事故。

仓内原有的防线是纪律性的（AGENTS.md：「提交后必须 `git log -S` 自查归属」）。
纪律性防线对本仓已实测失效（同日两次复发）。⇒ 本门把纪律变成**机械判据**。

## 判据口径（三条，可复算）

### 判据一（核心）：文件集包含关系

给定

- 一个 commit（默认 `HEAD`，可 `--commit <sha>` 指定）与
- 一份**声明路径集**（本窗声称自己改动的文件路径清单）

断言 **commit 的文件集合 ⊆ 声明路径集**；多出来的即「夹带」⇒ 判红并**逐个点名**。

- commit 的文件集合：`git diff-tree --no-commit-id --name-only -r <sha>`
  （root commit 加 `--root`）⇒ 只读 git，**不改工作树**。
- 路径比较前**归一**（去 `./` 前缀、统一分隔符、绝对路径转仓库相对路径）
  ⇒ 同一文件的两种写法不会误判。
- 声明路径以 `/` 结尾 ⇒ 视为**目录前缀**（该目录下的文件都算已声明）。

### 判据二：声明的改动必须真的进了 commit（可选，`--patch <file>`）

给一个 unified diff 补丁（代表「本窗自己的改动」）⇒ 追加一条判据：
**commit 的 diff 必须包含该补丁的全部 hunk** ⇒ 否则报「声明的改动没进 commit」。

注意：这里**不**要求「commit 的 diff == 补丁」。别的窗口的夹带正是要允许它存在
（它可能合法地与本窗改同一个文件），但要**点名**：commit 里多出来的、补丁没覆盖的
改动行会被逐行点名（`EXTRA` 行）。默认只报告；`--extra-fatal` 可让它在 `--strict`
下一并判红。

### 判据三：判据本身必须真的生效（否则 rc=2，不许假绿）

以下情形**判据退化成空转**，一律 `rc=2`（宁可报错也不许报绿）：

- 声明集为空（两种来源都没给，或给了但里面一条路径都没有）；
- commit 不存在 / 不是 commit（不是 tree、不是 blob、spec 解析不出来）；
- 声明文件读不出来（不存在、不是文件、读报错）；
- 补丁读不出来（不存在 / 解析不出任何 hunk）；
- commit 是**合并提交**（文件集语义不唯一 ⇒ 判据无法判定）；
- git 命令本身失败。

## 退出码

- `0` = 通过（默认 advisory 模式下即使有夹带也只报告不判红）。
- `1` = 有夹带 / 声明的改动没进 commit（`--strict` 语义）。
- `2` = 用法错 / IO 错 / **判据根本没生效**（见判据三）。

## 用法

    python3 plugins/scripts/ops/nt_commit_attribution.py --commit <sha> \
        --declared <file> [--patch <file>] [--strict]
    python3 plugins/scripts/ops/nt_commit_attribution.py --declared-from-stdin < <list>
    python3 plugins/scripts/ops/nt_commit_attribution.py --selftest

- `--declared <file>`：每行一个路径；容许空行与 `#` 注释行。可重复给（并集）。
- `--declared-from-stdin`：从标准输入读声明集（与 `--declared` 同时给 ⇒ 并集）。
- `--commit <sha>`：默认 `HEAD`；可给任意历史 commit（复算用）。
- `--patch <file>`：unified diff 补丁（本窗自己的改动）。
- `--strict`：有违例即判红（退出码 1）；默认 advisory 只报告。
- `--extra-fatal`：把 `EXTRA`（commit 里超出补丁的改动行）也算违例（仅在 `--strict` 下生效）。
- `--root <dir>`：仓库根（默认当前目录；只读 git，不写任何文件）。
- `--selftest`：合成夹具自证（tempdir 里的临时 git 仓；不写本仓、不跑 cargo）。

薄壳：`plugins/scripts/check-commit-attribution.sh`（含字面 `--strict` ⇒ 进元门发现口径）。

## 已知边界（不覆盖什么）

1. **同一个文件内部的夹带**（别窗的 hunk 混进本窗**已声明**的文件）⇒
   **文件级判据看不到**（文件确实在声明集里）。这类只能靠判据二的 `EXTRA` 点名
   （且要求本窗给出的补丁是**干净**的，即不含别窗那部分）。这是本门当前最大的盲区。
2. **同名的另一个文件**（不同目录下的同名文件）不混淆：判据按**仓库相对路径**比较，
   不是按文件名 ⇒ 同名不同路径不会被混为一谈；但「本窗以为改的是 A、实际改的是 B」
   这种**人层面的误解**不在射程（git 不记录谁改的）。
3. **尚未创建的提交**不在射程（这是「提交后」判据；pre-commit 场景要另加
   `--staged` 形态）。⇒ 事故仍会先落进历史，再由本门点名。
4. **二进制文件**：补丁里没有文本行可比 ⇒ 二进制改动无法用判据二核验
   （文件级判据仍有效）。
5. **重命名**：git 侧可能把重命名报成「删一个 + 加一个」两个路径 ⇒ 两个路径都要声明，
   否则文件级判据会点名删除侧那个路径。
6. **判定的是「文件」不是「人」**：本门只能证明「这个文件不在你的声明里」，
   不能证明「这个文件的改动就是你写的」⇒ 它是**点名器**，不是**作者鉴定器**。
7. 声明集**由人给**：声明集本身写错（漏写、多写）本门照判 ⇒ 声明集的对错仍靠人。
"""
import argparse
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile

EXIT_OK = 0
EXIT_VIOLATION = 1
EXIT_ERROR = 2

_HUNK_RE = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")


class JudgeError(RuntimeError):
    """判据无法判定（⇒ rc=2，不许假绿）。"""


# ── git 只读访问 ────────────────────────────────────────────────────────
def run_git(root, args):
    """跑一条只读 git 命令 ⇒ (rc, stdout, stderr)。"""
    cmd = ["git", "-C", root] + list(args)
    proc = subprocess.run(cmd, capture_output=True, text=True)
    return proc.returncode, proc.stdout, proc.stderr


def git_checked(root, args, what):
    """跑 git 命令；失败即抛 JudgeError（⇒ rc=2）。"""
    rc, out, err = run_git(root, args)
    if rc != 0:
        raise JudgeError("%s 失败（git rc=%d）：%s" % (what, rc, (err or out).strip()))
    return out


def resolve_commit(root, spec):
    """把 commit spec 解析成 40 位 sha；不是 commit ⇒ JudgeError。"""
    rc, out, _ = run_git(root, ["rev-parse", "--verify", "--quiet", "%s^{commit}" % spec])
    sha = out.strip()
    if rc != 0 or not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise JudgeError("commit %r 不存在或不是 commit（解析不出来）" % spec)
    return sha


def commit_parents(root, sha):
    out = git_checked(root, ["rev-list", "--parents", "-n", "1", sha], "读父提交")
    parts = out.split()
    return parts[1:]


def commit_files(root, sha):
    """commit 的文件集合（仓库相对路径）。"""
    parents = commit_parents(root, sha)
    if len(parents) > 1:
        raise JudgeError(
            "commit %s 是合并提交（%d 个父）⇒ 文件集语义不唯一 ⇒ 判据无法判定"
            % (sha[:9], len(parents))
        )
    args = ["diff-tree", "--no-commit-id", "--name-only", "-r", "-z"]
    if not parents:
        args.append("--root")  # root commit 默认不输出文件集
    args.append(sha)
    out = git_checked(root, args, "读 commit 文件集")
    return [p for p in out.split("\0") if p]


def commit_subject(root, sha):
    rc, out, _ = run_git(root, ["log", "-1", "--format=%s", sha])
    return out.strip() if rc == 0 else ""


def commit_diff_text(root, sha, path):
    """某个文件在这个 commit 里的 diff（文本）。"""
    rc, out, err = run_git(
        root, ["show", "--format=", "--no-color", "--no-renames", sha, "--", path]
    )
    if rc != 0:
        raise JudgeError("读 commit %s 里 %s 的 diff 失败：%s" % (sha[:9], path, err.strip()))
    return out


# ── 路径归一 ────────────────────────────────────────────────────────────
def norm_path(raw, root=None):
    """归一路径：去 ./ 前缀、统一分隔符、绝对路径转仓库相对路径。"""
    p = (raw or "").strip()
    if not p:
        return ""
    p = p.replace("\\", "/")
    while "//" in p:
        p = p.replace("//", "/")
    if root:
        rootnorm = root.replace("\\", "/").rstrip("/")
        if p == rootnorm:
            return ""
        if p.startswith(rootnorm + "/"):
            p = p[len(rootnorm) + 1 :]
    while p.startswith("./"):
        p = p[2:]
    while p.startswith("/"):
        p = p[1:]
    return p


def strip_diff_prefix(path):
    """去掉 diff 里的 a/ b/ 前缀（只去一次，别把真实目录名吃掉）。"""
    p = path.strip()
    if p == "/dev/null":
        return p
    if p.startswith('"') and p.endswith('"') and len(p) >= 2:
        p = p[1:-1]
    # diff -u 的时间戳后缀：路径 + 制表符 + 时间
    if "\t" in p:
        p = p.split("\t", 1)[0]
    for pref in ("a/", "b/"):
        if p.startswith(pref):
            return p[len(pref) :]
    return p


def declared_match(path, declared_files, declared_dirs):
    """commit 里的一个路径是否落在声明集内。"""
    p = norm_path(path)
    if p in declared_files:
        return True
    for d in declared_dirs:
        if p.startswith(d):
            return True
    return False


def read_declared(paths, stdin_text, root):
    """读声明集 ⇒ (files 集合, dirs 列表)。空 ⇒ JudgeError。"""
    raw_lines = []
    for path in paths:
        if not os.path.isfile(path):
            raise JudgeError("声明文件读不出来（不存在或不是文件）：%s" % path)
        try:
            with open(path, "r", encoding="utf-8", errors="replace") as fh:
                raw_lines.extend(fh.read().splitlines())
        except OSError as exc:
            raise JudgeError("声明文件读不出来：%s（%s）" % (path, exc))
    if stdin_text is not None:
        raw_lines.extend(stdin_text.splitlines())

    files = set()
    dirs = []
    for raw in raw_lines:
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        norm = norm_path(line, root)
        if not norm:
            continue
        if norm.endswith("/"):
            d = norm.rstrip("/")
            if d and d not in dirs:
                dirs.append(d)
            continue
        files.add(norm)
    if not files and not dirs:
        raise JudgeError(
            "声明集为空（没给声明来源，或给了但里面一条路径都没有）⇒ 判据退化成空转"
        )
    return files, dirs


# ── unified diff 解析 ───────────────────────────────────────────────────
class Hunk:
    __slots__ = ("header", "lines")

    def __init__(self, header):
        self.header = header
        self.lines = []  # [(kind, text)]，kind ∈ {'+', '-'}


class FileDiff:
    __slots__ = ("path", "hunks")

    def __init__(self, path):
        self.path = path
        self.hunks = []

    def changed(self):
        """⇒ [(kind, text, hunk_header)]（只含改动行，不含上下文）。"""
        out = []
        for h in self.hunks:
            for kind, text in h.lines:
                out.append((kind, text, h.header))
        return out


def parse_unified_diff(text):
    """解析 unified diff ⇒ [FileDiff]。"""
    files = []
    cur = None
    hunk = None
    for raw in text.splitlines():
        if raw.startswith("diff --git "):
            parts = raw.split(" ")
            new_path = strip_diff_prefix(parts[-1]) if len(parts) >= 4 else ""
            cur = FileDiff(new_path)
            files.append(cur)
            hunk = None
            continue
        if raw.startswith("@@"):
            m = _HUNK_RE.match(raw)
            if not m:
                hunk = None
                continue
            if cur is None:
                cur = FileDiff("")
                files.append(cur)
            hunk = Hunk(raw.strip())
            cur.hunks.append(hunk)
            continue
        if raw.startswith("--- ") or raw.startswith("+++ "):
            path = strip_diff_prefix(raw[4:])
            if path == "/dev/null":
                continue
            if cur is None:
                cur = FileDiff(path)
                files.append(cur)
            elif not cur.path:
                cur.path = path
            else:
                # 纯 diff -u 形态：--- a/x 后紧跟 +++ b/x ⇒ 同一文件
                pass
            hunk = None
            continue
        if hunk is None:
            continue
        if raw.startswith("+"):
            hunk.lines.append(("+", raw[1:]))
        elif raw.startswith("-"):
            hunk.lines.append(("-", raw[1:]))
        elif raw.startswith("\\"):
            continue  # "\ No newline at end of file"
    return [f for f in files if f.path]


def parse_patch_file(path):
    """读补丁文件 ⇒ [FileDiff]；读不出 hunk ⇒ JudgeError。"""
    if not os.path.isfile(path):
        raise JudgeError("补丁文件读不出来（不存在或不是文件）：%s" % path)
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as fh:
            text = fh.read()
    except OSError as exc:
        raise JudgeError("补丁文件读不出来：%s（%s）" % (path, exc))
    files = parse_unified_diff(text)
    total = sum(len(f.hunks) for f in files)
    if total == 0:
        raise JudgeError("补丁里解析不出任何 hunk（%s）⇒ 判据退化成空转" % path)
    return files


# ── 判据二：补丁 vs commit 的改动行对齐 ─────────────────────────────────
def align(patch_lines, commit_lines):
    """把补丁的改动行对齐到 commit 的改动行。

    ⇒ (missing, extra)：missing＝声明了但没进 commit 的行；
    extra＝commit 里有、补丁没覆盖的行（别窗夹带的候选）。
    """
    matched = set()
    missing = []
    cursor = 0
    for p in patch_lines:
        hit = None
        for i in range(cursor, len(commit_lines)):
            if commit_lines[i][0] == p[0] and commit_lines[i][1] == p[1]:
                hit = i
                break
        if hit is None:
            missing.append(p)
        else:
            matched.add(hit)
            cursor = hit + 1
    extra = [c for i, c in enumerate(commit_lines) if i not in matched]
    return missing, extra


def check_patch(root, sha, patch_path):
    """⇒ (missing_lines, extra_lines)；两元组都是 [(file, header, kind, text)]。"""
    patch_files = parse_patch_file(patch_path)
    missing = []
    extra = []
    for pf in patch_files:
        path = norm_path(pf.path)
        commit_text = commit_diff_text(root, sha, path)
        commit_files = parse_unified_diff(commit_text)
        commit_changed = []
        for cf in commit_files:
            if norm_path(cf.path) == path:
                commit_changed.extend(cf.changed())
        patch_changed = pf.changed()
        miss, ext = align(patch_changed, commit_changed)
        for kind, text, header in miss:
            missing.append((path, header, kind, text))
        for kind, text, header in ext:
            extra.append((path, header, kind, text))
    return missing, extra


# ── 主判据 ──────────────────────────────────────────────────────────────
def judge(root, sha, declared_files, declared_dirs, patch_path=None):
    """⇒ 判据结果字典。"""
    files = commit_files(root, sha)
    undeclared = [f for f in files if not declared_match(f, declared_files, declared_dirs)]
    missing = []
    extra = []
    if patch_path is not None:
        missing, extra = check_patch(root, sha, patch_path)
    return {
        "commit": sha,
        "files": files,
        "undeclared": undeclared,
        "missing": missing,
        "extra": extra,
        "declared_count": len(declared_files) + len(declared_dirs),
    }


def report(result, strict, extra_fatal):
    """打印裁决 ⇒ 退出码。"""
    files = result["files"]
    undeclared = result["undeclared"]
    missing = result["missing"]
    extra = result["extra"]
    violations = len(undeclared) + len(missing)
    if extra_fatal and strict:
        violations += len(extra)

    if violations and not strict:
        print("提示：有夹带/缺失，默认 advisory 只报告；--strict 在此判红。")
    for path in undeclared:
        print("VIOLATION(夹带-未声明文件) %s" % path)
    for path, header, kind, text in missing:
        print(
            "VIOLATION(声明的改动没进 commit) %s %s %s%s"
            % (path, header, kind, text.strip()[:120])
        )
    if extra:
        print("提示：commit 里还有 %d 行改动不在补丁内（可能是别窗夹带，允许存在但要点名）：" % len(extra))
        for path, header, kind, text in extra:
            print("EXTRA(未归属改动行) %s %s %s%s" % (path, header, kind, text.strip()[:120]))
    rc = EXIT_VIOLATION if (strict and violations) else EXIT_OK
    print(
        "SUMMARY rc=%d commit=%s declared=%d commit_files=%d undeclared=%d missing_lines=%d extra_lines=%d"
        % (rc, result["commit"][:9], result["declared_count"], len(files),
           len(undeclared), len(missing), len(extra))
    )
    return rc


# ── 自证：合成夹具（tempdir 里的临时 git 仓，不碰本仓、不跑 cargo）────
def _selftest_repo(tmp):
    run_git(tmp, ["init", "-q", "."])
    run_git(tmp, ["config", "user.email", "t@example.com"])
    run_git(tmp, ["config", "user.name", "t"])
    run_git(tmp, ["config", "commit.gpgsign", "false"])


def _selftest_commit(root, message, files):
    for path, content in files.items():
        full = os.path.join(root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as fh:
            fh.write(content)
    run_git(root, ["add", "-A"])
    run_git(root, ["commit", "-q", "-m", message])
    rc, out, _ = run_git(root, ["rev-parse", "HEAD"])
    return out.strip()


def _selftest_write(root, path, content):
    full = os.path.join(root, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w", encoding="utf-8") as fh:
        fh.write(content)


def _call(argv):
    """跑一次门 ⇒ (rc, 输出文本)。stdout 与 stderr 都收（自证输出要干净）。"""
    out_buf = io.StringIO()
    err_buf = io.StringIO()
    old_out, old_err = sys.stdout, sys.stderr
    sys.stdout, sys.stderr = out_buf, err_buf
    try:
        rc = main(argv)
    finally:
        sys.stdout, sys.stderr = old_out, old_err
    return rc, out_buf.getvalue() + err_buf.getvalue()


def selftest():
    print("=== commit attribution gate SELFTEST ===")
    passed = 0
    failed = 0

    def ok(label):
        nonlocal passed
        passed += 1
        print("  ok(%d): %s" % (passed, label))

    def bad(label, detail=""):
        nonlocal failed
        failed += 1
        print("  FAIL(%d): %s%s" % (failed, label, ("（%s）" % detail) if detail else ""))

    tmp = tempfile.mkdtemp(prefix="nt-commit-attribution-selftest-")
    # 仓与「工作区」（声明文件/补丁文件）分开：声明文件不得进夹具仓，
    # 否则它们会变成 commit 的文件集 ⇒ 夹具自己污染判据。
    repo = os.path.join(tmp, "repo")
    work = os.path.join(tmp, "work")
    os.makedirs(repo, exist_ok=True)
    os.makedirs(work, exist_ok=True)
    try:
        _selftest_repo(repo)

        # 夹具仓：三个文件，两个提交
        c1 = _selftest_commit(
            repo,
            "init",
            {
                "a.txt": "alpha\nbeta\ngamma\n",
                "b.txt": "one\ntwo\n",
                "c.txt": "keep\n",
            },
        )
        # 分支名要在**第一个提交之后**问： unborn HEAD 问不出分支名
        # （git init 的默认分支名可能是 master 也可能是 main）。
        rc_b, out_b, _ = run_git(repo, ["rev-parse", "--abbrev-ref", "HEAD"])
        branch = out_b.strip() or "master"
        c2 = _selftest_commit(
            repo,
            "second",
            {
                "a.txt": "alpha\nbeta changed\ngamma changed\n",
                "b.txt": "one\ntwo\nthree\n",
            },
        )

        # 活态 1：声明集完整 ⇒ 绿
        decl = os.path.join(work, "decl-ok.txt")
        _selftest_write(work, "decl-ok.txt", "# 本窗声明\na.txt\nb.txt\n")
        rc, out = _call(["--root", repo, "--commit", c2, "--declared", decl, "--strict"])
        if rc == EXIT_OK and "undeclared=0" in out:
            ok("活态1：声明集完整 ⇒ 绿（rc=0）")
        else:
            bad("活态1：声明集完整却没绿", "rc=%d out=%s" % (rc, out.strip()[:200]))

        # 死态 2：commit 多一个未声明的文件 ⇒ 判红且点名
        decl2 = os.path.join(work, "decl-partial.txt")
        _selftest_write(work, "decl-partial.txt", "a.txt\n")
        rc, out = _call(["--root", repo, "--commit", c2, "--declared", decl2, "--strict"])
        if rc == EXIT_VIOLATION and "VIOLATION(夹带-未声明文件) b.txt" in out:
            ok("死态2：commit 多一个未声明文件 ⇒ 判红并点名 b.txt")
        else:
            bad("死态2：夹带没被抓住", "rc=%d out=%s" % (rc, out.strip()[:200]))

        # 活态 3：advisory 模式（不判红）但仍报告
        rc, out = _call(["--root", repo, "--commit", c2, "--declared", decl2])
        if rc == EXIT_OK and "VIOLATION(夹带-未声明文件) b.txt" in out:
            ok("活态3：advisory 模式 ⇒ 报告但不判红（rc=0）")
        else:
            bad("活态3：advisory 模式行为不对", "rc=%d out=%s" % (rc, out.strip()[:200]))

        # 死态 4：声明集为空 ⇒ rc=2（不许空转绿）
        empty = os.path.join(work, "decl-empty.txt")
        _selftest_write(work, "decl-empty.txt", "# 只有注释\n\n")
        rc, out = _call(["--root", repo, "--commit", c2, "--declared", empty, "--strict"])
        if rc == EXIT_ERROR:
            ok("死态4：声明集为空 ⇒ rc=2（判据没生效，不假绿）")
        else:
            bad("死态4：空声明集没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:200]))

        # 死态 5：没给声明来源 ⇒ rc=2
        rc, out = _call(["--root", repo, "--commit", c2, "--strict"])
        if rc == EXIT_ERROR:
            ok("死态5：没给声明来源 ⇒ rc=2（不许「没声明就当全声明」）")
        else:
            bad("死态5：没给声明来源却没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:200]))

        # 死态 6：commit 不存在 ⇒ rc=2
        rc, out = _call(
            ["--root", repo, "--commit", "0" * 40, "--declared", decl, "--strict"]
        )
        if rc == EXIT_ERROR:
            ok("死态6：commit 不存在 ⇒ rc=2")
        else:
            bad("死态6：commit 不存在却没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:200]))

        # 死态 7：commit 不是 commit（指向 blob）⇒ rc=2
        rc, out = _call(
            ["--root", repo, "--commit", "HEAD:a.txt", "--declared", decl, "--strict"]
        )
        if rc == EXIT_ERROR:
            ok("死态7：commit 指向 blob（不是 commit）⇒ rc=2")
        else:
            bad("死态7：非 commit spec 没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:200]))

        # 活态 8：补丁的改动都在 commit 里 ⇒ 绿
        patch_ok = os.path.join(work, "patch-ok.diff")
        _selftest_write(
            work,
            "patch-ok.diff",
            "diff --git a/b.txt b/b.txt\n"
            "--- a/b.txt\n"
            "+++ b/b.txt\n"
            "@@ -1,2 +1,3 @@\n"
            " one\n"
            " two\n"
            "+three\n",
        )
        rc, out = _call(
            ["--root", repo, "--commit", c2, "--declared", decl, "--patch", patch_ok, "--strict"]
        )
        if rc == EXIT_OK and "missing_lines=0" in out:
            ok("活态8：补丁的 hunk 全在 commit 里 ⇒ 绿")
        else:
            bad("活态8：补丁齐全却没绿", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 死态 9：补丁的 hunk 不在 commit 里 ⇒ 判「声明的改动没进 commit」
        patch_miss = os.path.join(work, "patch-miss.diff")
        _selftest_write(
            work,
            "patch-miss.diff",
            "diff --git a/b.txt b/b.txt\n"
            "--- a/b.txt\n"
            "+++ b/b.txt\n"
            "@@ -1,2 +1,3 @@\n"
            " one\n"
            " two\n"
            "+never-committed\n",
        )
        rc, out = _call(
            ["--root", repo, "--commit", c2, "--declared", decl, "--patch", patch_miss, "--strict"]
        )
        if rc == EXIT_VIOLATION and "VIOLATION(声明的改动没进 commit)" in out:
            ok("死态9：补丁的 hunk 没进 commit ⇒ 判红并点名")
        else:
            bad("死态9：补丁缺失没被判红", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 活态 10：commit 里同一文件有多余的改动行 ⇒ 允许存在但被点名（默认不判红）
        #   夹具：commit 把 a.txt 的 beta 与 gamma 都改了；补丁只声明 beta 那部分
        #   ⇒ gamma 那两行是「不在补丁内的改动行」⇒ 必须被点名。
        patch_clean = os.path.join(work, "patch-clean.diff")
        _selftest_write(
            work,
            "patch-clean.diff",
            "diff --git a/a.txt b/a.txt\n"
            "--- a/a.txt\n"
            "+++ b/a.txt\n"
            "@@ -1,3 +1,3 @@\n"
            " alpha\n"
            "-beta\n"
            "+beta changed\n"
            " gamma\n",
        )
        rc, out = _call(
            ["--root", repo, "--commit", c2, "--declared", decl, "--patch", patch_clean, "--strict"]
        )
        if rc == EXIT_OK and "EXTRA(未归属改动行)" in out and "gamma changed" in out:
            ok("活态10：commit 里多出的改动行 ⇒ 允许存在但被点名（默认不判红）")
        else:
            bad("活态10：多出的改动行没被点名", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 死态 11：--extra-fatal ⇒ 多出的改动行判红
        rc, out = _call(
            ["--root", repo, "--commit", c2, "--declared", decl, "--patch", patch_clean,
             "--strict", "--extra-fatal"]
        )
        if rc == EXIT_VIOLATION and "EXTRA(未归属改动行)" in out:
            ok("死态11：--extra-fatal ⇒ 多出的改动行判红")
        else:
            bad("死态11：--extra-fatal 没判红", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 活态 12：路径归一（./a.txt 与绝对路径等价）⇒ 不误判
        decl_norm = os.path.join(work, "decl-norm.txt")
        _selftest_write(work, "decl-norm.txt", "./a.txt\n%s/b.txt\n" % repo.rstrip("/"))
        rc, out = _call(
            ["--root", repo, "--commit", c2, "--declared", decl_norm, "--strict"]
        )
        if rc == EXIT_OK and "undeclared=0" in out:
            ok("活态12：路径归一（./ 前缀与绝对路径）⇒ 不误判，绿")
        else:
            bad("活态12：路径归一没生效", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 活态 13：目录前缀声明（dir/ 形式）⇒ 其下文件都算已声明
        os.makedirs(os.path.join(repo, "sub"), exist_ok=True)
        _selftest_write(repo, "sub/keep.txt", "keep\n")
        c3 = _selftest_commit(repo, "third", {"sub/keep.txt": "keep2\n"})
        decl_dir = os.path.join(work, "decl-dir.txt")
        _selftest_write(work, "decl-dir.txt", "sub/\n")
        rc, out = _call(
            ["--root", repo, "--commit", c3, "--declared", decl_dir, "--strict"]
        )
        if rc == EXIT_OK and "undeclared=0" in out:
            ok("活态13：目录前缀声明（sub/）⇒ 其下文件算已声明，绿")
        else:
            bad("活态13：目录前缀声明没生效", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 死态 14：合并提交 ⇒ rc=2（文件集语义不唯一，不许假绿）
        run_git(repo, ["checkout", "-q", "-b", "side", c1])
        _selftest_commit(repo, "side", {"d.txt": "side\n"})
        run_git(repo, ["checkout", "-q", branch])
        rc_m, out_m, _ = run_git(repo, ["merge", "-q", "--no-ff", "-m", "merge", "side"])
        if rc_m == 0:
            rc_h, out_h, _ = run_git(repo, ["rev-parse", "HEAD"])
            rc, out = _call(
                ["--root", repo, "--commit", out_h.strip(), "--declared", decl, "--strict"]
            )
            if rc == EXIT_ERROR:
                ok("死态14：合并提交 ⇒ rc=2（文件集语义不唯一，不许假绿）")
            else:
                bad("死态14：合并提交没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:200]))
        else:
            bad("死态14：夹具仓合并失败（自证环境问题）", out_m.strip()[:200])

        # 死态 15：声明文件不存在 ⇒ rc=2
        rc, out = _call(
            ["--root", repo, "--commit", c2, "--declared",
             os.path.join(work, "no-such-decl.txt"), "--strict"]
        )
        if rc == EXIT_ERROR:
            ok("死态15：声明文件读不出来 ⇒ rc=2")
        else:
            bad("死态15：声明文件缺失没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:200]))

        # 死态 16：补丁文件读不出 hunk ⇒ rc=2（不许「空补丁 ⇒ 绿」）
        patch_empty = os.path.join(work, "patch-empty.diff")
        _selftest_write(work, "patch-empty.diff", "这里没有任何 hunk\n")
        rc, out = _call(
            ["--root", repo, "--commit", c2, "--declared", decl, "--patch", patch_empty, "--strict"]
        )
        if rc == EXIT_ERROR:
            ok("死态16：补丁读不出 hunk ⇒ rc=2（不许空补丁空转绿）")
        else:
            bad("死态16：空补丁没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:200]))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    print("SELFTEST: %d 通过 / %d 失败" % (passed, failed))
    if failed == 0:
        print("SELFTEST: ALL PASS（死态判红 + 活态判绿，两态都在上面）")
        return EXIT_OK
    print("SELFTEST: FAILED（门判据失效）")
    return EXIT_VIOLATION


def main(argv=None):
    ap = argparse.ArgumentParser(
        description="提交归属门：commit 的文件集必须落在本窗声明的路径集内"
    )
    ap.add_argument("--root", default=None, help="仓库根（默认当前目录）")
    ap.add_argument("--commit", default="HEAD", help="commit（默认 HEAD）")
    ap.add_argument(
        "--declared", action="append", default=[], help="声明路径集文件（每行一个路径，可重复）"
    )
    ap.add_argument(
        "--declared-from-stdin", action="store_true", help="从标准输入读声明路径集"
    )
    ap.add_argument("--patch", default=None, help="本窗自己的改动补丁（unified diff）")
    ap.add_argument("--strict", action="store_true", help="有违例即判红（退出码 1）")
    ap.add_argument(
        "--extra-fatal", action="store_true", help="把 EXTRA（超出补丁的改动行）也算违例"
    )
    ap.add_argument("--selftest", action="store_true", help="跑合成夹具自证（不碰本仓）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = os.path.abspath(args.root or os.getcwd())
    try:
        stdin_text = None
        if args.declared_from_stdin:
            stdin_text = sys.stdin.read()
        sha = resolve_commit(root, args.commit)
        declared_files, declared_dirs = read_declared(args.declared, stdin_text, root)
        result = judge(root, sha, declared_files, declared_dirs, args.patch)
    except JudgeError as exc:
        print("[commit-attribution] 判据无法判定：%s" % exc, file=sys.stderr)
        print("SUMMARY rc=2 commit=%s" % args.commit)
        return EXIT_ERROR

    print("=== 提交归属门 ===")
    print("commit: %s %s" % (sha[:9], commit_subject(root, sha)))
    print("声明路径集: %d 条（文件 %d + 目录 %d）" % (
        len(declared_files) + len(declared_dirs), len(declared_files), len(declared_dirs)))
    print("commit 文件集: %d 条" % len(result["files"]))
    return report(result, args.strict, args.extra_fatal)


if __name__ == "__main__":
    sys.exit(main())
