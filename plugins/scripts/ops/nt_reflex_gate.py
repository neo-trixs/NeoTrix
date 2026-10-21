#!/usr/bin/env python3
"""nt_reflex_gate —— 八条反射（反射 1–8）的**可执行判据**门（2026-10-21 立）。

## 这道门是什么

八条反射写在 `docs/architecture/lessons/LESSONS-2026-10-21-blocked-is-a-tool-defect.md`
§1–§9 里，**只是文字 ⇒ 会衰减**。本门把每一条落成**机器可查的判据**：
读文件、跑 grep、跑脚本、跑变异探针 —— 而不是散文。

八条反射的原文出处（逐条引用见 `docs/architecture/REFLEX-MECHANIZATION-2026-10-21.md`）：

| # | 反射 | 原文位置 | 本门归类 |
|---|---|---|---|
| R1 | 阻塞优先 | 同上 §1（L37–39）· §9 表第 1 行 | 机器判（结构）＋ advisory（语义） |
| R2 | 机制必逐层验 | 同上 §2（L49–51）· §9 表第 2 行 | 机器判（结构）＋ advisory（语义） |
| R3 | 能力带接线 | 同上 §3（L68–70）· §9 表第 3 行 | 机器判 |
| R4 | 失败可区分 | 同上 §4（L86–88）· §9 表第 4 行 | 机器判（门自己做变异） |
| R5 | 数字只信干净检出 | 同上 §5（L99–100）· §9 表第 5 行 | 机器判（文档级出处）＋ advisory（段级） |
| R6 | 标记用文字 | 同上 §6（L108–109）· §9 表第 6 行 | 机器判（复用既有扫描器） |
| R7 | 断言可推导 | 同上 §7（L119–122）· §9 表第 7 行 | 机器判（结构）＋ advisory（推导对不对） |
| R8 | 差异要标注 | 同上 §8（L132）· §9 表第 8 行 | 机器判（标注在不在）＋ advisory（标注诚不诚实） |

## 这道门**故意不做什么**（防假绿）

1. **不把语义质量做成判据**。「分层表里的每层是否真的试过」「推导的数值对不对」
   「待校准标注是否诚实」——这些机器判不了。⇒ 它们的**结构部分**进机器判据，
   **语义部分**进 `[advisory]`，**advisory 永远不计入 PASS 统计**。
2. **不设「永远绿」的兜底**。每条判据都必须能红：要么真的红（仓不满足），
   要么在 `--selftest` 里被**变异探针**证红（判据本身可失败）。
   ⇒ 门报 PASS 时，必须同时能给出「怎么让它红」。
3. **不重造轮子**。R6 直接调用既有的 `nt_decor_noise.py`（他窗已落地的扫描器），
   R3 复用 `check_tool_entrypoints.py` 的解析器（测试模块剔除 + 调用点识别）——
   两份实现漂移比多写一份更危险（`check_capability_liveness.py` 的同款做法）。

## 退出码

- `0` = 全部机器判据满足
- `1` = 有机器判据不满足（逐条打印**可执行的证据**与**怎么修**）
- `2` = 用法错 / 环境缺失（缺扫描器、不是 git 仓等）⇒ **不放行也不误判**

用法：
  python3 plugins/scripts/ops/nt_reflex_gate.py            # 跑判据
  python3 plugins/scripts/ops/nt_reflex_gate.py --selftest # 自证：死/活两态 + 变异探针
  python3 plugins/scripts/ops/nt_reflex_gate.py --json     # 机器可读输出
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any, Dict, Iterable, List, Optional, Sequence, Tuple

# 门自己所在目录（复用同族门的解析器时要用）。
OPS_DIR = Path(__file__).resolve().parent
# 仓根：ops -> scripts -> plugins -> 仓根（= parents[2]；同族门用 parents[3]
# 是因为它们从**文件**路径起算，本门从**目录**起算，差一级 —— 这正是
# `check_unwired_spec_ratchet.py` 头注记的那个「迁目录后根目录深一层」的坑）。
REPO = OPS_DIR.parents[2]          # plugins/scripts/ops -> 仓根
sys.path.insert(0, str(OPS_DIR))

# ════════════════════════════════════════════════════════════════════
# 判据参数（**范围**是判据的一部分：范围不写清楚 ⇒ 判据不可复核）
# ════════════════════════════════════════════════════════════════════

#: 反射诞生日 = 2026-10-20（LESSONS-2026-10-21-blocked-is-a-tool-defect.md 的日期）。
#: R1/R2/R5 的范围用**文件名里的日期**划线：出生日之前写的文档算**存量债**
#: （只报数、不判红），出生日之后的文档**必须**满足反射。
#: 为什么用日期而不是白名单：白名单会被「加一行就豁免」消解，日期是**单调**的
#: （新文档只会更晚 ⇒ 只会更严），与仓内 `check-naming.sh` / `nt_decor_noise.py`
#: 的棘轮口径同族。
REFLEX_BIRTH = "2026-10-20"

#: R1/R2 的文档范围：吸收/阻塞类记录文档（**不**含 lessons/ 与 evolution/：
#: 那是**定义**反射的地方，不是**记录**阻塞的地方）。
ABSORPTION_DIR = "docs/architecture/absorption"

#: R5 的文档范围：交接件（数字的权威出处应当记在这里）。
HANDOFF_GLOB = "docs/sessions"

#: R3 的扫描根（与 `check_tool_entrypoints.py` 同边界）。
SCAN_ROOTS = ("neotrix-core/src", "crates/neotrix-neobot/src")

#: R3 的登记符号清单。
#: 为什么是**清单**而不是「扫全仓找零调用」：全仓零调用的 `pub fn` 有成千上万
#: （`check_capability_liveness.py` 管那一类），本门管的是**反射点名过的那几个**
#: —— 即 LESSONS §3/§4 明确写过「零调用」「没人读」「声称已修」的能力。
#: ⇒ 清单随反射演化，**清单外的零调用能力不归本门**（避免与既有门重叠）。
R3_TARGETS: Tuple[Tuple[str, str], ...] = (
    ("full_refine", "LESSONS §3：当刻层 full_refine 真写盘（声称已接线）"),
    ("search_with_report", "LESSONS §3：检索真入口（声称已接线）"),
    ("note_affect", "LESSONS §3：情绪轨迹（声称已接线）"),
    ("CrystalState::save", "LESSONS §3：点名「零调用」的三件套之一"),
    ("CrystalState::load", "LESSONS §3：点名「零调用」的三件套之一"),
    ("CrystalState::from_consciousness", "LESSONS §3：点名「零调用」的三件套之一"),
    ("IngestionEngine::ingest_all", "LESSONS §3：点名「零调用」"),
    ("suggest_action", "LESSONS §3：定义 + 1 处测试，零生产调用（源码自述）"),
    ("remember_with_key", "LESSONS §4：声称的撞号修复（同 id 不覆盖）"),
    ("NtSelfReport", "LESSONS §3：没人读的自报"),
)

#: R4 的登记脚本 + **变异探针**。
#: `mutation` = (原文片段, 替换片段)：门会把它应用到**临时副本**上，
#: 然后要求 `--selftest` **变红**。若摘掉守卫自检仍绿 ⇒ 守卫**不是承重墙**
#: ⇒ 判红（「空转门」的形状）。
#: `old` 必须**恰好命中一次** ⇒ 命中 0 次 = 守卫改名了 = 变异证据已失效 ⇒ 判红。
R4_TARGETS: Tuple[Dict[str, Any], ...] = (
    {
        "script": "nt_douyin_fetch.py",
        "guard": 'raise FetchError("下载内容为空", code="empty")',
        "replacement": "pass  # 变异探针：摘掉「200 空体」守卫",
        "why": "LESSONS §4 现象A：HTTP 200 + 响应体长度 0 ⇒ 必须写成守卫"
                "（2026-10-21 更新：P6 把守卫改成带失败码 code=\"empty\" ⇒ 片段同步）",
    },
    {
        "script": "nt_feed_watch.py",
        "guard": 'raise FeedError("feed 内容为空")',
        "replacement": "pass  # 变异探针：摘掉「空 feed」守卫",
        "why": "LESSONS §4 现象A：空结果 ≠ 成功 ⇒ 必须写成守卫",
    },
    {
        "script": "nt_video_digest.py",
        "guard": 'raise DigestError("摘要为空 —— 拒绝写入队列")',
        "replacement": "pass  # 变异探针：摘掉「空摘要」守卫",
        "why": "LESSONS §4 现象A：空结果 ≠ 成功 ⇒ 必须写成守卫",
    },
    {
        "script": "nt_cdp_exec.py",
        "guard": 'raise ExecError("没有可用的 page 目标（浏览器没开页面？）")',
        "replacement": "pass  # 变异探针：摘掉「无 page 目标」守卫",
        "why": "LESSONS §4 现象A：失败形态必须可区分 ⇒ 必须写成守卫",
    },
)

#: R7 的范围：晶体窗口的测试文件（反射 R7 诞生地）。
#: 为什么不是全仓：全仓数值断言数以万计，一次性全判红 = 恒红 = 无意义
#: （`check-skill-gate.sh` 的教训：恒红门下做非空门证明没有意义）。
#: ⇒ 范围是**登记制**，逐窗扩展；每条都要写清「为什么这个文件归我管」。
R7_FILES: Tuple[Tuple[str, str], ...] = (
    (
        "neotrix-core/src/l5_cognition/nt_crystal_core/tests.rs",
        "晶体窗口的测试文件（LESSONS §7 的两个过强断言就出在这里）",
    ),
)

#: R8 的范围：记录语料不一致的吸收文档。
R8_FILES: Tuple[Tuple[str, str], ...] = (
    (
        "docs/architecture/absorption/DISTILLATION-2026-10-20.md",
        "两处讲义的记忆变量集在此登记（LESSONS §8 指向它）",
    ),
)

# ════════════════════════════════════════════════════════════════════
# 通用小工具
# ════════════════════════════════════════════════════════════════════

#: R1/R2 的「阻塞结论」触发词 —— **逐字取自反射自身的机制化方案**：
#: EVOLUTION-ROADMAP §3 R1 行「一个 lint 扫「未取到/拿不到/无法获取」段落是否带分层表」
#: ＋ LESSONS §9 R2 行「文档里出现「做不到」时同段必有分层表」。
#: 不用「未解决/不可用」等宽词：那类词在「许可不可用」「方案不可用」里
#: 是**中性描述**，不是「我做不到」⇒ 会造成假红。
R1_TRIGGER = re.compile(r"未取到|拿不到|取不到|无法获取|做不到")

#: 引号对：用于区分「**引述**触发词」与「**自己的**失败结论」。
#: 例：「未取到」≠「无许可」（引述纪律）、「把"我做不到"降级成…」（引述本反射）。
#: ⇒ 引述里的触发词**不是**这一节的失败结论 ⇒ 不触发 R1。
QUOTE_PAIRS = (
    ("「", "」"), ("『", "』"), ("“", "”"),
    ("\"", "\""), ("‘", "’"), ("'", "'"), ("`", "`"),
)


def _quoted_spans(line: str) -> List[Tuple[int, int]]:
    """返回一行里所有**引号跨度**的 (起, 止) 索引区间。

    直引号（`"` / `'`）按出现次序两两配对；弯引号按开闭配对。
    """
    spans: List[Tuple[int, int]] = []
    for open_ch, close_ch in QUOTE_PAIRS:
        if open_ch == close_ch:
            positions = [i for i, ch in enumerate(line) if ch == open_ch]
            for i in range(0, len(positions) - 1, 2):
                spans.append((positions[i], positions[i + 1] + 1))
        else:
            start = line.find(open_ch)
            while start != -1:
                end = line.find(close_ch, start + 1)
                if end == -1:
                    break
                spans.append((start, end + 1))
                start = line.find(open_ch, end + 1)
    return spans


def _has_own_trigger(line: str) -> bool:
    """这一行里有没有**自己写的**（非引述的）失败结论触发词。"""
    spans = _quoted_spans(line)
    for m in R1_TRIGGER.finditer(line):
        s, e = m.span()
        if any(s >= a and e <= b for a, b in spans):
            continue  # 引述 ⇒ 不是本节的结论
        return True
    return False

#: 分层表的「层」列头（分层表的第一列必须表明这是**按层**组织的）。
R2_LAYER_COL = re.compile(r"^\s*\|?\s*(层|层级|机制层|层次|阶段|层/机制)\s*\|")

#: R2 的三字段表头同义词组。
#: 「怎么试」：这一层**怎么试的**（动作/方法/机制/手段）。
#: 「结果」：试出来**是什么**（实测/现象/结论）。
#: 「还能不能绕」：这一层**还有没有别的路**（替代/备选/兜底/绕行）。
R2_FIELDS: Tuple[Tuple[str, Tuple[str, ...]], ...] = (
    ("怎么试", ("怎么试", "如何试", "试法", "动作", "方法", "机制", "手段", "怎么做的")),
    ("结果", ("结果", "实测", "现象", "结论", "观测", "表现", "产出")),
    ("还能不能绕", ("还能不能绕", "能否绕", "可绕", "绕行", "绕过", "替代", "备选", "兜底", "绕法", "还有别的路")),
)


def _is_layered_table(header: str) -> bool:
    """这张表**是不是**「机制分层表」。

    判据 = 「层」列 **且** 至少一个三字段列（怎么试/结果/还能不能绕）。
    为什么不能只看「层」列：仓里还有 `| 层 | 之前 | 现在 |` 这种**对照表**
    （同一层的改造前后），它不是「这一层怎么试的/试出什么/还能不能绕」⇒
    拿它冒充分层表会让 R1 **假绿**、让 R2 **假红**。
    """
    if not R2_LAYER_COL.search(header):
        return False
    return any(_header_has(header, words) >= 0 for _name, words in R2_FIELDS)


#: R7 的「推导标注」标记词。
#: 关系式断言（`>` `<` `>=` `<=`）**不判** —— 反射 R7 原文要的就是「写关系」。
R7_DERIVATION_MARK = re.compile(
    r"推导|公式|权重|容差|±|≈|eps|tolerance|口径|系数|关系|期望值|缺省|默认|恒等|由.{0,8}得"
)

#: R5 的出处标记。
R5_CLEAN_MARK = re.compile(r"干净检出|worktree\s+add|隔离\s*target|独立\s*target|复算")
R5_MAIN_MARK = re.compile(r"主工作树|主树")
#: 「自称权威」= 明确把某个数字**称为**权威。
#: 窄化：只认「权威数字/权威口径/为权威/是权威」这类**宣称**，
#:    **不**认「较 P0 基线 +17」这种**对照基线**（实测：宽口径会把一份
#:    诚实标注为「主工作树」的交接件误判成红）。
R5_AUTHORITY_MARK = re.compile(r"权威(数字|口径|值|：|:)|为权威|是权威|本窗.{0,4}权威")
#: 全量测试数：三位数以上 + `passed`（两位数的是定向跑，不受他窗 WIP 影响 ⇒ 不判）。
#: 必须能吃**千分位**写法：本仓的大测试数一律写成 `14,386 passed`，
#:    漏掉它 = 判据在自己的主场景下静默失效（首版实测漏判 1 份交接件）。
R5_NUMBER = re.compile(r"(?<![\d.,])(\d{1,3}(?:,\d{3})+|\d{3,})\s*passed")
#: 共享树 crate 的测试命令（他窗 WIP 会污染的只有这几个 crate）。
R5_SHARED_CMD = re.compile(
    r"cargo\s+(?:test|xl)[^\n|`]*"
    r"(?:-p\s+neotrix\b|neotrix-core|nt_core_capability_tree|neotrix-neobot)"
)
#: R8 的「两套讲义变量集」与「差异标注」标记。
R8_VARSETS = (
    re.compile(r"S\s*/\s*D\s*/\s*Z\s*/\s*I\s*/\s*C"),
    re.compile(r"S\s*/\s*D\s*/\s*R\s*/\s*E\s*/\s*C"),
)
R8_MARK = re.compile(r"待校准|版本差异|不擅自调和|不擅自统一|差异不抹平")


_GIT_DATE_CACHE: Dict[str, str] = {}


def _doc_date(path: Path) -> str:
    """从**文件名**里取日期（`YYYY-MM-DD` 或 `YYYYMMDD`）；取不到返回空串。

    为什么用文件名而不是 mtime：mtime 会被 checkout / 复制改写 ⇒ 不可复核。
    """
    m = re.search(r"(20\d\d)-?(\d\d)-?(\d\d)", path.name)
    if not m:
        return ""
    return f"{m.group(1)}-{m.group(2)}-{m.group(3)}"


def _git_first_add_date(root: Path, rel: str) -> str:
    """用 git 查该文件的**首次入库日期**（文件名没日期时的兜底）。

    为什么需要兜底：仓里有 `handoff-s000.md` 这类**文件名不带日期**的交接件；
    若一律当「新」⇒ 会把 2026-10-17 的老文档判成反射诞生后的文档 ⇒ 假红。
    ⇒ 查 git 的首次入库日期（**可复核**，不依赖 mtime）。
    """
    if rel in _GIT_DATE_CACHE:
        return _GIT_DATE_CACHE[rel]
    value = ""
    try:
        proc = subprocess.run(
            ["git", "-C", str(root), "log", "--diff-filter=A", "-1",
             "--format=%ad", "--date=short", "--", rel],
            capture_output=True, text=True, timeout=60,
        )
        if proc.returncode == 0 and proc.stdout.strip():
            value = proc.stdout.strip().splitlines()[0].strip()
    except (OSError, subprocess.TimeoutExpired):
        value = ""
    _GIT_DATE_CACHE[rel] = value
    return value


def _is_new_doc(path: Path, root: Optional[Path] = None) -> bool:
    """是否「反射诞生日之后」写的文档。

    口径：文件名日期 → 缺则查 git 首次入库日期 → 再缺则**当旧**（从宽，
    并在 advisory 里报数；理由：判据的**漏判**方向是安全侧，
    而「把老文档判成新」会制造假红）。
    """
    d = _doc_date(path)
    if not d and root is not None:
        try:
            rel = str(path.relative_to(root))
        except ValueError:
            rel = str(path)
        d = _git_first_add_date(root, rel)
    if not d:
        return False
    return d >= REFLEX_BIRTH



def _sections(text: str) -> List[Tuple[str, str]]:
    """把 markdown 切成小节：返回 [(标题, 正文)]。

    切分粒度 = **任意层级**的标题（`#`…`######`）。
    为什么这么切：反射 R2 的原文是「**同段**必有分层表」——「段」必须是
    一个**人能一眼看完**的块；按任意标题切 ⇒ 标题本身也是块的一部分。
    """
    out: List[Tuple[str, str]] = []
    title = "(前言)"
    buf: List[str] = []
    for line in text.splitlines():
        if re.match(r"^#{1,6}\s", line):
            out.append((title, "\n".join(buf)))
            title, buf = line.strip(), []
        else:
            buf.append(line)
    out.append((title, "\n".join(buf)))
    return out


def _tables(text: str) -> List[Tuple[str, List[str], int]]:
    """抽出 markdown 表格：返回 [(表头行, 数据行列表, 表头行行号)]。

    只认**真表格**（表头下一行是 `|---|` 分隔行）——避免把正文里的
    竖线排版误当表格。
    """
    out: List[Tuple[str, List[str], int]] = []
    lines = text.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        if (
            line.strip().startswith("|")
            and i + 1 < len(lines)
            and re.match(r"^\s*\|[\s:|-]+\|\s*$", lines[i + 1])
        ):
            header = line
            body: List[str] = []
            j = i + 2
            while j < len(lines) and lines[j].strip().startswith("|"):
                body.append(lines[j])
                j += 1
            out.append((header, body, i + 1))
            i = j
        else:
            i += 1
    return out


def _cells(row: str) -> List[str]:
    """拆表格行成单元格（去掉首尾空单元格与 `---` 分隔行）。"""
    parts = [c.strip() for c in row.strip().strip("|").split("|")]
    return parts


def _header_has(header: str, words: Iterable[str]) -> int:
    """表头里命中任一关键词则返回该列下标，否则 -1。"""
    cells = _cells(header)
    for idx, cell in enumerate(cells):
        for w in words:
            if w in cell:
                return idx
    return -1


def _blocks(text: str) -> List[str]:
    """把 markdown 切成「块」：表格行各自成块，列表项与其续行同块。

    为什么需要块：R5 要判「数字与它的**出处**是不是同一段」。
    段 = 视觉上的一行/一条列表项（**不是**整篇文档，也不是整节）。
    """
    out: List[str] = []
    cur: List[str] = []
    for line in text.splitlines():
        if not line.strip():
            if cur:
                out.append("\n".join(cur))
                cur = []
            continue
        if re.match(r"^\s*([-*+]\s|\d+[.)]\s|\|)", line) and cur:
            out.append("\n".join(cur))
            cur = []
        cur.append(line)
    if cur:
        out.append("\n".join(cur))
    return out


class Result:
    """一条判据的结果。"""

    def __init__(self, rid: str, title: str, ok: bool, evidence: str,
                 fixes: Optional[List[str]] = None,
                 advisory: Optional[List[str]] = None) -> None:
        self.id = rid
        self.title = title
        self.ok = ok
        self.evidence = evidence
        self.fixes = fixes or []
        self.advisory = advisory or []

    @property
    def verdict(self) -> str:
        return "PASS" if self.ok else "FAIL"

    def as_dict(self) -> Dict[str, Any]:
        return {
            "id": self.id,
            "title": self.title,
            "verdict": self.verdict,
            "evidence": self.evidence,
            "fixes": self.fixes,
            "advisory": self.advisory,
        }


# ════════════════════════════════════════════════════════════════════
# R1 —— 阻塞优先：「做不到」之前必须先有机制分层表
# ════════════════════════════════════════════════════════════════════

def check_r1(root: Path) -> Result:
    """R1 判据（机器）：**新**吸收文档里凡出现「拿不到/做不到」类结论的
    小节，同小节内必须有一张**分层表**（表头首列是「层」类词，且 ≥2 行数据）。

    为什么判「同小节」而不是「同文档」：反射 R2 的原文是「**同段**必有分层表」
    ⇒ 跨节的表救不了这一节的结论（「做不到」写在结论章、表在附录章 = 读者
    到写结论时仍然看不到「我到底试过哪几层」）。
    """
    adv: List[str] = []
    bad: List[str] = []
    debt = 0
    scanned = 0
    base = root / ABSORPTION_DIR
    if not base.is_dir():
        return Result("R1", "阻塞优先", False,
                      f"吸收文档目录不存在：{ABSORPTION_DIR}（环境不对，不放行）")
    for doc in sorted(base.glob("*.md")):
        text = doc.read_text(encoding="utf-8", errors="replace")
        is_new = _is_new_doc(doc, root)
        for title, body in _sections(text):
            # 触发词必须是**自己写的**失败结论；引述（「未取到」≠「无许可」）
            # 不算 ⇒ 否则纪律条文会被当成阻塞结论（假红）。
            if not any(_has_own_trigger(line) for line in body.splitlines()):
                continue
            scanned += 1
            layered = [t for t in _tables(body) if _is_layered_table(t[0])]
            has_rows = any(len(rows) >= 2 for _h, rows, _ln in layered)
            if not layered:
                if is_new:
                    bad.append(f"{doc.name} :: {title[:60]}")
                else:
                    debt += 1
            elif not has_rows:
                bad.append(f"{doc.name} :: {title[:60]}（有分层表但数据行 <2）")
    if debt:
        adv.append(
            f"反射诞生日（{REFLEX_BIRTH}）之前的文档有 {debt} 处「拿不到但无分层表」"
            f"⇒ 存量债，只报数不判红（要清就改文档，不要改本门）"
        )
    if bad:
        return Result(
            "R1", "阻塞优先", False,
            f"新吸收文档里 {len(bad)} 个小节出现「拿不到/做不到」却没有同段分层表"
            f"（本轮扫 {scanned} 个触发小节）",
            fixes=[f"给该小节补一张分层表：| 层 | 怎么试 | 结果 | 还能不能绕 |（每层一行）→ {b}"
                   for b in bad],
            advisory=adv,
        )
    return Result("R1", "阻塞优先", True,
                  f"新吸收文档的 {scanned} 个「拿不到/做不到」小节都带同段分层表",
                  advisory=adv)


# ════════════════════════════════════════════════════════════════════
# R2 —— 机制必逐层验：分层表每层三字段齐全
# ════════════════════════════════════════════════════════════════════

def check_r2(root: Path) -> Result:
    """R2 判据（机器）：每一张**分层表**的**每一行**都必须三字段齐全 ——
    「怎么试」/「结果」/「还能不能绕」（表头可用同义词）。

    为什么逐行判：反射 R2 的原文是「每层：怎么试、结果是什么、还能不能绕」
    ⇒ 字段是**每层**的，不是整张表的（一张表里有的层写了绕法、有的没写 = 没写）。
    """
    adv: List[str] = []
    bad: List[str] = []
    tables_seen = 0
    base = root / ABSORPTION_DIR
    if not base.is_dir():
        return Result("R2", "机制必逐层验", False,
                      f"吸收文档目录不存在：{ABSORPTION_DIR}（环境不对，不放行）")
    for doc in sorted(base.glob("*.md")):
        text = doc.read_text(encoding="utf-8", errors="replace")
        if not _is_new_doc(doc, root):
            continue
        for header, rows, lineno in _tables(text):
            if not _is_layered_table(header):
                continue
            tables_seen += 1
            idx = {name: _header_has(header, words) for name, words in R2_FIELDS}
            missing_cols = [name for name, col in idx.items() if col < 0]
            if missing_cols:
                bad.append(f"{doc.name}:{lineno} 分层表缺列 {'/'.join(missing_cols)}"
                           f"（表头：{header.strip()[:70]}）")
                continue
            for r_i, row in enumerate(rows, 1):
                cells = _cells(row)
                empties = [name for name, col in idx.items()
                           if col >= len(cells) or not cells[col].strip()
                           or set(cells[col].strip()) <= {"-", ":"}]
                if empties:
                    bad.append(f"{doc.name}:{lineno} 分层表第 {r_i} 行字段空：{'/'.join(empties)}")
    if tables_seen == 0:
        # 真空通过是最典型的假绿 ⇒ 明确说出来，不计 PASS。
        return Result("R2", "机制必逐层验", False,
                      "范围内**没有任何分层表**可判 ⇒ 真空通过（结构上不可能失败）",
                      fixes=["先给新吸收文档补分层表（R1 是它的前置）"],
                  advisory=adv)
    if bad:
        return Result("R2", "机制必逐层验", False,
                      f"{tables_seen} 张分层表里 {len(bad)} 处字段不齐（缺列或某层某字段为空）",
                      fixes=bad, advisory=adv)
    return Result("R2", "机制必逐层验", True,
                  f"{tables_seen} 张分层表的三字段（怎么试/结果/还能不能绕）逐行齐全",
                  advisory=adv)


# ════════════════════════════════════════════════════════════════════
# R3 —— 能力带接线：「生产里谁调它？」
# ════════════════════════════════════════════════════════════════════

def _r3_call_sets(root: Path) -> Tuple[set, set, Dict[str, int]]:
    """扫全树 .rs，返回 (裸名调用集, 方法调用集, 名字→定义处数)。

    复用 `check_tool_entrypoints.parse_file`（它已经会**剔除测试模块**
    并识别裸名调用/方法调用）—— 不自己写第二份测试剔除逻辑
    （两份实现漂移是本仓反复踩的坑，见 `check_capability_liveness.py` 头注）。
    """
    try:
        from check_tool_entrypoints import parse_file  # noqa: WPS433
    except Exception as exc:  # noqa: BLE001
        raise RuntimeError(f"复用 check_tool_entrypoints.parse_file 失败：{exc!r}") from exc
    calls: set = set()
    mcalls: set = set()
    defs: Dict[str, int] = {}
    roots = [root / r for r in SCAN_ROOTS if (root / r).is_dir()]
    if not roots:  # 夹具仓：扫全部 .rs
        roots = [root]
    for base in roots:
        for path in sorted(base.rglob("*.rs")):
            try:
                text = path.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            for unit in parse_file(path, text, "core"):
                calls |= unit.calls
                mcalls |= unit.method_calls
                defs[unit.name] = defs.get(unit.name, 0) + 1
    return calls, mcalls, defs


def check_r3(root: Path) -> Result:
    """R3 判据（机器）：登记的每个新增能力符号，必须有 **≥1 个非测试调用点**。

    判据口径照抄反射原文（「`rg -c` 无截断计数 ≥ 1」＋「**调用点**才是证据」）：
    - 测试代码里的调用**不算**（`#[cfg(test)] mod tests` 整块被解析器剔除）。
    - 「有类型 + 有单测」不算接线。
    - 限定名（`Type::method`）只认**同名同型**的调用；方法语法（`x.m()`）
      在同名方法全树唯一时也算。
    """
    try:
        calls, mcalls, defs = _r3_call_sets(root)
    except RuntimeError as exc:
        return Result("R3", "能力带接线", False, str(exc))
    wired: List[str] = []
    unwired: List[str] = []
    for sym, why in R3_TARGETS:
        if "::" in sym:
            type_name, method = sym.rsplit("::", 1)
            # 限定名调用有两种写法：`Type::method(...)` 与带路径前缀的
            # `super::mod::Type::method(...)` ⇒ 解析器记的是**完整链**
            # ⇒ 认「结尾匹配」才算数（2026-10-21 实测：此前只认精确相等，
            #    而生产代码写的是带 `super::` 前缀的形式 ⇒ 真实调用被误判成零调用）。
            hit = sym in calls or any(c.endswith("::" + sym) for c in calls)
            if not hit and method in mcalls and defs.get(method, 0) == 1:
                hit = True  # 方法语法调用 + 全树同名方法唯一 ⇒ 只能它
        else:
            # 裸名：直接调用直接采信；**方法语法**调用要求全树同名定义唯一
            # （否则「另一个类型上的同名方法」会把零调用能力伪装成已接线
            #  ⇒ 假绿；advisory 里承诺的「同名唯一才采信」在这里兑现）。
            hit = sym in calls or (sym in mcalls and defs.get(sym, 0) == 1)
        (wired if hit else unwired).append(sym)
    adv = [
        "本门只看**直接**调用点：函数指针 / trait 对象 / 宏展开的间接调用不在射程内"
        "（既有门 `check_capability_liveness.py` 同一口径）",
        "限定名目标只认**同名同型**的调用；方法语法调用仅在同名方法全树唯一时采信"
        "⇒ 存在同名方法时可能**漏判**（漏判方向是安全侧：不会误报红）",
    ]
    if unwired:
        notes = {s: w for s, w in R3_TARGETS}
        return Result(
            "R3", "能力带接线", False,
            f"{len(unwired)}/{len(R3_TARGETS)} 个登记能力**零非测试调用点**"
            f"（已接线：{', '.join(wired) if wired else '无'}）",
            fixes=[f"{s} —— {notes[s]} ⇒ 接线到生产路径，或从登记清单里退场"
                   for s in unwired],
            advisory=adv,
        )
    return Result("R3", "能力带接线", True,
                  f"{len(R3_TARGETS)} 个登记能力都有 ≥1 个非测试调用点",
                  advisory=adv)


# ════════════════════════════════════════════════════════════════════
# R4 —— 失败可区分：守卫 + 变异证据（门自己跑变异）
# ════════════════════════════════════════════════════════════════════

def _run_selftest(script: Path, timeout: int = 300) -> int:
    """跑脚本的 `--selftest`，返回退出码（不抛异常）。"""
    try:
        proc = subprocess.run(
            [sys.executable, str(script), "--selftest"],
            capture_output=True, text=True, timeout=timeout,
            cwd=str(script.parent),
        )
    except subprocess.TimeoutExpired:
        return 99
    return proc.returncode


def _ops_copy(dest: Path) -> Path:
    """把 ops 目录整份拷到临时目录（脚本之间有同族 import ⇒ 必须整份拷）。

    变异探针**只在临时副本**上做：仓规「变异探针不得在工作树里停留」
    （他窗随时可能提交 ⇒ 探针会被提交进主干）。
    """
    shutil.copytree(OPS_DIR, dest, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    return dest


def check_r4(root: Path) -> Result:
    """R4 判据（机器）：每个外部依赖脚本必须
    ① `--selftest` 当前全绿；② **变异证据**：摘掉守卫后自检**必须变红**。

    ② 是反射 R4 的原文（「摘掉它 ⇒ 自检变红」）。门**自己做**变异：
    把 ops 目录拷到临时目录 → 改守卫 → 跑自检 → 看是否变红。
    ⇒ 守卫若不是承重墙（摘掉也不红），本门判红 —— 这正是「200 空体」那类
    静默失败的机械化拦截点。
    """
    tmp = Path(tempfile.mkdtemp(prefix="nt-reflex-r4-"))
    bad: List[str] = []
    details: List[str] = []
    try:
        ops = _ops_copy(tmp / "ops")
        for target in R4_TARGETS:
            name = target["script"]
            src = ops / name
            if not src.is_file():
                bad.append(f"{name}：脚本不存在（登记的守卫无从验证）")
                continue
            # ① 未变异时自检必须绿（否则「变红」没有意义）。
            rc = _run_selftest(src)
            if rc != 0:
                bad.append(f"{name}：`--selftest` 当前 rc={rc}（不是绿 ⇒ 守卫变异无意义）")
                continue
            # ② 变异：守卫摘掉 ⇒ 自检必须变红。
            text = src.read_text(encoding="utf-8")
            hits = text.count(target["guard"])
            if hits != 1:
                bad.append(
                    f"{name}：守卫片段命中 {hits} 次（要求恰好 1）"
                    f"⇒ 守卫已改名/已删，**变异证据失效**，需重做"
                )
                continue
            src.write_text(text.replace(target["guard"], target["replacement"]), encoding="utf-8")
            rc2 = _run_selftest(src)
            src.write_text(text, encoding="utf-8")
            if rc2 == 0:
                bad.append(
                    f"{name}：摘掉守卫「{target['guard'][:40]}」后 `--selftest` **仍绿**"
                    f" ⇒ 该守卫**不是承重墙**（要么被别的守卫遮蔽，要么没有测试钉它）"
                )
            else:
                details.append(f"{name}：变异后 selftest rc={rc2}（红 ⇒ 守卫承重）")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    adv = [
        "本门只验**登记的守卫**；脚本里其它未被登记的守卫没有变异证据"
        "⇒ 登记清单之外的失败形态仍是盲区",
    ]
    if bad:
        return Result("R4", "失败可区分", False,
                      f"{len(bad)}/{len(R4_TARGETS)} 个外部依赖的守卫缺变异证据",
                      fixes=bad, advisory=adv + details)
    return Result("R4", "失败可区分", True,
                  f"{len(R4_TARGETS)} 个外部依赖的守卫都有变异证据（摘掉 ⇒ 自检变红）",
                  advisory=adv + details)


# ════════════════════════════════════════════════════════════════════
# R5 —— 数字只信干净检出
# ════════════════════════════════════════════════════════════════════

def check_r5(root: Path) -> Result:
    """R5 判据（机器）：交接件里引用的**共享树**测试通过数，必须**带出处**。

    口径（逐字对着反射自身的两处措辞）：
    - §9 R5 行「自查方式：复算记录进交接件」⇒ **文档级**必须有干净检出复算出处
      （干净检出 / `worktree add` / 隔离 target / 独立 target / 复算）。
    - §5 R5 正文「主树数字只能当**参考**」⇒ 数字所在段若标了「主工作树/主树」
      ⇒ 它是**已披露的参考数字**，允许（但若同段又自称权威 ⇒ 判红）。
    - 段里**既无**干净检出出处**也无**主树标注 ⇒ 数字来源不明 ⇒ 判红。

    触发：文档里出现 `N passed`（N ≥ 100 ⇒ 全量跑，受他窗 WIP 影响；**含千分位**写法）
      且同段提到共享树 crate 的测试命令。
    """
    adv: List[str] = []
    bad: List[str] = []
    local_missing = 0
    reference_only = 0
    checked = 0
    base = root / HANDOFF_GLOB
    if not base.is_dir():
        return Result("R5", "数字只信干净检出", False,
                      f"交接件目录不存在：{HANDOFF_GLOB}（环境不对，不放行）")
    for doc in sorted(base.rglob("handoff-*.md")):
        if not _is_new_doc(doc, root):
            continue
        text = doc.read_text(encoding="utf-8", errors="replace")
        if not (R5_NUMBER.search(text) and R5_SHARED_CMD.search(text)):
            continue
        checked += 1
        doc_clean = bool(R5_CLEAN_MARK.search(text))
        for block in _blocks(text):
            if not (R5_NUMBER.search(block) and R5_SHARED_CMD.search(block)):
                continue
            if R5_CLEAN_MARK.search(block):
                continue
            if R5_MAIN_MARK.search(block):
                if R5_AUTHORITY_MARK.search(block):
                    bad.append(f"{doc.name}：主树数字自称**权威** ⇒ 主树数字只能当参考（R5）")
                else:
                    reference_only += 1   # 已披露的参考数字 ⇒ 合规
                continue
            if doc_clean:
                local_missing += 1       # 文档级已过 ⇒ 段级缺口只报数
            else:
                bad.append(f"{doc.name}：数字既无**干净检出**出处，也无**主工作树**标注"
                           f" ⇒ 来源不明（读者会当权威）")
    if local_missing:
        adv.append(f"{local_missing} 段数字没在**同段**写出处（文档级已过 ⇒ 只报数）")
    if reference_only:
        adv.append(f"{reference_only} 段是**已披露的主树参考数字**（合规：主树数字只能当参考）")
    adv.append("本门只判**出处标没标**；数字是否**真的**来自干净检出，机器判不了")
    if bad:
        return Result("R5", "数字只信干净检出", False,
                      f"{len(bad)}/{checked} 份交接件里的共享树测试数来源不明或被当成权威",
                      fixes=bad, advisory=adv)
    return Result("R5", "数字只信干净检出", True,
                  f"{checked} 份引用共享树测试数的交接件，数字都带出处（干净检出复算或已披露的主树参考）",
                  advisory=adv)


# ════════════════════════════════════════════════════════════════════
# R6 —— 标记用文字（复用既有扫描器）
# ════════════════════════════════════════════════════════════════════

def _clean_tree(root: Path, tmp: Path) -> Optional[Path]:
    """把 **HEAD 已提交状态**导出到临时目录（= 干净检出，R5 的口径）。

    为什么不用主工作树：主工作树含他窗未提交的 WIP ⇒ 扫描结果**不可归因**
    （AGENTS.md：「数字只信干净检出」）。`git archive` 是**只读**的
    （不建 worktree、不碰 target/、不写仓内任何东西）。
    """
    if not (root / ".git").exists():
        return None
    dest = tmp / "clean"
    dest.mkdir(parents=True, exist_ok=True)
    try:
        arch = subprocess.run(["git", "-C", str(root), "archive", "HEAD"],
                               capture_output=True, timeout=180)
    except (OSError, subprocess.TimeoutExpired):
        return None
    if arch.returncode != 0:
        return None
    tar = subprocess.run(["tar", "-x", "-C", str(dest)], input=arch.stdout,
                         capture_output=True, timeout=300)
    if tar.returncode != 0:
        return None
    return dest


def check_r6(root: Path) -> Result:
    """R6 判据（机器）：注释里不得有装饰符号（…）。

    复用既有扫描器 `nt_decor_noise.py --scan`（**不重造**：他窗已落地，
    且它按语言精确定位注释区、字符串字面量不误判）。
    口径 = **干净检出（HEAD）** 的棘轮结果 ⇒ 数字只信干净检出（R5）。
    主工作树的扫描结果另外作为 advisory 报出（不可归因）。
    """
    scanner = OPS_DIR / "nt_decor_noise.py"
    if not scanner.is_file():
        return Result("R6", "标记用文字", False,
                      f"缺扫描器 {scanner}（环境不对，不放行也不误判）")
    tmp = Path(tempfile.mkdtemp(prefix="nt-reflex-r6-"))
    try:
        clean = _clean_tree(root, tmp)
        scope = clean if clean is not None else root
        scope_note = "干净检出（HEAD）" if clean is not None else "当前工作树（非 git 仓或导出失败）"
        proc = subprocess.run(
            [sys.executable, str(scanner), "--scan", "--root", str(scope)],
            capture_output=True, text=True, timeout=600,
        )
        out = proc.stdout
        if proc.returncode == 0:
            return Result("R6", "标记用文字", True,
                          f"{scope_note}：注释里无装饰符号（棘轮 0 新增）",
                          advisory=["扫描器 nt_decor_noise.py 的存量清单是**棘轮**（只许收缩）"])
        # 抽取违规清单（扫描器第一段输出）⇒ 给出可指认的证据。
        offenders = [ln.strip() for ln in out.splitlines()
                     if ln.startswith("  ") and "处:" in ln]
        fixes = [o for o in offenders]
        regress = [ln.strip() for ln in out.splitlines() if "⇒ 新增 ⇒ 判红" in ln]
        return Result(
            "R6", "标记用文字", False,
            f"{scope_note}：{len(offenders)} 个文件有装饰符号"
            f"（其中棘轮新增 {len(regress)} 个）",
            fixes=fixes + regress,
            advisory=["修法：`python3 plugins/scripts/ops/nt_decor_noise.py --clean --apply`"
                      "（只动注释，不动字符串字面量）"],
        )
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


# ════════════════════════════════════════════════════════════════════
# R7 —— 断言可推导
# ════════════════════════════════════════════════════════════════════

def check_r7(root: Path) -> Result:
    """R7 判据（机器）：**精确值**数值断言（`assert_eq!(expr, 0.8)` 这类）
    附近必须有**推导标注**。

    为什么只判「精确值」：
    - 关系式断言（`>` `<` `>=` `<=`）**就是**反射要的「写关系」⇒ 不判。
    - 平凡值（0.0 / 1.0 / -1.0 / 0.5）多是「必须为 0/满值」的边界 ⇒ 不判。
    ⇒ 剩下的是「拍脑袋的期望值」——反射 R7 原文点名的那一类。
    """
    adv: List[str] = []
    bad: List[str] = []
    scanned = 0
    trivial = {"0.0", "1.0", "-1.0", "0.5"}
    for rel, why in R7_FILES:
        path = root / rel
        if not path.is_file():
            bad.append(f"{rel}：文件不存在（登记范围失效）")
            continue
        scanned += 1
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        for i, line in enumerate(lines, 1):
            if "assert_eq!" not in line:
                continue
            m = re.search(r"assert_eq!\s*\((.*)\)", line)
            if not m:
                continue
            lits = re.findall(r"(?<![\w.])-?\d+\.\d+(?![\w.])", m.group(1))
            if not lits or all(x in trivial for x in lits):
                continue
            ctx = "\n".join(lines[max(0, i - 7):i])
            if not R7_DERIVATION_MARK.search(ctx):
                bad.append(f"{rel}:{i} 精确值断言无推导标注 → {line.strip()[:80]}")
    adv.append("本门只判**标注在不在**；推导的数值**对不对**机器判不了"
               "（对照 LESSONS §7：1.5 倍与 2 倍那类错误只有复算能抓）")
    if bad:
        return Result("R7", "断言可推导", False,
                      f"{len(bad)} 处精确值数值断言缺推导标注（扫 {scanned} 个文件）",
                      fixes=bad, advisory=adv)
    return Result("R7", "断言可推导", True,
                  f"{scanned} 个登记文件里的精确值断言都带推导标注", advisory=adv)


# ════════════════════════════════════════════════════════════════════
# R8 —— 差异要标注
# ════════════════════════════════════════════════════════════════════

def check_r8(root: Path) -> Result:
    """R8 判据（机器）：登记的语料文档若同时出现**两套讲义变量集**，
    必须带「待校准/版本差异」标注（不擅自调和）。

    为什么用「两套变量集都出现」做触发：反射 R8 的对象是**语料之间的不一致**。
    机械可判的形态就是「同一个概念有两套取值」⇒ 这里锚定反射原文点名的
    那一对（LESSONS §8：《遗忘创造》S/D/Z/I/C/Γ vs《识海工程拆解》S/D/R/E/C/I）。
    """
    adv: List[str] = []
    bad: List[str] = []
    scanned = 0
    for rel, why in R8_FILES:
        path = root / rel
        if not path.is_file():
            bad.append(f"{rel}：文件不存在（登记范围失效）")
            continue
        scanned += 1
        text = path.read_text(encoding="utf-8", errors="replace")
        present = [p for p in R8_VARSETS if p.search(text)]
        if len(present) < 2:
            continue  # 只有一套 ⇒ 没有「不一致」可标
        if not R8_MARK.search(text):
            bad.append(f"{rel}：同时出现两套讲义变量集，却没有「待校准/版本差异」标注")
    adv.append("本门只判**标注在不在**；标注是否诚实（「真的不擅自统一了」）机器判不了")
    if bad:
        return Result("R8", "差异要标注", False,
                      f"{len(bad)} 处语料不一致没有「待校准/版本差异」标注",
                      fixes=bad, advisory=adv)
    return Result("R8", "差异要标注", True,
                  f"{scanned} 个登记文档的语料不一致都带「待校准/版本差异」标注",
                  advisory=adv)


# ════════════════════════════════════════════════════════════════════
# 汇总
# ════════════════════════════════════════════════════════════════════

CHECKS = (
    ("R1", "阻塞优先", check_r1),
    ("R2", "机制必逐层验", check_r2),
    ("R3", "能力带接线", check_r3),
    ("R4", "失败可区分", check_r4),
    ("R5", "数字只信干净检出", check_r5),
    ("R6", "标记用文字", check_r6),
    ("R7", "断言可推导", check_r7),
    ("R8", "差异要标注", check_r8),
)


def run_all(root: Path) -> List[Result]:
    results: List[Result] = []
    for rid, title, fn in CHECKS:
        try:
            results.append(fn(root))
        except Exception as exc:  # noqa: BLE001
            # 判据自身崩了 ⇒ 报「无法判定」，**不**当成通过（假绿的另一种形状）。
            results.append(Result(rid, title, False,
                                  f"判据执行异常，无法判定：{exc!r}"))
    return results


def _print_results(results: List[Result], as_json: bool) -> int:
    failed = [r for r in results if not r.ok]
    if as_json:
        print(json.dumps({
            "gate": "nt_reflex_gate",
            "results": [r.as_dict() for r in results],
            "machine_total": len(results),
            "machine_pass": len(results) - len(failed),
            "machine_fail": len(failed),
        }, ensure_ascii=False, indent=2))
        return 1 if failed else 0

    print("=== nt_reflex_gate —— 八条反射的可执行判据 ===")
    print("反射原文：docs/architecture/lessons/LESSONS-2026-10-21-blocked-is-a-tool-defect.md §1–§9")
    print("机制化方案：docs/architecture/evolution/EVOLUTION-ROADMAP-2026-10-21-crystal-self-sustaining.md §3")
    print("本门说明：docs/architecture/REFLEX-MECHANIZATION-2026-10-21.md")
    print()
    for r in results:
        print(f"{r.id} {r.title}  —— {r.verdict}")
        print(f"   证据：{r.evidence}")
        for f in r.fixes:
            print(f"   ✗ {f}")
        for a in r.advisory:
            print(f"   [advisory] {a}")
        print()
    n_fail = len(failed)
    n_pass = len(results) - n_fail
    n_adv = sum(len(r.advisory) for r in results)
    print("=== 汇总 ===")
    print(f"机器判据 {len(results)} 条：PASS {n_pass} / FAIL {n_fail}")
    print(f"advisory {n_adv} 项（不计入 PASS 统计）")
    if n_fail:
        print("nt_reflex_gate: FAIL —— 上面的 ✗ 行是可指认、可修的缺口")
        return 1
    print("nt_reflex_gate: PASS —— 八条反射的结构性判据全部满足")
    return 0


# ════════════════════════════════════════════════════════════════════
# 自检：死/活两态 + **变异探针**（每个判据至少一个探针能让它变红）
# ════════════════════════════════════════════════════════════════════

def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _fixture_r1(root: Path, with_table: bool, full_cols: bool) -> None:
    """R1/R2 夹具：一份「有阻塞结论」的吸收文档。

    with_table=False ⇒ 没有分层表 ⇒ R1 必须判红。
    full_cols=False ⇒ 分层表缺「还能不能绕」列 ⇒ R2 必须判红。
    """
    table = ""
    if with_table:
        cols = "| 层 | 怎么试 | 结果 | 还能不能绕 |"
        if not full_cols:
            cols = "| 层 | 怎么试 | 结果 |"
        rows = [
            "| 挑战 | 匿名 curl | 挑战页 | 用真实浏览器 |",
            "| 预热 | 真实 Chrome 二访 | 成功 | 已解决 |",
        ]
        if not full_cols:
            rows = [
                "| 挑战 | 匿名 curl | 挑战页 |",
                "| 预热 | 真实 Chrome 二访 | 成功 |",
            ]
        table = "\n".join([cols, "|---|---|---|---|"] + rows) + "\n"
    _write(root / ABSORPTION_DIR / "ABSORPTION-FIXTURE-2026-10-20.md",
           "# 夹具\n\n## §1 缺口\n\n本批作品**未取到**，原因如下。\n\n" + table)


def _fixture_r3(root: Path, call_in_test: bool) -> None:
    """R3 夹具：一个能力 + 它的调用点。

    call_in_test=True ⇒ 调用点在 `#[cfg(test)] mod tests` 里 ⇒ R3 必须判红。
    """
    _write(root / "neotrix-core" / "src" / "fixture.rs",
           "pub fn fixture_capability() -> u8 {\n    7\n}\n")
    if call_in_test:
        _write(root / "neotrix-core" / "src" / "caller.rs",
               "#[cfg(test)]\nmod tests {\n    use super::fixture::fixture_capability;\n"
               "    #[test]\n    fn t() {\n        let _ = fixture_capability();\n    }\n}\n")
    else:
        _write(root / "neotrix-core" / "src" / "caller.rs",
               "use crate::fixture::fixture_capability;\n"
               "pub fn call_it() -> u8 {\n    fixture_capability()\n}\n")
        _write(root / "neotrix-core" / "src" / "fixture.rs",
               "pub mod fixture;\n")


def _fixture_r3_qualified(root: Path, call_in_test: bool) -> None:
    """R3 限定名夹具：能力是**类型上的方法**，生产代码用**带路径前缀**的限定调用。

    为什么单独造这个夹具（2026-10-21 实测）：解析器记的是**完整调用链**
    （`super::fixture::FixtureType::fixture_method`）⇒ 门若只认精确相等，
    真实存在的生产调用会被误判成「零调用」⇒ 这是一条**假红**方向的门缺陷。
    ⇒ 本夹具把两种写法都钉住：活态（限定调用在生产）判绿、死态（挪进
    `#[cfg(test)]`）判红。
    """
    _write(root / "neotrix-core" / "src" / "fixture.rs",
           "pub struct FixtureType;\n"
           "impl FixtureType {\n"
           "    pub fn fixture_method() -> u8 {\n        7\n    }\n}\n")
    if call_in_test:
        _write(root / "neotrix-core" / "src" / "caller.rs",
               "#[cfg(test)]\nmod tests {\n"
               "    use super::fixture::FixtureType;\n"
               "    #[test]\n    fn t() {\n"
               "        let _ = super::fixture::FixtureType::fixture_method();\n"
               "    }\n}\n")
    else:
        _write(root / "neotrix-core" / "src" / "caller.rs",
               "use super::fixture::FixtureType;\n"
               "pub fn call_it() -> u8 {\n"
               "    super::fixture::FixtureType::fixture_method()\n"
               "}\n")


def _fixture_r3_method(root: Path, duplicate: bool) -> None:
    """R3 方法语法夹具：唯一方法名 ⇒ 采信；同名方法两处 ⇒ 门无法归属 ⇒ 判红。

    为什么单独造这个夹具（2026-10-21 实测）：裸名目标原先只判
    「方法语法调用出现过」⇒ 另一个类型上的**同名方法**会把零调用能力
    伪装成已接线（假绿）。⇒ 门现在要求「全树同名定义唯一」才采信。
    """
    _write(root / "neotrix-core" / "src" / "fixture_a.rs",
           "pub struct FixtureA;\n"
           "impl FixtureA {\n"
           "    pub fn lens_mark(&self) -> u8 {\n        1\n    }\n}\n")
    if duplicate:
        _write(root / "neotrix-core" / "src" / "fixture_b.rs",
               "pub struct FixtureB;\n"
               "impl FixtureB {\n"
               "    pub fn lens_mark(&self) -> u8 {\n        2\n    }\n}\n")
    _write(root / "neotrix-core" / "src" / "caller.rs",
           "pub struct Caller;\n"
           "pub fn call_it(a: &Caller) -> u8 {\n"
           "    a.lens_mark()\n"
           "}\n")


def _fixture_r4(root: Path, guard_present: bool) -> None:
    """R4 夹具：一个带守卫 + `--selftest` 的小脚本。

    guard_present=False ⇒ 守卫是 no-op ⇒ 变异探针（把 raise 换成 pass）
    不会让自检变红 ⇒ R4 必须判红。
    """
    body = "        raise ValueError('空结果')\n" if guard_present else "        pass  # 守卫已失效\n"
    _write(root / "ops" / "sample.py",
           "#!/usr/bin/env python3\nimport sys\n\n"
           "def parse(text):\n"
           "    if not text.strip():\n" + body +
           "    return [text]\n\n"
           "def selftest() -> int:\n"
           "    ok = 0\n"
           "    try:\n"
           "        parse('   ')\n"
           "        print('  [FAIL] 空输入居然没报错')\n"
           "    except ValueError:\n"
           "        print('  [PASS] 空输入被拒')\n"
           "        ok = 1\n"
           "    return 0 if ok else 1\n\n"
           "if __name__ == '__main__':\n"
           "    sys.exit(selftest())\n")


def _fixture_r5(root: Path, with_provenance: bool) -> None:
    """R5 夹具：一份引用共享树测试数的交接件。

    with_provenance=False ⇒ 没有干净检出出处 ⇒ R5 必须判红。
    """
    prov = "（干净检出复算，隔离 target 目录）" if with_provenance else ""
    _write(root / HANDOFF_GLOB / "2026-10" / "handoff-FIXTURE-2026-10-21.md",
           "# 夹具交接件\n\n"
           "- `cargo test -p neotrix --lib` → **14386 passed / 0 failed**" + prov + "\n")


def _fixture_r6(root: Path, with_decor: bool) -> None:
    """R6 夹具：带装饰符号 / 不带的 .rs 注释。"""
    deco = "⛔ 禁止这么做" if with_decor else "禁止这么做"
    _write(root / "neotrix-core" / "src" / "fixture.rs",
           "// " + deco + "\npub fn f() {}\n")


def _fixture_r7(root: Path, with_derivation: bool) -> None:
    """R7 夹具：精确值数值断言（带/不带推导注释）。"""
    comment = "// 推导：权重 0.8 ⇒ 期望值 0.8\n" if with_derivation else ""
    rel = R7_FILES[0][0]
    _write(root / rel,
           "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {\n"
           + comment +
           "        assert_eq!(score(), 0.8);\n    }\n}\n"
           "fn score() -> f64 { 0.8 }\n")


def _fixture_r8(root: Path, with_mark: bool) -> None:
    """R8 夹具：两套讲义变量集（带/不带「版本差异」标注）。"""
    mark = "\n### 3.1 一处讲义自身的版本差异（诚实记录，别当矛盾）\n" if with_mark else ""
    tail = "\n⇒ 不把版本差异当矛盾，也不擅自调和。\n" if with_mark else ""
    _write(root / R8_FILES[0][0],
           "# 夹具蒸馏\n" + mark +
           "- 《遗忘创造》：S / D / Z / I / C / Γ\n"
           "- 《识海工程拆解》：S / D / R / E / C / I\n" + tail)


def _selftest() -> int:
    """合成夹具自检：每个判据跑**活态**（必须判绿）与**死态**（必须判红）。

    死态就是**变异探针**：把夹具改成「违反该判据」的样子，门必须变红。
    ⇒ 门若在死态仍绿 ⇒ 判据结构上不可能失败 ⇒ 报红（不许放行）。
    """
    cases: List[Tuple[str, bool, str]] = []

    def case(name: str, ok: bool, detail: str = "") -> None:
        cases.append((name, ok, detail))

    def with_fixture(builder, *args):
        tmp = Path(tempfile.mkdtemp(prefix="nt-reflex-self-"))
        try:
            builder(tmp, *args)
            return tmp
        except Exception:
            shutil.rmtree(tmp, ignore_errors=True)
            raise

    # ── R1：活态（有分层表）绿 / 死态（无分层表）红 ──
    try:
        tmp = with_fixture(_fixture_r1, True, True)
        r = check_r1(tmp)
        case("R1 活态：带分层表的「拿不到」段判绿", r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)

        tmp = with_fixture(_fixture_r1, False, True)
        r = check_r1(tmp)
        case("R1 死态（变异探针：抽掉分层表）判红", not r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)
    except Exception as exc:  # noqa: BLE001
        case("R1 夹具", False, f"异常 {exc!r}")

    # ── R2：活态（三字段齐全）绿 / 死态（缺「还能不能绕」列）红 ──
    try:
        tmp = with_fixture(_fixture_r1, True, True)
        r = check_r2(tmp)
        case("R2 活态：三字段齐全的分层表判绿", r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)

        tmp = with_fixture(_fixture_r1, True, False)
        r = check_r2(tmp)
        case("R2 死态（变异探针：删掉「还能不能绕」列）判红", not r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)
    except Exception as exc:  # noqa: BLE001
        case("R2 夹具", False, f"异常 {exc!r}")

    # ── R3：活态（生产调用点）绿 / 死态（调用点只在测试里）红 ──
    try:
        # 判据用的是**登记清单**（R3_TARGETS），夹具里放的是 fixture_capability
        # ⇒ 自检里临时把登记换成夹具符号。
        # 必须改**本模块的 globals**（脚本以 `__main__` 运行时，
        #    `import nt_reflex_gate` 会拿到**第二份副本** ⇒ 改了不生效，
        #    自检会「假红」——这正是 LESSONS L9「照抄屏幕」的同类坑）。
        old_targets = globals()["R3_TARGETS"]
        try:
            globals()["R3_TARGETS"] = (("fixture_capability", "夹具符号"),)
            tmp = with_fixture(_fixture_r3, False)
            r = check_r3(tmp)
            case("R3 活态：生产代码里有调用点判绿", r.ok, r.evidence)
            shutil.rmtree(tmp, ignore_errors=True)

            tmp = with_fixture(_fixture_r3, True)
            r = check_r3(tmp)
            case("R3 死态（变异探针：调用点挪进 #[cfg(test)]）判红", not r.ok, r.evidence)
            shutil.rmtree(tmp, ignore_errors=True)

            # 限定名方向（2026-10-21）：解析器把调用记成**完整路径链**
            # （`super::fixture::FixtureType::fixture_method`）⇒ 门若只做精确相等，
            # 真实生产调用会被误判零调用（假红方向）。本例钉住结尾匹配这一支。
            globals()["R3_TARGETS"] = (("fixture_method", "夹具类型方法"),)
            tmp = with_fixture(_fixture_r3_qualified, False)
            r = check_r3(tmp)
            case("R3 活态：限定名调用（带路径前缀）判绿", r.ok, r.evidence)
            shutil.rmtree(tmp, ignore_errors=True)

            tmp = with_fixture(_fixture_r3_qualified, True)
            r = check_r3(tmp)
            case("R3 死态（变异探针：限定名调用挪进 #[cfg(test)]）判红", not r.ok, r.evidence)
            shutil.rmtree(tmp, ignore_errors=True)

            # 方法语法方向（2026-10-21）：裸名目标若只看「出现过方法调用」，
            # 另一个类型上的**同名方法**会把零调用能力伪装成已接线（假绿）
            # ⇒ 要求「全树同名定义唯一」才采信。
            globals()["R3_TARGETS"] = (("lens_mark", "夹具方法名"),)
            tmp = with_fixture(_fixture_r3_method, False)
            r = check_r3(tmp)
            case("R3 活态：方法语法调用且同名定义唯一 ⇒ 判绿", r.ok, r.evidence)
            shutil.rmtree(tmp, ignore_errors=True)

            tmp = with_fixture(_fixture_r3_method, True)
            r = check_r3(tmp)
            case("R3 死态（变异探针：同名方法两处 ⇒ 无法归属）判红", not r.ok, r.evidence)
            shutil.rmtree(tmp, ignore_errors=True)
        finally:
            globals()["R3_TARGETS"] = old_targets
    except Exception as exc:  # noqa: BLE001
        case("R3 夹具", False, f"异常 {exc!r}")

    # ── R4：活态（守卫承重）绿 / 死态（守卫是 no-op）红 ──
    try:
        old_targets = globals()["R4_TARGETS"]
        old_ops = globals()["OPS_DIR"]
        try:
            globals()["R4_TARGETS"] = ({
                "script": "sample.py",
                "guard": "raise ValueError('空结果')",
                "replacement": "pass  # 变异探针",
                "why": "夹具",
            },)
            tmp = with_fixture(_fixture_r4, True)
            globals()["OPS_DIR"] = tmp / "ops"
            r = check_r4(tmp)
            case("R4 活态：摘掉守卫后自检变红 ⇒ 判绿", r.ok, r.evidence)
            shutil.rmtree(tmp, ignore_errors=True)

            tmp = with_fixture(_fixture_r4, False)
            globals()["OPS_DIR"] = tmp / "ops"
            r = check_r4(tmp)
            case("R4 死态（变异探针：守卫是 no-op，摘掉也不红）判红", not r.ok, r.evidence)
            shutil.rmtree(tmp, ignore_errors=True)
        finally:
            globals()["R4_TARGETS"] = old_targets
            globals()["OPS_DIR"] = old_ops
    except Exception as exc:  # noqa: BLE001
        case("R4 夹具", False, f"异常 {exc!r}")

    # ── R5：活态（有干净检出出处）绿 / 死态（无出处）红 ──
    try:
        tmp = with_fixture(_fixture_r5, True)
        r = check_r5(tmp)
        case("R5 活态：数字带干净检出出处判绿", r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)

        tmp = with_fixture(_fixture_r5, False)
        r = check_r5(tmp)
        case("R5 死态（变异探针：抽掉干净检出出处）判红", not r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)
    except Exception as exc:  # noqa: BLE001
        case("R5 夹具", False, f"异常 {exc!r}")

    # ── R6：活态（无装饰符号）绿 / 死态（有装饰符号）红 ──
    try:
        tmp = with_fixture(_fixture_r6, False)
        r = check_r6(tmp)
        case("R6 活态：注释无装饰符号判绿", r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)

        tmp = with_fixture(_fixture_r6, True)
        r = check_r6(tmp)
        case("R6 死态（变异探针：注释里放一个装饰符号）判红", not r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)
    except Exception as exc:  # noqa: BLE001
        case("R6 夹具", False, f"异常 {exc!r}")

    # ── R7：活态（有推导标注）绿 / 死态（无推导标注）红 ──
    try:
        tmp = with_fixture(_fixture_r7, True)
        r = check_r7(tmp)
        case("R7 活态：精确值断言带推导标注判绿", r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)

        tmp = with_fixture(_fixture_r7, False)
        r = check_r7(tmp)
        case("R7 死态（变异探针：删掉推导注释）判红", not r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)
    except Exception as exc:  # noqa: BLE001
        case("R7 夹具", False, f"异常 {exc!r}")

    # ── R8：活态（有「版本差异」标注）绿 / 死态（无标注）红 ──
    try:
        tmp = with_fixture(_fixture_r8, True)
        r = check_r8(tmp)
        case("R8 活态：语料不一致带「版本差异」标注判绿", r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)

        tmp = with_fixture(_fixture_r8, False)
        r = check_r8(tmp)
        case("R8 死态（变异探针：删掉「版本差异」标注）判红", not r.ok, r.evidence)
        shutil.rmtree(tmp, ignore_errors=True)
    except Exception as exc:  # noqa: BLE001
        case("R8 夹具", False, f"异常 {exc!r}")

    print("=== nt_reflex_gate --selftest ===")
    failed = 0
    for name, ok, detail in cases:
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}" + (f"  —— {detail}" if detail else ""))
        if not ok:
            failed += 1
    print(f"=== {len(cases) - failed}/{len(cases)} 通过 ===")
    return 1 if failed else 0


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="八条反射的可执行判据门")
    ap.add_argument("--selftest", action="store_true",
                    help="合成夹具自检（死/活两态 + 变异探针）")
    ap.add_argument("--json", action="store_true", help="机器可读输出")
    ap.add_argument("--root", default=str(REPO), help="仓根（默认脚本所在仓）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    root = Path(args.root).expanduser().resolve()
    if not root.is_dir():
        print(f"nt_reflex_gate: 仓根不存在 {root}", file=sys.stderr)
        return 2
    if not (root / "plugins" / "scripts" / "ops").is_dir():
        print(f"nt_reflex_gate: {root} 不像仓根（缺 plugins/scripts/ops）", file=sys.stderr)
        return 2
    return _print_results(run_all(root), args.json)


if __name__ == "__main__":
    raise SystemExit(main())
