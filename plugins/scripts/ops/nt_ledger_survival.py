#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""台账生存检查器：台账条目被**整文件提交静默回退**时点名（2026-10-21 建门）

## 这道门防什么退化

本仓多个 agent 窗口共享**同一个工作树**与**同一个 index**。事故机制：

    窗口 A 提交 TODO.yml（新增若干条目）
    窗口 B 手里暂存着**旧基线**的 TODO.yml，它做了一次整文件提交
    => 窗口 A 的条目从 HEAD 里**静默消失**（提交成功 != 内容还在 HEAD）

「提交成功」不等于「你的内容还在 HEAD」。本窗 2026-10-21 已实测两次
（其中一次：别窗暂存的 `.neotrix/task-index.json` 是旧基线 => 会把我加的索引条目删掉）。

仓内原有的防线是**纪律性**的（AGENTS.md：提交后手工
`git show HEAD:TODO.yml | rg -c '<id>'`）=> 手工一步，漏做就复发。
=> 本门把纪律变成**机械判据**：机器解析 diff、机器比对 HEAD、机器给退出码。

## 两个模式（同一判据家族，两个入口）

### 模式 A：逐笔核对（`--commit <sha>`）

给定**一个 commit** 与一份（或多份）台账：

1. 从该 commit 的 diff 里解析出它**新增**的条目 id 与**删除**的条目 id
   （按**文件后缀**切换解析器：`.yml`/`.yaml` 认 `- id: xxx`；`.json` 认 `"id": "xxx"`）。
2. 逐条查这些 id 在**目标 ref（默认 HEAD）**的台账里是否还在：
   - **新增**的 id => 必须还在。不在 => **违规（条目被回退）**。
   - **删除**的 id => 必须不在。还在 => **违规（删除被撤销）**。
   - 同一 commit 里**既增又删**的 id（挪动或改写）=> 按「改写」判：期望仍在。
3. 逐条输出：id + 期望 + 实际 + 结论；有违规 => 点名并 `rc=1`。

存活集合读的是**目标 ref 上已提交的内容**（`git show <ref>:<path>`），不是工作树
=> 脏树不会污染裁决。

### 模式 B：扫最近 N 笔（无参调用 = 本模式，CI 腿用的形态）

扫最近 N 笔碰过台账的提交，逐笔比对其**父提交**与它自己的条目 id 集合，记下每笔提交
**新增**了哪些 id；再从旧到新扫一遍，找出**在 HEAD 里已经不在**的 id，并点名
「引入于哪一笔、消失于哪一笔」。

判据**方向**不能反：从新到旧扫会把「后来新增的」误报成「消失的」
（2026-10-21 自证当场抓住过一次，见交接件 §21.5）。

模式 B **默认 advisory**（分不清「刻意退场（蜕皮制）」与「被旧版整文件覆盖（事故）」
=> 报告并点名，由人判）；`--strict` 才判红。

## 判据未生效的情形（rc=2，不许假绿）

以下情形判据**退化成空转**，一律 `rc=2`（宁可报错也不许报绿）：

- commit 不存在 / 不是 commit；目标 ref 不存在；
- commit **不在**目标 ref 的历史里（不是祖先）=> 「内容应仍在 HEAD」这个前提不成立；
- git 命令本身失败；
- 台账文件后缀不认识（没有对应解析器）；
- **一条条目都没查成**（所有台账都无 id 级增删）=> 见「空检查」口径。

「commit 没动台账」**算**判据失效（一条都没查成 => 不许当绿）=> 见「空检查」口径。

## 空检查口径（不许用「全部存活」这种空话）

模式 A 里，如果这个 commit 对给定台账**没有任何条目 id 级别的增删**（文件压根没被碰，
或被碰了但没有 id 行），本门**不判红**（不是违规），但也**不报「全部存活」**：

- 文本输出：明确写「本 commit 无台账变更（未检查任何条目 id，不等于全部存活）」；
- `--json` 输出：`status` 字段给 `no-ledger-change`（与 `ok` 明确区分），
  `checked_count` 给 0 => 机器能分辨「查过了且都活着」与「压根没查」；
- 退出码给 **`2`**（判据没生效）=> 查了 0 条还回 0 就是结构上的假 PASS。
  只在**所有**台账都没查到任何条目时给 2；若另有台账查到了条目并全部符合期望，
  则按那份台账的结论给 0/1。

## 退出码

模式 A：

- `0` = 通过（所有被查条目都符合期望）。
- `1` = 有违规（逐条点名是哪个 id 被回退 / 被撤销）。
- `2` = 用法错 / IO 错 / **判据根本没生效**（见上；含「一条都没查成」的空检查）。

模式 B：

- `0` = 没有条目被静默回退（默认 advisory：有回退也只报告不判红）。
- `1` = `--strict` 且有条目被静默回退。
- `2` = 用法错 / IO 错 / 判据没生效。

## 用法

    # 模式 A：核对某一笔提交写入的条目是否还在 HEAD
    python3 plugins/scripts/ops/nt_ledger_survival.py --commit <sha> --ledger TODO.yml
    python3 plugins/scripts/ops/nt_ledger_survival.py --commit HEAD \
        --ledger .neotrix/task-index.json --json

    # 模式 B：扫最近 N 笔碰过台账的提交（CI 腿用的形态，无参即此模式）
    python3 plugins/scripts/ops/nt_ledger_survival.py
    python3 plugins/scripts/ops/nt_ledger_survival.py --limit 100 --strict --json

    # 自证
    python3 plugins/scripts/ops/nt_ledger_survival.py --selftest

- `--commit <sha>`：给了就进模式 A；默认 `HEAD`。
- `--head <ref>`：模式 A 的比对目标（默认 `HEAD`）；要查别的分支就用它。
- `--ledger <path>`：台账文件，仓库相对路径；可重复给；默认 `TODO.yml`。
- `--limit <n>`：模式 B 扫最近多少笔碰过台账的提交（默认 60）。
- `--strict`：模式 B 里「有条目消失即 rc=1」；模式 A 本来就是严格的（该标志是空操作）。
- `--json`：机器可读输出（stdout 只出 JSON）。
- `--root <dir>`：仓库根（默认当前目录；只读 git，不写任何文件）。
- `--selftest`：合成夹具自证（临时 git 仓；不碰本仓、不跑 cargo）。

