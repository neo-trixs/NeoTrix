#!/usr/bin/env python3
"""nt_mapgen — 全域精细 code map 生成器.

扫描全部源码根, 输出 `.project-map/codemap.json`:
  files[]: {path, lang, loc, area, tree, tags, modpath, items[]}
  roots[]: 每个根的统计 {root, files, loc}
  meta: {generated_at, tool, schema, files, coverage: {...}}
  （2026-10-10 订正：旧文档写 files[] 含 layer/bins、area 含 tauri/frontend
  等——实现从未写过这些字段，以本 docstring 为准。）

area 划分（实现为准）: 以 `tree` 字段分叉（layered/second-tree/crate/…），
  层归属另存多值 `tags[]`；`area` 为粗分根名。
modpath: Rust crate:: 路径推导 (Cargo.toml package 名 + 相对路径)。
items: pub struct/enum/trait/fn/mod/type (+ TS: export function/class/const/
       interface/type/enum)。只读不写，零依赖。

用法: python3 plugins/scripts/ops/nt_mapgen.py [--root .] [--out .project-map/codemap.json]
"""
import json
import os
import re
import sys
from datetime import datetime, timezone

RS_ITEM = re.compile(
    r"^\s*pub\s+(?:unsafe\s+)?(struct|enum|trait|fn|mod|type|const|static)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
# pub 之外的可见性也要收（bugfix 2026-09-29）：
# 旧版只认 `pub`，漏掉 `pub(crate)` / `pub(super)`，而 neotrix-core 大量用
# `pub(crate)`。同时收 `async fn` 与裸 `fn`（fn 的名字要给 nt_locate 定位用）。
RS_ITEM_ANY = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?"
    r"(?:unsafe\s+)?(struct|enum|trait|fn|mod|type|const|static)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
RS_MOD = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)")
RS_IMPL = re.compile(r"^\s*impl(?:\s*<[^>]*>)?\s+([A-Za-z_][A-Za-z0-9_:<>, ]*)")
RS_USE = re.compile(r"^\s*(?:pub\s+)?use\s+([A-Za-z_][A-Za-z0-9_:]*)")
TS_ITEM = re.compile(
    r"^\s*export\s+(?:default\s+)?(function|class|const|interface|type|enum)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
PY_ITEM = re.compile(r"^\s*(?:async\s+)?(?:def|class)\s+([A-Za-z_][A-Za-z0-9_]*)")
CARGO_NAME = re.compile(r'^\s*name\s*=\s*"([^"]+)"')

# 硬跳过：确属生成物/依赖目录，任何情况下都不进。
HARD_SKIP_DIRS = {"target", ".git", "node_modules", "thirdparty", "__pycache__",
                  ".venv", "dist", ".next", "coverage"}
# 软跳过：名字像 JS/ML 生成物，但**本仓存在同名 Rust 源码目录**：
#   neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/   （gasp.rs 等 3 个 .rs）
#   neotrix-core/src/l2_perception/nt_world/asset_map/models/   （mod.rs）
# 2026-10-10：原先二者都在硬跳列表里，导致 codemap 静默漏掉 4 个**已跟踪**源码文件，
# 连带 CODE-TOPOLOGY.md 的层级计数偏低（l5_cognition 少 3、l2_perception 少 1）。
# 改为：目录内若直接含任何源码文件则仍然下探，只对真正空的生成物目录跳过。
SOFT_SKIP_DIRS = {"build", "models"}
SKIP_FILES = {"Cargo.lock"}
LANGS = {".rs": "rs", ".ts": "ts", ".tsx": "tsx", ".js": "js", ".jsx": "jsx",
         ".py": "py", ".sh": "sh", ".md": "md", ".toml": "toml", ".yaml": "yaml",
         ".yml": "yml", ".json": "json", ".sql": "sql", ".ron": "ron", ".nt": "nt",
         ".html": "html", ".css": "css", ".scss": "scss", ".vue": "vue"}

ROOT_AREAS = [
    # 顺序敏感：长前缀必须在短前缀之前（bugfix 2026-09-29）
    # 旧版把 ("crates", "crates") 排在 ("crates/neotrix-neobot", "neobot") 之前，
    # 使 neobot 条目永远匹配不到 —— 那行是死代码（注释说"只为让 area 可读"，
    # 实测 area 恒为 "crates"）。area_of() 从上往下首个命中即返回。
    ("neotrix-core/src", "neotrix-core"),
    ("neotrix-core/tests", "neotrix-core"),
    ("neotrix-core/benches", "neotrix-core"),
    ("neotrix-core/examples", "neotrix-core"),
    ("crates/neotrix-neobot", "neobot"),
    ("crates", "crates"),
    # 2026-09-28 修正 6 条死引用（`nt_scan_surface.py` 定位）：
    #   src-tauri/src          → 桌面端随 5c02e738 归档（599 files）
    #   src-tauri/frontend     → 同上
    #   src-tauri/frontend/src → 同上
    #   games                  → 随 2bbed32c 归档，现居 neotrix-archive/games/neotrix-guixu
    #   fuzz                   → 随 2bbed32c 归档，现居 neotrix-archive/fuzz
    #   ntos/src               → 该目录从来不存在（代码里的 "ntos" 只是普通词，
    #                            见 bin/nt_douyin_ingest.rs 等）
    # 2026-10-17 熔炼修正：sessions/ 已迁入 docs/sessions/（顶层不再有 sessions/），否则 nt_scan_surface.py 会把 "sessions" 判成 MISSING 面。
    ("sessions", "docs/sessions"),
    # 2026-10-14 迁移修正：`scripts/` 与 `skills/` 已搬进 `plugins/`（NTS-G09），
    # 工作树已无顶层 scripts/。旧前缀保留会静默把 plugins/* 判进 "other"。
    ("plugins/scripts", "scripts"),
    ("plugins/skills", "skills"),
    ("plugins", "plugins"),
    (".github", "workflows"),
    ("docs", "docs"),
]


def area_of(rel):
    for prefix, area in ROOT_AREAS:
        if rel == prefix or rel.startswith(prefix + "/"):
            return area, rel[len(prefix):].strip("/")
    return "other", rel


def layer_of(area, sub):
    tags = []
    m = re.search(r"(l[0-6]_[a-z_]+)", sub)
    if m:
        tags.append(m.group(1))
    parts = sub.split("/") if sub else []
    if area == "crates" and parts:
        tags.append("crate:" + parts[0])
    if area == "tauri" and parts and parts[0] == "commands":
        tags.append("tauri-cmd")
    if area == "tauri" and parts and parts[0] == "domain":
        tags.append("tauri-domain")
    if "/bin/" in sub or sub.startswith("bin/"):
        tags.append("bin")
    if "test" in sub.split("/"):
        tags.append("test")
    if "bench" in sub.split("/"):
        tags.append("bench")
    if area == "frontend":
        tags.append("app")
    return tags


# ── 2026-10-20：把「注释里有装饰符号」做成 per-file tag ──────────────
# 目的：让 codemap **机器可读地**标出「这个文件的注释还不干净」⇒
#   ① 谁读 codemap（nt_locate / 审计 / 未来工具）都能直接看到，不用另跑门；
#   ② 门 `nt-no-star-noise.sh` 的存量清单与本 tag 同源，不会两套口径。
#
# 只标**注释区**里的装饰符号（字符串字面量里的不是装饰，是内容）——
#    判据实现见 plugins/scripts/ops/nt_decor_noise.py（R-DECOR-1 / §17.12）。
#
# 性能：整轮 mapgen 实测 6.4s；本项给 .rs/.py/.sh/.mjs 逐文件跑一次词法扫描，
#    实测增量 < 2s（门全树扫描同量级）。
_DECOR_SCANNER = None


def _decor_scanner():
    """惰性加载 nt_decor_noise（失败则返回 None ⇒ 不标 tag，不崩生成器）。"""
    global _DECOR_SCANNER
    if _DECOR_SCANNER is None:
        try:
            import importlib.util as ilu
            here = os.path.dirname(os.path.abspath(__file__))
            spec = ilu.spec_from_file_location(
                "_nt_decor_noise", os.path.join(here, "nt_decor_noise.py"))
            mod = ilu.module_from_spec(spec)
            spec.loader.exec_module(mod)
            _DECOR_SCANNER = mod
        except Exception:
            _DECOR_SCANNER = False
    return _DECOR_SCANNER or None


def decor_tags(rel, text):
    """该文件注释里若还有装饰符号 ⇒ 加 tag `decor-noise`（可带处数）。"""
    if os.path.splitext(rel)[1].lower() not in (".rs", ".py", ".sh", ".mjs", ".js"):
        return []
    mod = _decor_scanner()
    if mod is None:
        return []
    try:
        hits = mod.find_decor_in_comments(text, rel)
    except Exception:
        return []
    return ["decor-noise:%d" % len(hits)] if hits else []


_cargo_cache = {}


def crate_name(root, d):
    if d in _cargo_cache:
        return _cargo_cache[d]
    name = None
    cur = d
    while True:
        mf = os.path.join(root, cur, "Cargo.toml")
        if os.path.isfile(mf):
            try:
                with open(mf, encoding="utf-8", errors="ignore") as fh:
                    in_pkg = False
                    for line in fh:
                        s = line.strip()
                        if s == "[package]":
                            in_pkg = True
                        elif s.startswith("[") and in_pkg:
                            break
                        elif in_pkg:
                            m = CARGO_NAME.match(line)
                            if m:
                                name = m.group(1)
                                break
                    if name:
                        break
            except OSError:
                pass
        parent = os.path.dirname(cur)
        if parent == cur or parent == "":
            break
        cur = parent
    _cargo_cache[d] = name
    return name


def tree_of(area, sub):
    """Which code TREE does this file belong to?

    Why this exists (2026-09-29): `neotrix-core/src/neotrix/` is a SECOND
    tree (129 files / 43,834 lines) that does NOT participate in L0–L6 and
    completely escapes `check-layer-deps.sh` — see
    `docs/architecture/DIR-REMEDY-2026-09-28.md` §2.5.

    ⇒ Any directory-derived topology would render a tree that *looks*
    layer-compliant while ignoring this subtree entirely. So the second
    tree is tagged explicitly, never inferred from the directory name.

    Returns one of: "layered" (L0–L6 tree) | "second-tree" | "crate" |
                   "tooling" (gates/scripts/skills) | "app" | "doc" | "other".
    """
    parts = sub.split("/") if sub else []
    if area in ("docs", "sessions", "skills", "workflows"):
        return "doc"
    if area in ("neobot", "crates"):
        return "crate"
    # 2026-10-14：门/脚本/技能是可执行的运维面，既非文档也非"其他"余项 —
    # 此前 331 个文件与真余项混在 "other" 里，拓扑少算一整片。
    if area in ("scripts", "plugins"):
        return "tooling"
    if area == "neotrix-core":
        if parts and parts[0] == "neotrix":
            return "second-tree"
        if any(re.match(r"^l[0-6]_", p) for p in parts):
            return "layered"
        # neotrix-core/src/{entry,bin,tests,examples} etc. sit outside L0–L6
        return "core-outside-layers"
    return "other"


def modpath_of(root, rel, lang):
    if lang != "rs":
        return None
    d = os.path.dirname(rel)
    cname = crate_name(root, d)
    if not cname:
        return None
    base = os.path.basename(rel)
    stem = base[:-3]
    sub = os.path.relpath(d, os.path.join(root, _crate_src_dir(root, d)))
    parts = [] if sub in (".", "") else sub.split(os.sep)
    if stem != "mod" and stem != "lib" and stem != "main":
        parts.append(stem)
    mod = cname.replace("-", "_") + ("::" + "::".join(parts) if parts else "")
    return mod


def _crate_src_dir(root, d):
    cur = d
    while True:
        if os.path.isfile(os.path.join(root, cur, "Cargo.toml")):
            # src/ 优先, 无则 bin/ 所在
            if os.path.isdir(os.path.join(root, cur, "src")):
                return os.path.join(cur, "src")
            return cur
        parent = os.path.dirname(cur)
        if parent == cur or parent == "":
            return d
        cur = parent


def items_of(path, lang):
    """Extract symbols WITH LINE NUMBERS.

    Schema change 2026-09-29 (bugfix): items were bare strings
    ("fn foo") with no line number, so `nt_locate` could answer
    "does fn foo exist" but never "where is it" — it silently fell back
    to `--index=off` grep. Each item is now an object:
        {name, kind, line, vis, sig}
    `line` is 1-based and VERIFIED to point at the real declaration.

    `kind` ∈ struct|enum|trait|fn|mod|type|const|static|impl|use
    `vis`  ∈ pub|pub(crate)|pub(super)|"" (private)
    """
    items = []
    try:
        with open(path, encoding="utf-8", errors="ignore") as fh:
            for lineno, line in enumerate(fh, 1):
                if lang == "rs":
                    # impl first: "impl Foo for Bar {" must not be read as a use
                    m = RS_IMPL.match(line)
                    if m:
                        items.append({
                            "name": m.group(1).strip(), "kind": "impl",
                            "line": lineno, "vis": "", "sig": line.strip()[:160],
                        })
                        continue
                    m = RS_ITEM.match(line) or RS_ITEM_ANY.match(line)
                    if m:
                        vis = ""
                        vm = re.match(r"^\s*(pub(?:\([^)]*\))?)", line)
                        if vm:
                            vis = vm.group(1)
                        items.append({
                            "name": m.group(2), "kind": m.group(1),
                            "line": lineno, "vis": vis,
                            "sig": line.strip()[:160],
                        })
                        continue
                    m = RS_MOD.match(line)
                    if m:
                        items.append({
                            "name": m.group(1), "kind": "mod",
                            "line": lineno, "vis": "", "sig": line.strip()[:160],
                        })
                        continue
                    m = RS_USE.match(line)
                    if m:
                        items.append({
                            "name": m.group(1), "kind": "use",
                            "line": lineno, "vis": "", "sig": line.strip()[:160],
                        })
                elif lang in ("ts", "tsx", "js", "jsx"):
                    m = TS_ITEM.match(line)
                    if m:
                        items.append({
                            "name": m.group(2), "kind": m.group(1),
                            "line": lineno, "vis": "export",
                            "sig": line.strip()[:160],
                        })
                elif lang == "py":
                    m = PY_ITEM.match(line)
                    if m:
                        items.append({
                            "name": m.group(1),
                            "kind": "class" if re.search(r"\bclass\b", line) else "def",
                            "line": lineno, "vis": "", "sig": line.strip()[:160],
                        })
                if len(items) >= 400:
                    break
    except OSError:
        pass
    return items


def _gitignored_topdirs(root):
    """返回**顶层**被 .gitignore 忽略的目录名集合。

    2026-10-10：本仓有整棵 vendored 依赖 `huggingface-candle/`（.gitignore:125，
    git 跟踪数 0），其 `candle-transformers/src/models` 是**含 .rs 的 models 目录**，
    于是被下面的 SOFT_SKIP 规则正确地下探 —— 结果 CODE-TOPOLOGY.md 里
    huggingface 提及从 33 条涨到 77 条。软跳过没错，错在**根本不该进这棵树**。

    ⇒ 规则：`build`/`models` 只在**本仓跟踪的**源码树里谈跳过；
    被 gitignore 的 vendored 根一律不进。逐个顶层目录问一次 git，代价可忽略，
    且新引入的 vendored 根自动生效，不必再往 HARD_SKIP 里加名字。
    """
    names = set()
    try:
        import subprocess
        out = subprocess.run(
            ["git", "-C", root, "ls-files"],
            capture_output=True, text=True, timeout=120,
        )
        if out.returncode != 0:
            return names
        tracked = {ln.split("/", 1)[0] for ln in out.stdout.splitlines() if "/" in ln}
    except Exception:
        return names
    try:
        for entry in os.listdir(root):
            p = os.path.join(root, entry)
            if os.path.isdir(p) and entry not in tracked:
                # 该顶层目录没有任何被跟踪文件 ⇒ 是 vendored / 生成物
                names.add(entry)
    except OSError:
        pass
    return names


# ── 增量缓存（2026-10-11 吸收 fsearch `live.rs` 的 delta 设计）──────────────
#
# 来源：`noahdunnagan/fsearch`（MIT）的 `src/live.rs`：
#   "the **immutable base**, a bitset of base entries that are gone,
#    and a **small overlay** of entries added since"
#   "**diff is idempotent**, so replaying history, duplicate events,
#    and events that race a compaction are all harmless"
#
# 迁移到本脚本的三条（只迁思想，不迁代码——它是 Rust + FSEvents，我们是 Python + stat）：
#   1) **不可变基座 + 小 overlay**：上次的分析结果按 (path, mtime_ns, size) 指纹存盘，
#      本次只对**指纹变了**的文件重新分析，未变的原样复用 —— 不原地改缓存。
#   2) **diff 幂等**：缓存更新是 (当前文件集, 指纹集) 的纯函数；中断、重复跑、
#      半途 Ctrl-C 都无害，因为下次仍按指纹重判，不会把脏状态固化。
#   3) 指纹用 (mtime_ns, size) 而非内容 hash：只一次 stat，不读文件。
#      mtime 同秒相同+size 相同即视为未变（同仓既有判据口径，R-GRAN-1：宁可
#      漏判为「未变」也不要为求准去读全仓 1M 行）。
#
# 不做什么：不监听 FSEvents（不需要常驻 daemon）、不做 content trigram（本脚本
#    只产 loc/符号树的静态地图，内容检索不是它的职责）。
# 2026-10-14：tree 新增 "tooling"（门/脚本/技能从 "other" 分叉）⇒
# 旧缓存条目带错误 tree，须整体失效重算（按本文件既有版本机制）。
CACHE_VERSION = 3


def _cache_path(out):
    return os.path.join(os.path.dirname(os.path.abspath(out)), "mapgen-cache.json")


def load_cache(out):
    """读上次的 {path: {mtime_ns, size, entry}}。坏了就当没有（幂等，不panic）。"""
    try:
        with open(_cache_path(out), encoding="utf-8") as fh:
            d = json.load(fh)
        if d.get("version") != CACHE_VERSION:
            return {}
        return d.get("files", {})
    except (OSError, ValueError):
        return {}


def save_cache(out, entries, cache):
    """写新缓存：不可变基座 = 本次全部条目（不是对旧缓存打补丁）。"""
    doc = {"version": CACHE_VERSION, "files": entries}
    try:
        with open(_cache_path(out), "w", encoding="utf-8") as fh:
            json.dump(doc, fh, ensure_ascii=False)
    except OSError:
        pass  # 缓存写失败不该让地图生成失败：下次全量就是了
    _ = cache


def fingerprint(full):
    """(mtime_ns, size)；stat 失败返回 None = 当作「必须重算」。"""
    try:
        st = os.stat(full)
        return (st.st_mtime_ns, st.st_size)
    except OSError:
        return None

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
    # L2 legacy-txt（2026-10-16）：合成微型树，断言三 txt 落盘＋内容正确；
    # 空树不断言失败（只验不崩），错内容必须红（新面自证会失败）。
    import tempfile
    with tempfile.TemporaryDirectory() as td:
        os.makedirs(os.path.join(td, "neotrix-core", "src", "m"))
        with open(os.path.join(td, "neotrix-core", "src", "m", "a.rs"), "w", encoding="utf-8") as fh:
            fh.write("pub struct Foo;\nfn hidden() {}\n#[cfg(test)]\nmod tests {}\n")
        with open(os.path.join(td, "neotrix-core", "src", "m", "b.rs"), "w", encoding="utf-8") as fh:
            fh.write("// empty\n")
        files = [
            {"path": "neotrix-core/src/m/a.rs", "lang": "rs", "items": [
                {"name": "Foo", "kind": "struct", "vis": "pub"},
                {"name": "hidden", "kind": "fn", "vis": ""},
                {"name": "tests", "kind": "mod", "vis": ""},
            ]},
            {"path": "neotrix-core/src/m/b.rs", "lang": "rs", "items": []},
        ]
        out = os.path.join(td, ".project-map", "codemap.json")
        write_legacy_txt(out, files, td)
        base = os.path.join(td, ".project-map")
        assert os.path.isfile(os.path.join(base, "structure.txt")), "structure.txt 缺失"
        assert os.path.isfile(os.path.join(base, "modules.txt")), "modules.txt 缺失"
        assert os.path.isfile(os.path.join(base, "functions.txt")), "functions.txt 缺失"
        mods = open(os.path.join(base, "modules.txt"), encoding="utf-8").read()
        assert "### m/a.rs" in mods, "modules 缺文件头"
        assert "  - struct Foo\n" in mods, "modules 缺公开项"
        assert "hidden" not in mods, "modules 泄漏非公开项"
        assert "(无公开接口)" in mods, "空文件应标无公开接口"
        funcs = open(os.path.join(base, "functions.txt"), encoding="utf-8").read()
        assert "#### m/a.rs" in funcs, "functions 缺文件头"
        assert "hidden" not in funcs, "functions 只收 pub fn"
    print("selftest ok: L2 legacy-txt (三 txt 落盘＋内容)")
def write_legacy_txt(out_json_path, files, root):
    """生成历史 map-project.sh 的三 txt（structure/modules/functions），供
    Makefile project-view/modules/functions/search 目标消费。

    语义对齐（差异如实记）：structure.txt 走同款 find 排除集
    （target/.git/node_modules/.project-map/.neotrix），路径记为 `.` 起始；
    modules/functions 只覆盖 `neotrix-core/src/**/*.rs`，条目取 codemap 已抽取
    的 items（`vis` 以 pub 开头即收，含 pub(crate)——比旧 grep 更全，有意为之）：
    modules 取 fn/struct/enum/trait/mod 前 10，functions 只取 fn 前 20；
    行式为 `  - {kind} {name}`（旧版为源码行原文，此处为归一化 v2 式）。
    全程只写不读失败即 warn 返回，永不破坏 codemap.json 主产物。
    """
    d = os.path.dirname(os.path.abspath(out_json_path))
    try:
        os.makedirs(d, exist_ok=True)
        skip = {"target", ".git", "node_modules", ".project-map", ".neotrix"}
        dirs = set()
        for dirpath, dirnames, _ in os.walk(root):
            dirnames[:] = sorted(x for x in dirnames if x not in skip and not x.startswith("."))
            rel = os.path.relpath(dirpath, root)
            dirs.add("." if rel == "." else "./" + rel)
        with open(os.path.join(d, "structure.txt"), "w", encoding="utf-8") as fh:
            for x in sorted(dirs):
                fh.write(x + "\n")
        rs = sorted(
            (f for f in files if f.get("lang") == "rs" and f.get("path", "").startswith("neotrix-core/src/")),
            key=lambda f: f["path"],
        )
        with open(os.path.join(d, "modules.txt"), "w", encoding="utf-8") as fh:
            for f in rs:
                rel = f["path"][len("neotrix-core/src/"):]
                fh.write(f"\n### {rel}\n\n")
                shown = 0
                for it in f.get("items", []):
                    if it.get("kind") in ("fn", "struct", "enum", "trait", "mod") and str(
                        it.get("vis", "")
                    ).startswith("pub"):
                        fh.write(f"  - {it['kind']} {it['name']}\n")
                        shown += 1
                        if shown >= 10:
                            break
                if shown == 0:
                    fh.write("  (无公开接口)\n")
        with open(os.path.join(d, "functions.txt"), "w", encoding="utf-8") as fh:
            for f in rs:
                rel = f["path"][len("neotrix-core/src/"):]
                fh.write(f"\n#### {rel}\n\n")
                shown = 0
                for it in f.get("items", []):
                    if it.get("kind") == "fn" and str(it.get("vis", "")).startswith("pub"):
                        fh.write(f"  - {it['name']}\n")
                        shown += 1
                        if shown >= 20:
                            break
    except OSError as e:
        print(f"[mapgen] legacy txt 生成跳过（不影响 codemap.json）: {e}")


def main():
    if "--selftest" in sys.argv:
        selftest()
        return 0
    root = sys.argv[sys.argv.index("--root") + 1] if "--root" in sys.argv else "."
    out = sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else ".project-map/codemap.json"
    root = os.path.abspath(root)
    ignored_top = _gitignored_topdirs(root)
    cache = load_cache(out)
    reused = 0
    rebuilt = 0
    new_cache = {}
    files = []
    for dirpath, dirnames, filenames in os.walk(root):
        keep = []
        for d in sorted(dirnames):
            if d in HARD_SKIP_DIRS:
                continue
            # top-level hidden dirs with zero tracked files are handled
            # by ignored_top below; do NOT blanket-skip all hidden dirs.
            if dirpath == root and d.startswith(".") and d in ignored_top:
                continue
            if dirpath == root and d in ignored_top:
                # 顶层 vendored 根（git 跟踪数 0），整棵不进
                continue
            if d in SOFT_SKIP_DIRS:
                # 软跳过：仅当该目录**不含任何源码文件**时才认定它是生成物。
                sub = os.path.join(dirpath, d)
                has_src = False
                try:
                    for fn2 in os.listdir(sub):
                        if os.path.splitext(fn2)[1] in LANGS and os.path.isfile(
                            os.path.join(sub, fn2)
                        ):
                            has_src = True
                            break
                except OSError:
                    has_src = True  # 读不了就别跳，保守收录
                if not has_src:
                    continue
            keep.append(d)
        dirnames[:] = keep
        for fn in sorted(filenames):
            ext = os.path.splitext(fn)[1]
            if ext not in LANGS or fn in SKIP_FILES:
                continue
            full = os.path.join(dirpath, fn)
            rel = os.path.relpath(full, root)
            if rel.startswith(".."):
                continue
            lang = LANGS[ext]

            # 增量：指纹未变 ⇒ 原样复用上次数值，**不 open、不 items_of**。
            # 这是本脚本的主要成本（1.07M 行 + 全仓符号抽取），复用即收益所在。
            fp = fingerprint(full)
            cached = cache.get(rel)
            if fp is not None and cached and cached.get("fp") == list(fp):
                e = cached["entry"]
                files.append(dict(e))
                new_cache[rel] = cached
                reused += 1
                continue
            rebuilt += 1

            try:
                with open(full, "rb") as fh:
                    loc = sum(1 for _ in fh)
                broken = False
            except OSError:
                if not os.path.islink(full):
                    continue
                loc, broken = 0, True
            area, sub = area_of(rel)
            tags = layer_of(area, sub)
            tree = tree_of(area, sub)
            tags.append("tree:" + tree)
            if tree == "second-tree":
                # 该子树逃过 check-layer-deps.sh，任何分层拓扑必须显式分叉
                tags.append("escapes-layer-gate")
            if broken:
                tags.append("symlink-broken")
            # 2026-10-20：把「注释里还有装饰符号」做成 per-file tag（R-DECOR-1）。
            # 需要读文本（loc 那次只数行）⇒ 只对有装饰嫌疑的扩展名读一次。
            if os.path.splitext(rel)[1].lower() in (".rs", ".py", ".sh", ".mjs", ".js"):
                try:
                    with open(full, encoding="utf-8", errors="replace") as fh:
                        tags.extend(decor_tags(rel, fh.read()))
                except OSError:
                    pass
            entry = {
                "path": rel,
                "lang": lang,
                "loc": loc,
                "area": area,
                "tree": tree,
                "tags": tags,
                "modpath": modpath_of(root, rel, lang),
                "items": items_of(full, lang) if lang in ("rs", "ts", "tsx", "js", "jsx", "py") else [],
            }
            files.append(entry)
            if fp is not None:
                new_cache[rel] = {"fp": list(fp), "entry": entry}
    roots = {}
    trees = {}
    for f in files:
        r = roots.setdefault(f["area"], {"files": 0, "loc": 0})
        r["files"] += 1
        r["loc"] += f["loc"]
        t = trees.setdefault(f["tree"], {"files": 0, "loc": 0})
        t["files"] += 1
        t["loc"] += f["loc"]
    rs_total = sum(1 for f in files if f["lang"] == "rs")
    rs_sym = sum(1 for f in files if f["lang"] == "rs" and f["items"])
    doc = {
        "meta": {
            "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "tool": "nt_mapgen.py v2",
            "schema": "items=[{name,kind,line,vis,sig}] (v2: 行号 + vis + impl/use)",
            "files": len(files),
            "coverage": {
                "rs_total": rs_total,
                "rs_indexed": rs_total,
                "rs_with_symbols": rs_sym,
            },
        },
        "roots": roots,
        "trees": trees,
        "files": files,
    }
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, ensure_ascii=False, indent=1, sort_keys=False)
    write_legacy_txt(out, files, root)
    # 不可变基座：本次全部条目覆盖写（不对旧缓存打补丁）⇒ 幂等，中断无害。
    save_cache(out, new_cache, cache)
    print(f"[mapgen] {len(files)} files -> {out}  "
          f"(incremental: reused {reused}, rebuilt {rebuilt})")
    for area in sorted(roots):
        print(f"  {area}: {roots[area]['files']} files, {roots[area]['loc']} loc")
    print("  --- trees ---")
    for t in sorted(trees):
        print(f"  {t}: {trees[t]['files']} files, {trees[t]['loc']} loc")


if __name__ == "__main__":
    main()