## 本门由谁建于何时（2026-10-21 两窗撞名后的合并版）

同一路径上先后出现过两份实现，判据家族相同、入口不同：

- **模式 B（扫最近 N 笔）**：由一窗于 2026-10-21 18:17 建成并入库
  （commit `234f1ca4a`，同时接进 `.github/workflows/nt-audit.yml` 的 CI 腿）。
  ⇒ **CI 腿的无参调用语义必须保持不变**：无参 => 模式 B => advisory => rc=0。
- **模式 A（逐笔核对 `--commit`/`--ledger`）**：由另一窗于 2026-10-21 晚些时候建成
  （未入库），带 4 态合成夹具自证。
- **2026-10-21 19:0x 再校（第三窗）**：模式 A 的**空检查退出码**由 rc=0 改为 **rc=2**
  （理由：「0 = 全部存活」是退出码表的定义；查了 0 条条目还回 0 就是结构上的假 PASS
  ——与 AGENTS.md「新门必须先证明自己会失败」「报 PASS 却结构上不可能失败」同源）。
  同步把文本输出的空检查措辞统一成「本 commit 无台账变更」，并让 `--json` 形态
  与文本形态给同一个 rc。**模式 B 的行为逐字节未动**（CI 腿的无参调用仍 rc=0）。

两份实现曾互相覆盖（交接件 §21.9 已登记此撞名，并给出「门头写明谁建于何时」的教训）。
本文件是**合并版**：两个模式并存，CI 腿的行为不变，模式 A 额外提供「逐笔核对 + 两种台账
格式 + 机器可读裁决」。新增别的台账格式时在 `ledger_format` 里加一个解析器即可。

## 已知边界（不覆盖什么）

1. **只认两种 id 形态**：`- id: xxx` 与 `"id": "xxx"`。别的台账格式（表格、Markdown 清单、
   无扩展名文件）=> rc=2（模式 A）/ 报错（模式 B）。
2. **JSON 的 `_schema.id` 是字段说明，不是条目 id** => 本门显式排除它
   （从目标 ref 与 commit 两个版本的 `_schema.id` 值里排除）。
3. **YAML 形态按「任意缩进的 `- id:` 行」认**：若某条 evidence 文本里恰好出现
   `- id: xxx` 字样，会被当成一个 id（实测：当前 TODO.yml 里 101 条 id 全在缩进 0）。
4. **合并提交**按**第一父**的 diff 判定。
5. **只判 id 的存在性**：条目内容被改写但 id 还在 => 不算违规（这是「生存」判据，
   不是「内容一致性」判据）。
6. **合法回滚会判红**：别的窗口把你的删除合法地 revert 回去 => 按「删除被撤销」判红
   => 需要人工复核（这是刻意的：宁可多报也不漏报）。
7. **模式 B 分不清「刻意退场」与「事故」** => 默认只报告，由人判（`--strict` 才红）。
8. **判定的是 id 不是人**：本门能证明「这个 id 不在 HEAD 里」，不能证明「是谁抹掉的」。
"""
import argparse
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from typing import Dict, Iterable, List, Optional, Sequence, Set, Tuple

EXIT_OK = 0
EXIT_VIOLATION = 1
EXIT_ERROR = 2

DEFAULT_LEDGER = "TODO.yml"
DEFAULT_LIMIT = 60

# 判据一的两种 id 形态
YML_ID_RE = re.compile(r"^\s*-\s+id:\s*(.+?)\s*$")
# JSON 形态：兼容多行（`"id": "x",` 独占一行）与紧凑单行（`{"id": "x", ...}`）
JSON_ID_RE = re.compile(r'(?:^|[{,])\s*"id"\s*:\s*"([^"]*)"')


class JudgeError(RuntimeError):
    """判据无法判定（=> rc=2，不许假绿）。"""


# ── git 只读访问 ────────────────────────────────────────────────────────
def run_git(root: str, args: Sequence[str]) -> Tuple[int, str, str]:
    """跑一条只读 git 命令 => (rc, stdout, stderr)。"""
    proc = subprocess.run(["git", "-C", root] + list(args), capture_output=True, text=True)
    return proc.returncode, proc.stdout, proc.stderr


def git_checked(root: str, args: Sequence[str], what: str) -> str:
    """跑 git 命令；失败即抛 JudgeError（=> rc=2）。"""
    rc, out, err = run_git(root, args)
    if rc != 0:
        raise JudgeError("%s 失败（git rc=%d）：%s" % (what, rc, (err or out).strip()))
    return out


def resolve_commit(root: str, spec: str) -> str:
    """把 commit spec 解析成 40 位 sha；不是 commit => JudgeError。"""
    rc, out, _ = run_git(root, ["rev-parse", "--verify", "--quiet", "%s^{commit}" % spec])
    sha = out.strip()
    if rc != 0 or not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise JudgeError("commit %r 不存在或不是 commit（解析不出来）" % spec)
    return sha


def commit_parents(root: str, sha: str) -> List[str]:
    """commit 的父提交列表（空 => root commit）。"""
    out = git_checked(root, ["rev-list", "--parents", "-n", "1", sha], "读父提交")
    parts = out.split()
    return parts[1:]


def commit_subject(root: str, sha: str) -> str:
    rc, out, _ = run_git(root, ["log", "-1", "--format=%s", sha])
    return out.strip() if rc == 0 else ""


def is_ancestor(root: str, sha: str, other: str) -> bool:
    """sha 是否是 other 的祖先（含相等）。"""
    rc, _, _ = run_git(root, ["merge-base", "--is-ancestor", sha, other])
    return rc == 0


def read_blob_at_ref(root: str, ref: str, path: str) -> Optional[str]:
    """读某个 ref 上某个路径的已提交内容；路径不存在 => None；git 坏 => JudgeError。"""
    rc, _, err = run_git(root, ["cat-file", "-e", "%s:%s" % (ref, path)])
    if rc != 0:
        if "does not exist" in err or "exists on disk" in err:
            return None
        raise JudgeError("读 %s:%s 失败：%s" % (ref[:9], path, err.strip()))
    rc, out, err = run_git(root, ["show", "%s:%s" % (ref, path)])
    if rc != 0:
        raise JudgeError("读 %s:%s 的内容失败：%s" % (ref[:9], path, err.strip()))
    return out


def commit_diff(root: str, sha: str, path: str) -> str:
    """某个文件在这个 commit 里的 diff 文本（只含该路径）。"""
    parents = commit_parents(root, sha)
    if not parents:
        args = ["diff-tree", "-p", "--root", "--no-color", "--no-renames", sha, "--", path]
    elif len(parents) == 1:
        args = ["diff-tree", "-p", "--no-color", "--no-renames", sha, "--", path]
    else:
        # 合并提交：按第一父的 diff 判定
        args = ["diff", "--no-color", "--no-renames", parents[0], sha, "--", path]
    rc, out, err = run_git(root, args)
    if rc != 0:
        raise JudgeError("读 commit %s 里 %s 的 diff 失败：%s" % (sha[:9], path, err.strip()))
    return out


# ── 判据一：id 形态解析 ────────────────────────────────────────────────
def ledger_format(path: str) -> str:
    """按后缀判定台账格式；不认识 => JudgeError。"""
    suffix = os.path.splitext(path)[1].lower()
    if suffix in (".yml", ".yaml"):
        return "yaml"
    if suffix == ".json":
        return "json"
    raise JudgeError(
        "不认识的台账格式（后缀 %r）：%s => 判据无法判定（只认 .yml/.yaml 与 .json）"
        % (suffix, path)
    )


def clean_yml_value(raw: str) -> str:
    """清洗 YAML 的 id 取值：去行内注释、去首尾空白、去成对引号。"""
    value = raw.strip()
    if " #" in value:
        value = value.split(" #", 1)[0].strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
        value = value[1:-1]
    return value.strip()


def extract_ids(lines: Iterable[str], fmt: str) -> List[str]:
    """从若干行里抽出条目 id（按格式）。"""
    out: List[str] = []
    for line in lines:
        if fmt == "yaml":
            match = YML_ID_RE.match(line)
            if not match:
                continue
            value = clean_yml_value(match.group(1))
        else:
            match = JSON_ID_RE.search(line)
            if not match:
                continue
            value = match.group(1)
        if value:
            out.append(value)
    return out


def split_diff_lines(diff_text: str) -> Tuple[List[str], List[str]]:
    """unified diff => (新增行, 删除行)（不含 +++/--- 文件头）。"""
    added: List[str] = []
    removed: List[str] = []
    for raw in diff_text.splitlines():
        if raw.startswith("+++") or raw.startswith("---"):
            continue
        if raw.startswith("+"):
            added.append(raw[1:])
        elif raw.startswith("-"):
            removed.append(raw[1:])
    return added, removed


def json_schema_ids(text: Optional[str]) -> Set[str]:
    """JSON 台账里 `_schema.id` 的取值（字段说明，不是条目 id）=> 需排除。"""
    if not text:
        return set()
    try:
        data = json.loads(text)
    except ValueError:
        return set()
    if not isinstance(data, dict):
        return set()
    schema = data.get("_schema")
    if isinstance(schema, dict):
        value = schema.get("id")
        if isinstance(value, str) and value:
            return {value}
    return set()


def ids_at(root: str, rev: str, path: str, fmt: str, soft: bool = False) -> Optional[Set[str]]:
    """某个 rev 上某台账的 id 集合；台账不存在 => None（soft=False 时 git 坏也 => None）。"""
    try:
        text = read_blob_at_ref(root, rev, path)
    except JudgeError:
        if soft:
            return None
        raise
    if text is None:
        return None
    ids = set(extract_ids(text.splitlines(), fmt))
    if fmt == "json":
        ids -= json_schema_ids(text)
    return ids


# ── 模式 A：逐笔核对 ────────────────────────────────────────────────────
def judge_ledger(root: str, sha: str, ref: str, path: str) -> Dict[str, object]:
    """判定一份台账 => 判决字典。"""
    fmt = ledger_format(path)
    diff_text = commit_diff(root, sha, path)
    added_lines, removed_lines = split_diff_lines(diff_text)
    added_ids = extract_ids(added_lines, fmt)
    removed_ids = extract_ids(removed_lines, fmt)

    # JSON 的 _schema.id 是字段说明，不是条目 id => 排除（两个版本都排除）
    excluded: Set[str] = set()
    alive_text = read_blob_at_ref(root, ref, path)
    if fmt == "json":
        excluded = json_schema_ids(alive_text)
        excluded |= json_schema_ids(read_blob_at_ref(root, sha, path))
        if excluded:
            added_ids = [i for i in added_ids if i not in excluded]
            removed_ids = [i for i in removed_ids if i not in excluded]

    alive: Set[str] = set()
    if alive_text is not None:
        alive = set(extract_ids(alive_text.splitlines(), fmt)) - excluded

    added_set = set(added_ids)
    removed_set = set(removed_ids)
    rewritten = added_set & removed_set
    only_added = added_set - removed_set
    only_removed = removed_set - added_set

    entries: List[Dict[str, object]] = []
    for ident in sorted(only_added):
        present = ident in alive
        entries.append(
            {
                "id": ident,
                "kind": "added",
                "expect": "present",
                "actual": "present" if present else "absent",
                "ok": present,
                "reason": "该 commit 新增的条目，期望仍在 %s 的台账里" % ref,
            }
        )
    for ident in sorted(only_removed):
        present = ident in alive
        entries.append(
            {
                "id": ident,
                "kind": "removed",
                "expect": "absent",
                "actual": "present" if present else "absent",
                "ok": not present,
                "reason": "该 commit 删除的条目，期望不再出现在 %s 的台账里" % ref,
            }
        )
    for ident in sorted(rewritten):
        present = ident in alive
        entries.append(
            {
                "id": ident,
                "kind": "rewritten",
                "expect": "present",
                "actual": "present" if present else "absent",
                "ok": present,
                "reason": "该 commit 里既删又加（挪动或改写），期望仍在 %s 的台账里" % ref,
            }
        )

    violations = [e for e in entries if not e["ok"]]
    if not entries:
        status = "no-ledger-change"
        if not diff_text.strip():
            note = "本 commit 未触碰该台账（文件不在本 commit 的改动面内）=> 未检查任何条目 id"
        elif alive_text is None:
            note = "该台账在 %s 上不存在，本 commit 对它的 diff 里没有条目 id 增删" % ref
        else:
            note = "本 commit 改了该台账，但 diff 里没有条目 id 级别的增删 => 未检查任何条目 id"
    elif violations:
        status = "violation"
        note = "有 %d 条条目不符合期望（逐条见下）" % len(violations)
    else:
        status = "ok"
        note = "被查的 %d 条条目全部符合期望" % len(entries)

    return {
        "path": path,
        "format": fmt,
        "touched": bool(diff_text.strip()),
        "diff_added_ids": sorted(added_set),
        "diff_removed_ids": sorted(removed_set),
        "diff_rewritten_ids": sorted(rewritten),
        "alive_count": len(alive),
        "ledger_missing_at_ref": alive_text is None,
        "entries": entries,
        "violations": len(violations),
        "status": status,
        "note": note,
    }


def judge_all(root: str, sha: str, ref: str, ledgers: Sequence[str]) -> Dict[str, object]:
    """判定多份台账 => 总判决。"""
    per_ledger = [judge_ledger(root, sha, ref, path) for path in ledgers]
    checked = sum(len(l["entries"]) for l in per_ledger)
    violations = sum(int(l["violations"]) for l in per_ledger)
    if violations:
        status = "violation"
    elif checked == 0:
        status = "no-ledger-change"
    else:
        status = "ok"
    return {
        "status": status,
        "commit": sha,
        "commit_subject": commit_subject(root, sha),
        "target_ref": ref,
        "ledgers": per_ledger,
        "checked_count": checked,
        "violations": violations,
    }


def report_text(result: Dict[str, object]) -> int:
    """模式 A 的文本输出 => 退出码。"""
    status = str(result["status"])
    sha = str(result["commit"])
    ref = str(result["target_ref"])
    print("=== 台账生存检查（模式 A：逐笔核对）===")
    print("commit: %s %s" % (sha[:9], result.get("commit_subject", "")))
    print("目标 ref: %s" % ref)
    for ledger in result["ledgers"]:  # type: ignore[index]
        print("")
        print("[台账 %s]  格式=%s  存活条目数=%d" % (
            ledger["path"], ledger["format"], ledger["alive_count"]))
        print("  diff 新增 id: %s" % (", ".join(ledger["diff_added_ids"]) or "（无）"))  # type: ignore[index]
        print("  diff 删除 id: %s" % (", ".join(ledger["diff_removed_ids"]) or "（无）"))  # type: ignore[index]
        if ledger["diff_rewritten_ids"]:  # type: ignore[index]
            print("  diff 改写 id: %s" % ", ".join(ledger["diff_rewritten_ids"]))  # type: ignore[index]
        entries = ledger["entries"]  # type: ignore[index]
        if not entries:
            print("  判定: %s" % ledger["note"])
            if ledger["touched"]:
                print(
                    "  结论: 本 commit 改了台账但无条目 id 级增删"
                    "（未检查任何条目 id，不等于「全部存活」）"
                )
            else:
                print(
                    "  结论: 本 commit 无台账变更"
                    "（未检查任何条目 id，不等于「全部存活」）"
                )
            continue
        for entry in entries:
            tag = "OK  " if entry["ok"] else "VIOLATION"
            print("  %s id=%s  期望=%s  实际=%s  （%s）" % (
                tag, entry["id"], entry["expect"], entry["actual"], entry["reason"]))
        if ledger["violations"]:
            print("  结论: 有违规（%d 条）" % ledger["violations"])
            for entry in entries:
                if not entry["ok"]:
                    print("  => 被回退/被撤销的条目: %s（%s）" % (entry["id"], entry["reason"]))
        else:
            print("  结论: %s" % ledger["note"])
    rc = EXIT_VIOLATION if status == "violation" else EXIT_OK
    if status == "no-ledger-change":
        # 空检查 = 判据没生效（一条条目 id 都没核）=> 不许当绿。
        # rc=0 只留给「查过了且都符合期望」；查了 0 条还回 0 就是结构上的假 PASS。
        rc = EXIT_ERROR
        print("")
        print("  说明: 本 commit 无台账变更 => 判据没生效（一条条目 id 都没核）")
        print("        退出码 2 = 没判成，**不等于「全部存活」**")
    print("")
    print("SUMMARY rc=%d status=%s commit=%s ledgers=%d checked=%d violations=%d" % (
        rc, status, sha[:9], len(result["ledgers"]),  # type: ignore[arg-type]
        result["checked_count"], result["violations"]))
    return rc


def report_json(result: Dict[str, object]) -> int:
    """模式 A 的 JSON 输出 => 退出码。"""
    status = str(result["status"])
    rc = EXIT_VIOLATION if status == "violation" else EXIT_OK
    if status == "no-ledger-change":
        # 与文本输出口径一致：空检查（判据没生效）=> rc=2，不许当绿
        rc = EXIT_ERROR
    payload = dict(result)
    payload["rc"] = rc
    payload["mode"] = "commit"
    print(json.dumps(payload, ensure_ascii=False, indent=2, sort_keys=True))
    return rc


# ── 模式 B：扫最近 N 笔 ─────────────────────────────────────────────────
def scan_ledger(root: str, path: str, limit: int) -> Dict[str, object]:
    """扫最近 limit 笔碰过该台账的提交 => 找出「曾出现、HEAD 里已不在」的 id。"""
    fmt = ledger_format(path)
    rc, out, err = run_git(
        root, ["log", "--format=%H", "-n", str(limit), "--", path])
    if rc != 0:
        raise JudgeError("读 git log 失败：%s" % err.strip())
    commits = [c for c in out.split() if c]

    # 每笔提交**新增**了哪些 id（相对其父提交）
    introduced: Dict[str, List[str]] = {}
    for index, sha in enumerate(commits):
        cur = ids_at(root, sha, path, fmt, soft=True)
        if cur is None:
            continue
        # 最老的那笔没有可比的父亲 => 视作「全是它引入的」（保守，不漏报）
        parent = ids_at(root, "%s^" % sha, path, fmt, soft=True) if index + 1 < len(commits) else None
        if parent is None:
            parent = set()
        for ident in sorted(cur - parent):
            introduced.setdefault(ident, []).append(sha)

    # 从**旧到新**扫：旧状态里有、新状态里没有 => 这一笔把它弄没了
    # （方向不能反：从新到旧扫会把「后来新增的」误报成「消失的」）
    vanished: List[Dict[str, object]] = []
    alive: Set[str] = set()
    for sha in reversed(commits):
        cur = ids_at(root, sha, path, fmt, soft=True)
        if cur is None:
            continue
        for ident in sorted(alive - cur):
            vanished.append({
                "id": ident,
                "gone_since": sha,
                "introduced_by": introduced.get(ident, []),
            })
        alive = cur

    head_ids = ids_at(root, "HEAD", path, fmt, soft=True) or set()
    return {
        "ledger": path,
        "format": fmt,
        "commits_scanned": len(commits),
        "head_items": len(head_ids),
        "vanished": vanished,
    }


def scan_all(root: str, ledgers: Sequence[str], limit: int) -> Dict[str, object]:
    """多份台账的扫描结果。"""
    per_ledger = [scan_ledger(root, path, limit) for path in ledgers]
    vanished_total = sum(len(l["vanished"]) for l in per_ledger)
    # 顶层也留一份合并后的 vanished（保持单台账形态的 JSON 契约不变）
    vanished: List[Dict[str, object]] = []
    for ledger in per_ledger:
        for item in ledger["vanished"]:  # type: ignore[index]
            merged = dict(item)
            merged["ledger"] = ledger["ledger"]
            vanished.append(merged)
    return {
        "mode": "scan",
        "limit": limit,
        "ledgers": per_ledger,
        "commits_scanned": max([int(l["commits_scanned"]) for l in per_ledger] or [0]),
        "head_items": sum(int(l["head_items"]) for l in per_ledger),
        "vanished": vanished,
        "vanished_count": vanished_total,
    }


def report_scan_text(result: Dict[str, object], strict: bool) -> int:
    """模式 B 的文本输出 => 退出码。"""
    vanished_total = int(result["vanished_count"])
    for ledger in result["ledgers"]:  # type: ignore[index]
        print("[ledger-survival] 扫 %d 笔碰过 %s 的提交，HEAD 有 %d 条" % (
            ledger["commits_scanned"], ledger["ledger"], ledger["head_items"]))
        if not ledger["vanished"]:
            print("[ledger-survival] PASS —— 没有条目被静默回退")
            continue
        print("[ledger-survival] 有 %d 条曾出现过的条目现在不在 HEAD（需人工判："
              "刻意退场 vs 被旧版整文件覆盖）：" % len(ledger["vanished"]))
        for item in ledger["vanished"][:30]:
            intro = item["introduced_by"][0][:9] if item["introduced_by"] else "?"
            print("  %-42s 引入于 %s，消失于 %s" % (
                item["id"], intro, item["gone_since"][:9]))
    rc = EXIT_VIOLATION if (strict and vanished_total) else EXIT_OK
    print("SUMMARY rc=%d mode=scan vanished=%d strict=%s" % (
        rc, vanished_total, "true" if strict else "false"))
    return rc


def report_scan_json(result: Dict[str, object], strict: bool) -> int:
    """模式 B 的 JSON 输出 => 退出码。"""
    vanished_total = int(result["vanished_count"])
    payload = dict(result)
    payload["rc"] = EXIT_VIOLATION if (strict and vanished_total) else EXIT_OK
    payload["strict"] = strict
    print(json.dumps(payload, ensure_ascii=False, indent=2, sort_keys=True))
    return payload["rc"]


# ── 自证：合成夹具（tempdir 里的临时 git 仓，不碰本仓、不跑 cargo）────
def _st_repo(root: str) -> None:
    run_git(root, ["init", "-q", "."])
    run_git(root, ["config", "user.email", "t@example.com"])
    run_git(root, ["config", "user.name", "t"])
    run_git(root, ["config", "commit.gpgsign", "false"])


def _st_write(root: str, path: str, content: str) -> None:
    full = os.path.join(root, path)
    parent = os.path.dirname(full)
    if parent:
        os.makedirs(parent, exist_ok=True)
    with open(full, "w", encoding="utf-8") as fh:
        fh.write(content)


def _st_commit(root: str, message: str) -> str:
    run_git(root, ["add", "-A"])
    run_git(root, ["commit", "-q", "-m", message])
    rc, out, _ = run_git(root, ["rev-parse", "HEAD"])
    if rc != 0:
        raise JudgeError("自证夹具提交失败：%s" % message)
    return out.strip()


def _call(argv: Sequence[str]) -> Tuple[int, str]:
    """跑一次门 => (rc, 输出文本)。stdout 与 stderr 都收（自证输出要干净）。"""
    out_buf = io.StringIO()
    err_buf = io.StringIO()
    old_out, old_err = sys.stdout, sys.stderr
    sys.stdout, sys.stderr = out_buf, err_buf
    try:
        rc = main(list(argv))
    finally:
        sys.stdout, sys.stderr = old_out, old_err
    return rc, out_buf.getvalue() + err_buf.getvalue()


def _grep(text: str, prefix: str) -> str:
    """从输出里抠出第一行含 prefix 的片段（自证要打印实际值，不是只印总数）。"""
    for line in text.splitlines():
        stripped = line.strip()
        if prefix in stripped:
            return stripped
    return "（未找到 %s）" % prefix.strip("=")


def selftest() -> int:
    print("=== 台账生存检查器 SELFTEST ===")
    passed = 0
    failed = 0

    def ok(label: str, detail: str = "") -> None:
        nonlocal passed
        passed += 1
        print("  PASS(%d): %s%s" % (passed, label, ("  实际: " + detail) if detail else ""))

    def bad(label: str, detail: str = "") -> None:
        nonlocal failed
        failed += 1
        print("  FAIL(%d): %s%s" % (failed, label, ("  实际: " + detail) if detail else ""))

    tmp = tempfile.mkdtemp(prefix="nt-ledger-survival-selftest-")
    repo = os.path.join(tmp, "repo")
    os.makedirs(repo, exist_ok=True)
    base_yml = "items:\n- id: base-1\n  title: 基线条目\n"
    json_base = (
        '{\n'
        '  "_schema": {\n'
        '    "id": "任务意图的稳定 slug"\n'
        '  },\n'
        '  "tasks": [\n'
        '    {\n'
        '      "id": "json-base",\n'
        '      "tool": "x"\n'
        '    }\n'
        '  ]\n'
        '}\n'
    )
    json_with_new = (
        '{\n'
        '  "_schema": {\n'
        '    "id": "任务意图的稳定 slug"\n'
        '  },\n'
        '  "tasks": [\n'
        '    {\n'
        '      "id": "json-base",\n'
        '      "tool": "x"\n'
        '    },\n'
        '    {\n'
        '      "id": "json-new",\n'
        '      "tool": "y"\n'
        '    }\n'
        '  ]\n'
        '}\n'
    )
    try:
        _st_repo(repo)
        _st_write(repo, "TODO.yml", base_yml)
        c_base = _st_commit(repo, "base")

        # 模式 A 活态 1：commit 加了一个 id，HEAD 就是那个 commit => 绿
        _st_write(repo, "TODO.yml", base_yml + "- id: mine-1\n  title: 我的条目\n")
        c_mine = _st_commit(repo, "mine adds mine-1")
        rc, out = _call(["--root", repo, "--commit", c_mine, "--ledger", "TODO.yml"])
        detail = "rc=%d, 逐条报出 mine-1=%s, %s" % (
            rc,
            "有" if "id=mine-1" in out else "无",
            _grep(out, "存活条目数="),
        )
        if rc == EXIT_OK and "id=mine-1" in out and "全部符合期望" in out:
            ok("模式A 活态1：commit 加了 mine-1 且 HEAD 就是它 => 绿（rc=0）", detail)
        else:
            bad("模式A 活态1：没绿", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A 死态 1：别窗基于旧版本的整文件提交把 mine-1 抹掉 => 判红并点名
        #   手法：把基线版本的 TODO.yml 整文件提交回去（模拟别窗暂存着旧基线）
        _st_write(repo, "TODO.yml", base_yml)
        _st_commit(repo, "other window reverts whole file to old baseline")
        rc, out = _call(["--root", repo, "--commit", c_mine, "--ledger", "TODO.yml"])
        detail = "rc=%d, 点名 mine-1=%s, %s" % (
            rc,
            "是" if "VIOLATION" in out and "mine-1" in out else "否",
            _grep(out, "id=mine-1"),
        )
        if rc == EXIT_VIOLATION and "VIOLATION" in out and "mine-1" in out:
            ok("模式A 死态1：旧基线整文件提交抹掉 mine-1 => 判红并点名 mine-1", detail)
        else:
            bad("模式A 死态1：回退没被抓住", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A 死态 2：commit 删了 id，之后有提交把它加回来 => 判红
        _st_write(repo, "TODO.yml", base_yml + "- id: gone-1\n  title: 待删条目\n")
        _st_commit(repo, "add gone-1")
        _st_write(repo, "TODO.yml", base_yml)
        c_del_gone = _st_commit(repo, "delete gone-1")
        _st_write(repo, "TODO.yml", base_yml + "- id: gone-1\n  title: 待删条目\n")
        _st_commit(repo, "other window re-adds gone-1")
        rc, out = _call(["--root", repo, "--commit", c_del_gone, "--ledger", "TODO.yml"])
        detail = "rc=%d, 点名 gone-1=%s, %s" % (
            rc,
            "是" if "VIOLATION" in out and "gone-1" in out else "否",
            _grep(out, "id=gone-1"),
        )
        if rc == EXIT_VIOLATION and "VIOLATION" in out and "gone-1" in out:
            ok("模式A 死态2：删除被后续提交撤销 => 判红并点名 gone-1", detail)
        else:
            bad("模式A 死态2：删除被撤销没被抓住", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A 判据未生效：commit 不动台账 => 明说空检查，rc=2（不许当绿）
        _st_write(repo, "other.txt", "跟台账无关的改动\n")
        c_other = _st_commit(repo, "touch other file only")
        rc, out = _call(["--root", repo, "--commit", c_other, "--ledger", "TODO.yml"])
        detail = "rc=%d, 明说空检查=%s, 误报「全部符合期望」=%s" % (
            rc,
            "是" if "本 commit 无台账变更" in out and "未检查任何条目 id" in out else "否",
            "是" if "全部符合期望" in out else "否",
        )
        if (rc == EXIT_ERROR and "本 commit 无台账变更" in out
                and "未检查任何条目 id" in out
                and "全部符合期望" not in out):
            ok("模式A 判据未生效态：commit 不动台账 => 明说空检查且 rc=2（不判红、不当绿）", detail)
        else:
            bad("模式A 判据未生效态：说法或退出码不对", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A JSON 形态活态：task-index.json 加一条 => 绿
        _st_write(repo, ".neotrix/task-index.json", json_base)
        _st_commit(repo, "json base")
        _st_write(repo, ".neotrix/task-index.json", json_with_new)
        c_json_new = _st_commit(repo, "json add json-new")
        rc, out = _call(["--root", repo, "--commit", c_json_new,
                         "--ledger", ".neotrix/task-index.json"])
        detail = "rc=%d, 逐条报出 json-new=%s, %s" % (
            rc,
            "有" if "id=json-new" in out else "无",
            _grep(out, "存活条目数="),
        )
        if rc == EXIT_OK and "id=json-new" in out and "全部符合期望" in out:
            ok("模式A JSON 活态：加 json-new => 绿（rc=0）", detail)
        else:
            bad("模式A JSON 活态：没绿", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A JSON 形态死态：之后被抹掉 => 判红并点名
        _st_write(repo, ".neotrix/task-index.json", json_base)
        _st_commit(repo, "json revert whole file")
        rc, out = _call(["--root", repo, "--commit", c_json_new,
                         "--ledger", ".neotrix/task-index.json"])
        detail = "rc=%d, 点名 json-new=%s, %s" % (
            rc,
            "是" if "VIOLATION" in out and "json-new" in out else "否",
            _grep(out, "id=json-new"),
        )
        if rc == EXIT_VIOLATION and "VIOLATION" in out and "json-new" in out:
            ok("模式A JSON 死态：json-new 被抹掉 => 判红并点名", detail)
        else:
            bad("模式A JSON 死态：没判红", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A 改写态：同一个 id 行在 diff 里既被删又被加（缩进改写）=> 不误判红
        _st_write(repo, "TODO.yml", "items:\n- id: indent-1\n  title: 待改写\n")
        _st_commit(repo, "prepare indent-1")
        _st_write(repo, "TODO.yml", "items:\n  - id: indent-1\n    title: 待改写\n")
        c_moved = _st_commit(repo, "reindent indent-1")
        rc, out = _call(["--root", repo, "--commit", c_moved, "--ledger", "TODO.yml"])
        detail = "rc=%d, 逐条报出 indent-1=%s, 判为改写=%s" % (
            rc,
            "有" if "id=indent-1" in out else "无",
            "是" if "改写" in out else "否",
        )
        if rc == EXIT_OK and "id=indent-1" in out and "改写" in out:
            ok("模式A 改写态：同一 id 既删又加 => 不误判红（按改写判）", detail)
        else:
            bad("模式A 改写态：误判", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A 前提不成立：commit 不在目标 ref 的历史里 => rc=2（不许假绿）
        run_git(repo, ["checkout", "-q", "-b", "side", c_base])
        _st_write(repo, "side.txt", "side\n")
        c_side = _st_commit(repo, "side branch commit")
        run_git(repo, ["checkout", "-q", "-"])
        rc, out = _call(["--root", repo, "--commit", c_side, "--ledger", "TODO.yml"])
        detail = "rc=%d, 说的是=%s" % (rc, _grep(out, "判据无法判定"))
        if rc == EXIT_ERROR:
            ok("模式A 前提不成立态：commit 不是 HEAD 的祖先 => rc=2（不许假绿）", detail)
        else:
            bad("模式A 前提不成立态：没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A 未知格式 => rc=2
        _st_write(repo, "LEDGER.md", "- x\n")
        c_md = _st_commit(repo, "unknown format")
        rc, out = _call(["--root", repo, "--commit", c_md, "--ledger", "LEDGER.md"])
        detail = "rc=%d, 说的是=%s" % (rc, _grep(out, "判据无法判定"))
        if rc == EXIT_ERROR:
            ok("模式A 未知格式态：不认识的后缀 => rc=2", detail)
        else:
            bad("模式A 未知格式态：没判 rc=2", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A 脏树态：存活集合只认 ref 上的已提交内容
        _st_write(repo, "TODO.yml", base_yml + "- id: dirty-1\n  title: 我的条目\n")
        c_dirty = _st_commit(repo, "mine adds dirty-1")
        _st_write(repo, "TODO.yml", base_yml)  # 工作树删掉它（脏树），HEAD 仍然有
        rc, out = _call(["--root", repo, "--commit", c_dirty, "--ledger", "TODO.yml"])
        detail = "rc=%d, dirty-1 判为存活=%s" % (
            rc, "是" if "id=dirty-1" in out and "实际=present" in out else "否")
        if rc == EXIT_OK and "id=dirty-1" in out and "实际=present" in out:
            ok("模式A 脏树态：只认 ref 上的已提交内容（工作树删掉了也不判回退）", detail)
        else:
            bad("模式A 脏树态：判错了", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 A JSON 输出形态：--json 时 stdout 只有 JSON，且 status 区分「查过了」与「没查」
        rc, out = _call(["--root", repo, "--commit", c_dirty, "--ledger", "TODO.yml",
                         "--json"])
        parsed_ok = False
        detail = "rc=%d, 不是 JSON=%s" % (rc, "是" if not out.strip().startswith("{") else "否")
        try:
            payload = json.loads(out)
            entries = payload["ledgers"][0]["entries"]
            dirty = [e for e in entries if e["id"] == "dirty-1"]
            parsed_ok = (payload.get("status") == "ok"
                         and payload.get("checked_count") == len(entries)
                         and len(dirty) == 1 and dirty[0]["ok"] is True)
            detail += ", status=%s checked=%s dirty-1.ok=%s" % (
                payload.get("status"), payload.get("checked_count"),
                dirty[0]["ok"] if dirty else "无")
        except (ValueError, KeyError, IndexError):
            detail += ", JSON 解析失败"
        if rc == EXIT_OK and parsed_ok:
            ok("模式A JSON 输出形态：--json 可解析且 status/checked_count 正确", detail)
        else:
            bad("模式A JSON 输出形态：不对", detail)

        rc, out = _call(["--root", repo, "--commit", c_other, "--ledger", "TODO.yml",
                         "--json"])
        parsed_ok = False
        detail = "rc=%d" % rc
        try:
            payload = json.loads(out)
            parsed_ok = (payload.get("status") == "no-ledger-change"
                         and payload.get("checked_count") == 0)
            detail += ", status=%s checked=%s" % (
                payload.get("status"), payload.get("checked_count"))
        except (ValueError, KeyError):
            detail += ", JSON 解析失败"
        if rc == EXIT_ERROR and parsed_ok:
            ok("模式A JSON 空检查形态：status=no-ledger-change 且 rc=2（不当绿）", detail)
        else:
            bad("模式A JSON 空检查形态：不对", detail)

        # 模式 B 活态：新增一条且保留旧的 => 无条目消失 => 0 报
        scan_repo = os.path.join(tmp, "scan-repo")
        os.makedirs(scan_repo, exist_ok=True)
        _st_repo(scan_repo)
        _st_write(scan_repo, "TODO.yml", "items:\n- id: aaa\n- id: bbb\n")
        _st_commit(scan_repo, "init")
        _st_write(scan_repo, "TODO.yml", "items:\n- id: aaa\n- id: bbb\n- id: ccc\n")
        _st_commit(scan_repo, "add ccc")
        rc, out = _call(["--root", scan_repo, "--ledger", "TODO.yml", "--strict"])
        detail = "rc=%d, 报的消失数=%s" % (
            rc, _grep(out, "SUMMARY").replace("SUMMARY ", ""))
        if rc == EXIT_OK and "没有条目被静默回退" in out:
            ok("模式B 活态：新增一条且旧的都还在 => 0 报（rc=0）", detail)
        else:
            bad("模式B 活态：不该报却报了", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 B 死态：用**旧版**整文件覆盖 => 被覆盖的条目必被点名
        _st_write(scan_repo, "TODO.yml", "items:\n- id: aaa\n")
        _st_commit(scan_repo, "clobber with old version")
        rc, out = _call(["--root", scan_repo, "--ledger", "TODO.yml", "--strict"])
        detail = "rc=%d, 点名 ccc=%s, 点名 bbb=%s" % (
            rc,
            "是" if "ccc" in out else "否",
            "是" if "bbb" in out else "否",
        )
        if rc == EXIT_VIOLATION and "ccc" in out and "bbb" in out:
            ok("模式B 死态：旧版整文件覆盖 => 被覆盖的条目被点名（--strict 判红）", detail)
        else:
            bad("模式B 死态：没点名", "rc=%d out=%s" % (rc, out.strip()[:300]))

        # 模式 B 默认 advisory：有消失也只报告不判红（CI 腿靠这个不炸）
        rc, out = _call(["--root", scan_repo, "--ledger", "TODO.yml"])
        detail = "rc=%d, 仍报出了 ccc=%s" % (rc, "是" if "ccc" in out else "否")
        if rc == EXIT_OK and "ccc" in out:
            ok("模式B advisory 态：默认只报告不判红（rc=0）", detail)
        else:
            bad("模式B advisory 态：行为不对", "rc=%d out=%s" % (rc, out.strip()[:300]))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    print("SELFTEST: %d 通过 / %d 失败" % (passed, failed))
    if failed == 0:
        print("SELFTEST: ALL PASS（模式A：活态判绿 + 死态判红 + 空检查说清 + 前提不成立判 rc=2；"
              "模式B：活态 0 报 + 死态点名 + advisory 不判红）")
        return EXIT_OK
    print("SELFTEST: FAILED（门判据失效）")
    return EXIT_VIOLATION


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(
        description=(
            "台账生存检查器：台账条目被整文件提交静默回退时点名。"
            "给了 --commit 走模式 A（逐笔核对）；不给走模式 B（扫最近 N 笔，CI 腿用的形态）"
        ),
        epilog=(
            "退出码（模式 A）：0=查过的条目全部符合期望 / 1=有违规（逐条点名）/ "
            "2=用法错，或判据没生效（含「一条都没查成」的空检查 => 不许当绿）。\n"
            "退出码（模式 B）：0=没有条目被回退（默认 advisory）/ 1=--strict 且有回退 / 2=用法错。\n"
            "例：python3 plugins/scripts/ops/nt_ledger_survival.py --commit HEAD --ledger TODO.yml"
        ),
    )
    ap.add_argument("--root", default=None, help="仓库根（默认当前目录）")
    ap.add_argument(
        "--commit", default=None,
        help="要核对的 commit（给了就走模式 A；默认 HEAD）",
    )
    ap.add_argument("--head", default="HEAD", help="模式 A 的比对目标 ref（默认 HEAD）")
    ap.add_argument(
        "--ledger",
        action="append",
        default=None,
        help="台账文件（仓库相对路径，可重复给；默认 %s）" % DEFAULT_LEDGER,
    )
    ap.add_argument(
        "--limit", type=int, default=DEFAULT_LIMIT,
        help="模式 B 扫最近多少笔碰过台账的提交（默认 %d）" % DEFAULT_LIMIT,
    )
    ap.add_argument(
        "--strict", action="store_true",
        help="模式 B 里「有条目消失即 rc=1」；模式 A 本来就严格（该标志是空操作）",
    )
    ap.add_argument("--json", action="store_true", help="输出机器可读 JSON")
    ap.add_argument("--selftest", action="store_true", help="跑合成夹具自证（不碰本仓）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = os.path.abspath(args.root or os.getcwd())
    ledgers = args.ledger if args.ledger else [DEFAULT_LEDGER]
    try:
        if args.commit is not None:
            # 模式 A：逐笔核对
            sha = resolve_commit(root, args.commit)
            ref = resolve_commit(root, args.head)
            if not is_ancestor(root, sha, ref):
                raise JudgeError(
                    "commit %s 不是 %s（%s）的祖先 => 「它的内容应仍在目标 ref 里」这个前提不成立"
                    % (sha[:9], args.head, ref[:9])
                )
            result = judge_all(root, sha, ref, ledgers)
            if args.json:
                return report_json(result)
            return report_text(result)

        # 模式 B：扫最近 N 笔（无参调用即此模式，CI 腿依赖它的语义）
        for path in ledgers:
            if not os.path.exists(os.path.join(root, path)):
                raise JudgeError("台账不存在：%s" % path)
        result = scan_all(root, ledgers, args.limit)
        if args.json:
            return report_scan_json(result, args.strict)
        return report_scan_text(result, args.strict)
    except JudgeError as exc:
        print("[ledger-survival] 判据无法判定：%s" % exc, file=sys.stderr)
        if args.json:
            print(json.dumps(
                {"status": "judge-error", "rc": EXIT_ERROR, "reason": str(exc)},
                ensure_ascii=False, indent=2, sort_keys=True,
            ))
        else:
            print("SUMMARY rc=2 status=judge-error")
        return EXIT_ERROR


if __name__ == "__main__":
    sys.exit(main())
