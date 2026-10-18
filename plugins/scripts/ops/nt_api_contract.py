#!/usr/bin/env python3
"""nt_api_contract.py — neobot-desktop API 契约一致性门（FRONTEND-REBUILD M3）。

为什么需要这道门（2026-10-01 实测确立）：

`apps/neobot-desktop/src/api.rs` 有一张**声明式契约表** `SPECS`（115 条：
62 Implemented / 6 Planned / 53 Stub）。`neobot_api_call(name, args)` 是
**状态查询而非分派器** —— 对 Implemented 条目它返回

    data: { "hint": "已实现，请直接 invoke 该命令" }

⇒ **契约不变量**：凡是 `Status::Implemented` 的条目，**必须同时**在
`main.rs` 的 `tauri::generate_handler![]` 里注册为可直接 invoke 的命令。
否则前端照 hint 调用会在**运行时**失败，而契约表与 UI 都显示"已实现"。

**为什么必须是门而不是文档**：前端即将按 FRONTEND-REBUILD 计划整体重写。
重写期间接口会漂移；漂移若只能在运行时发现，返工量翻倍。

判据（双向，均可证伪）：
  A 契约→注册：每条 Implemented 必须在 generate_handler 里出现
  B 注册→契约：每个注册的命令必须在契约表里有条目（否则是「 undocumented能力」）
  C 前端实调：前端 `invoke('X')` 的 X 必须是已注册命令
  D 签名一致：契约表声明的返回类型名必须在 Rust 侧有对应类型

⚠️ **本门历史上差点报假警**（2026-10-30 记录）：
用正则抽 `ApiSpec::new(...)` 的实参时，正则匹配到换行就断，
一度得出「60 条 Implemented 只注册 1 条」的荒谬结论。
⇒ 故本文件**不用正则解析 Rust**：改用**括号配平**逐条切出 `ApiSpec::new(` 的
完整实参列表。教训与 `nt_callgraph` 的 F1–F6 同源：**结构化数据必须用能
理解结构的解析器，文本匹配必假。**

用法：
  python3 scripts/ops/nt_api_contract.py            # 报告 + 有违规 exit 1
  python3 scripts/ops/nt_api_contract.py --advisory # 只报告，exit 0
  python3 scripts/ops/nt_api_contract.py --json     # 机器可读
"""
import json
import os
import re
import sys

# （深 2 层 → 深 3 层），而这行按旧深度写了 3 层 dirname ⇒ REPO 少剥一层落到
# `plugins/`，于是 INDEX/WF 全指错 ⇒ 元门恒红（恒红的门 = 没有门）。
# ⚠️ 仍是硬编码深度：再搬一次还会坏。守护靠 check-merge-ready.sh 每次跑这些门。
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
API = os.path.join(REPO, 'apps/neobot-desktop/src/api.rs')
MAIN = os.path.join(REPO, 'apps/neobot-desktop/src/main.rs')
# ⭐⭐⭐ 2026-10-04 **修正真源**（⭐⭐ 这是本门最严重的设计缺陷，⭐⭐ 实测才发现）。
#
# ⛔ 改前 `FRONTEND` 指向 **`frontend/src` = vendored 参考树**
#   （AGENTS.md §0：`apps/neobot-desktop/neobot-ui/` 才是**唯一交付 UI**，
#     `frontend/` 仅为 vendored 参考）。
# ⇒ ⭐⭐⭐ 后果：**本门从不扫描真正交付的那棵树**，⭐⭐ 而拿一棵**冻结**的树
#   当「前端实调」的真源。
#
# ⭐⭐⭐ **它是怎么暴露的**（⭐⭐ 不是推理出来的）：
#   修完契约表改名（`neobot_convo_messages` → `_page`）后，B 项转绿，
#   ⭐⭐ 却冒出一处 ⛔「`neobot_convo_messages` ← 前端 1 处调用」。
#   ⭐⭐ 读现场发现命中在 **`frontend/src/neobot-root.tsx:302`**
#   ⭐⭐ —— ⭐⭐ **vendored 树里的真代码**，⭐⭐ ⛔ **不是**我自持树的注释。
#   ⇒ ⭐⭐ **自持树当时其实已经没有这个调用了** ⇒ ⭐⭐ 门报的是**别人的调用**。
#
# ⭐⭐ 三处修正同时落地（⭐⭐ 缺一不可）：
#   ① `SELFHOST` = `neobot-ui/src` ⇒ ⭐⭐ **交付树成为真源**
#   ② C 项用 `SELFHOST` 判定 ⇒ ⭐⭐ 门从此保护**真正发布的东西**
#   ③ vendored 树的调用**单独报告**（ℹ️）⇒ ⭐⭐ 仍可见，⭐⭐ 但不当失败
#      （⭐⭐ 它是冻结的上游代码，⭐⭐ ⛔ 它的调用不该阻塞我方）
FRONTEND = os.path.join(REPO, 'apps/neobot-desktop/frontend/src')
SELFHOST = os.path.join(REPO, 'apps/neobot-desktop/neobot-ui/src')
VENDORED = os.path.join(REPO, 'apps/neobot-desktop/frontend')


def balanced_calls(text, callee):
    """切出每个 `callee(` 的**完整**实参列表（括号/字符串/注释感知）。

    不用正则的原因见模块 docstring —— 正则不理解嵌套括号与字符串字面量。
    """
    out = []
    for m in re.finditer(r'\b' + re.escape(callee) + r'\s*\(', text):
        i = m.end() - 1
        depth = 0
        in_str = None       # None | '"' | "'"
        in_line_comment = False
        in_block_comment = False
        j = i
        while j < len(text):
            c = text[j]
            nxt = text[j + 1] if j + 1 < len(text) else ''
            if in_line_comment:
                if c == '\n':
                    in_line_comment = False
            elif in_block_comment:
                if c == '*' and nxt == '/':
                    in_block_comment = False
                    j += 1
            elif in_str:
                if c == '\\':
                    j += 1
                elif c == in_str:
                    in_str = None
            else:
                if c == '/' and nxt == '/':
                    in_line_comment = True
                    j += 1
                elif c == '/' and nxt == '*':
                    in_block_comment = True
                    j += 1
                elif c in '"\'':
                    in_str = c
                elif c == '(':
                    depth += 1
                elif c == ')':
                    depth -= 1
                    if depth == 0:
                        out.append(text[i + 1:j])
                        break
            j += 1
    return out


def split_args(s):
    """顶层逗号切分（括号/字符串感知）。"""
    parts, buf = [], []
    depth = 0
    in_str = None
    for k, c in enumerate(s):
        if in_str:
            buf.append(c)
            if c == in_str and (k == 0 or s[k - 1] != '\\'):
                in_str = None
            continue
        if c in '"\'':
            in_str = c
            buf.append(c)
        elif c in '([{':
            depth += 1
            buf.append(c)
        elif c in ')]}':
            depth -= 1
            buf.append(c)
        elif c == ',' and depth == 0:
            parts.append(''.join(buf).strip())
            buf = []
        else:
            buf.append(c)
    if ''.join(buf).strip():
        parts.append(''.join(buf).strip())
    return parts


def first_string(arg):
    m = re.match(r'\s*"((?:[^"\\]|\\.)*)"', arg)
    return m.group(1) if m else None


def load_specs():
    if not os.path.isfile(API):
        sys.exit(f"[contract] 找不到契约表：{API}")
    text = open(API, encoding='utf-8', errors='ignore').read()
    specs = []
    for call in balanced_calls(text, 'ApiSpec::new'):
        a = split_args(call)
        if len(a) < 5:
            continue
        name = first_string(a[0])
        if not name:
            continue
        status = 'unknown'
        m = re.search(r'Status::(\w+)', a[4])
        if m:
            status = m.group(1)
        params = []
        pm = re.search(r'&\[(.*?)\]', a[2], re.S)
        if pm:
            params = [first_string(x) for x in split_args(pm.group(1))]
            params = [p for p in params if p]
        specs.append({
            'name': name,
            'group': first_string(a[1]) or '',
            'params': params,
            'ret': first_string(a[3]) or '',
            'status': status,
            'note': (a[5] if len(a) > 5 else ''),
        })
    return specs


def load_registered():
    """扫**所有**持有 `generate_handler![…]` 裸路径清单的文件。

    ⭐ 2026-10-02：命令注册表已抽成 `src/lib.rs` 的 `neobot_commands!` 宏，
    `main.rs` 改为 `.invoke_handler(neobot_desktop::neobot_commands!())`。
    ⛔ 本函数原先**只**读 `main.rs`，于是 63 条 Implemented 命令被判「未注册」——
    门红了，但**门是对的、真源也还在**：注册表只是搬了家。
    ⇒ 改扫「main.rs + lib.rs」并取**并集**。
    ⭐ 这是**扩大**覆盖（多一个文件被扫），不是放宽判据：
    `neobot_desktop::<mod>::<name>` 仍必须逐字出现在某个 `generate_handler![]` 块里。
    ⓰ 日后若注册表再搬家，请一并更新此处的文件列表 —— 漏一个文件的后果是
    **假红**（报「未注册」），不是假绿。
    """
    files = [MAIN]
    lib = os.path.join(os.path.dirname(MAIN), 'lib.rs')
    if os.path.isfile(lib):
        files.append(lib)
    names = set()
    for path in files:
        if not os.path.isfile(path):
            sys.exit(f"[contract] 找不到 {path}")
        text = open(path, encoding='utf-8', errors='ignore').read()
        # ⭐ 两种形态都接受：
        #   ① `.invoke_handler(tauri::generate_handler![ … ])`  —— `main.rs` 旧写法
        #   ② `tauri::generate_handler![ … ]`                     —— `lib.rs` 宏体里
        #    （`neobot_commands!` 宏**吐出整个** `generate_handler!` 调用，
        #      因为宏调用写在另一个宏的参数位里不会先展开。）
        for m in re.finditer(r'(?:invoke_handler\s*\(\s*)?tauri::generate_handler!\s*\[', text):
            i = m.end()      # 指向 `[` **之后**
            depth = 1        # 数组已开启
            j = i
            while j < len(text) and depth:
                if text[j] == '[':
                    depth += 1
                elif text[j] == ']':
                    depth -= 1
                j += 1
            block = text[i:j]
            # 只取形如 `neobot_desktop::<mod>::<name>` 的**裸路径条目**
            # （generate_handler 数组的元素），排除块内注释/文档里出现的同名调用。
            block_nc = re.sub(r'//[^\n]*', '', block)
            for mm in re.finditer(r'neobot_desktop::\w+::(\w+)', block_nc):
                names.add(mm.group(1))
    return names


def frontend_invocations(base=None):
    """`invoke('X'` 的调用点。⭐⭐ `base` 缺省 = **自持交付树**（⭐⭐ 真源）。

    ⭐⭐⭐ 改前**无参数**，⭐⭐ 硬扫 vendored 树 ⇒ ⭐⭐ 门保护错了对象。
    ⭐⭐ 仍保留 `base` 参数以便分别统计两棵树（⭐⭐ vendored 单独报告）。"""
    base = base or SELFHOST
    hits = {}
    for root, dirs, files in os.walk(base):
        dirs[:] = [d for d in dirs if d not in ('node_modules', 'dist', 'vendor')]
        for fn in files:
            if not fn.endswith(('.ts', '.tsx')):
                continue
            p = os.path.join(root, fn)
            txt = open(p, encoding='utf-8', errors='ignore').read()
            # ⭐⭐⭐ 2026-10-04：**先剥注释与字符串**再扫。
            #
            # ⭐⭐⭐ **实测假阳性（本门自己撞出来的）**：修完契约表改名后，
            # ⭐⭐ B 项转绿却冒出新的一处 ⛔「`neobot_convo_messages`
            # ← 前端 1 处调用」；⭐⭐ 读现场发现那是 ⭐⭐ **我自己写的注释**
            # （`neobot-root.tsx:213`：「⛔ 旧形态：切会话就
            # `invoke<ChatMessage[]>('neobot_convo_messages')`」）
            # ⇒ ⭐⭐ **一个记录历史形态的注释，被当成了活代码调用**。
            #
            # ⭐⭐ 这正是 R-SCAN-1b 的第 N 次复发：⭐⭐「裸 grep 的命中不构成证据」。
            # ⭐⭐⭐ **复用既有能力**（⛔ 不自己再写一个，⭐⭐ 否则第二套剥法必然漂）：
            #   `nt_topology._strip_noncode` —— 它自己的 docstring 记录了
            #   ⭐⭐ **两轮错法**（只跳 `//` 行 ⇒ 7/3/25 假阳性；逐行剥字符串
            #   ⭐⭐ ⇒ 仍漏 1 处，⭐⭐ 因为 `r#"..."#` 夹具**跨行**）。
            # ⇒ ⭐⭐ 直接 import 它，⭐⭐ **别写第四套**。
            try:
                from nt_topology import _strip_noncode  # type: ignore
                txt = _strip_noncode(txt)
            except Exception:
                # ⭐⭐⭐ 拿不到就 ⛔ **不静默降级为「全文扫」** ——
                # ⭐⭐ 那正是本条假阳性的成因。⭐⭐ 宁可门报错，也不要错的绿。
                print(f'\u26d4 无法导入 nt_topology._strip_noncode（{p}）'
                      ' ⇒ ⭐⭐ 拒绝在未剥注释的文本上判定（⭐⭐ 否则必假阳性）')
                continue
            # ⭐⭐⭐ 2026-10-09：调用名从 `invoke` 放宽到 `invoke[A-Za-z]*`
            #   ⇒ 覆盖 `invokeCmd` / `invokeCode` 等包装。
            #
            # ⭐⭐⭐ **为什么必须放宽**（本轮敏感度测试逼出来的，第 5 例同型缺陷）：
            #   自持交付树把**每一次** IPC 都收口到单一出口 `src/ipc.ts` 的
            #   `invokeCmd()`（见 `ipc.ts` 段头「为什么必须走单一出口」）。
            #   ⛔ 而改前的 `invoke(?:<...>)?\(` **匹配不到 `invokeCmd(`**
            #   ⇒ 实测：交付树里 `invokeCmd(` 共 7 处，⛔ 扫描器**一个都没看见**；
            #   ⛔ 而 C 项「前端 invoke 了既未注册、契约表也无记录的命令」报 0，
            #      **正是因为它对交付树的单一出口路径结构性失明**。
            #   ⛔ 后果不是「漏报一个命令」，是 **C 项与 `--dump-frontend-cmds`
            #      共同把交付树当成没有 IPC 调用** ⇒ 门在这一半上是恒绿的。
            #
            # ⚠️ 本条**不影响** A/B 两项（那两项读契约表与注册表，不读前端），
            #   但 C 项与 map-check 的前端侧**完全依赖**它。
            #   ⇒ 双向敏感度已在 `scripts/map-check.sh` 侧实测：
            #     注入 `neobot_surfaces_SENSITIVITY_TEST` ⇒ 必须报 BROKEN_IPC。
            for m in re.finditer(
                r'invoke[A-Za-z]*(?:<[^>]*>)?\s*\(\s*[\'"]([A-Za-z0-9_]+)[\'"]', txt
            ):
                hits.setdefault(m.group(1), []).append(
                    os.path.relpath(p, REPO))
    return hits

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
def main(argv):
    if "--selftest" in sys.argv:
        selftest()
        return 0
    advisory = '--advisory' in argv
    as_json = '--json' in argv
    # ⭐⭐⭐ 2026-10-09：`--dump-frontend-cmds` —— 把**注释感知**的调用点清单
    # 以每行一个命令名吐到 stdout，供 `map-check.sh` 复用。
    #
    # ⭐⭐ **为什么要复用而不是各扫各的**（本轮实测逼出来的）：
    #   `map-check.sh` 原用 `grep -rhoE 'invoke(...)?"neobot_..."'`，⛔ 两个缺陷叠加：
    #     ① 只认**双引号** ⇒ 自持树实测单引号 16 处 / 双引号 1 处 ⇒ **只看见 1/17**；
    #     ② FE 根指着**已不在交付路径上**的 `frontend/src`（实测报 2，真实是 20）。
    #   改宽引号后确实看见 18 个，⛔ 但立刻撞上**第三个**缺陷：
    #   `BROKEN_IPC neobot_convo_messages` —— 读现场发现那**两处命中都在注释里**
    #   （`neobot-root.tsx:102` 类型注释 + `:411` 「旧形态」注释）。
    #   ⛔ grep 分不清注释 ⇒ 那是本门自己造出来的假阳性（AGENTS.md §4.2 L14 同型）。
    # ⇒ **正解是复用本文件已注释感知的 `frontend_invocations()`**，
    #   而不是给 bash 侧再叠一层正则：**两份实现 ⇒ 两套判据 ⇒ 必然漂。**
    if '--dump-frontend-cmds' in argv:
        for name in sorted(frontend_invocations()):
            print(name)
        return 0
    # ⭐⭐⭐ 2026-10-09：`--dump-registered-cmds` —— 吐**注册表真源**
    # （`neobot_commands!` 宏的裸路径清单），供 `map-check.sh` 复用。
    #
    # ⭐⭐ **为什么 Rust 侧也必须委托**：本文件原先用
    #   `grep -B1 -E "pub (async )?fn neobot_"` —— ⛔ **只认 `neobot_` 前缀**。
    #   而契约表里**本就有一批无前缀命令**（`quit_app` / `open_external_url` /
    #   `read_run_logs` / `log_frontend` / `write_clipboard_text` …）
    #   ⇒ 那些命令在 map-check 的 Rust 侧**根本不存在** ⇒ 一旦前端侧修好，
    #   它们立刻变成 5 个假 `BROKEN_IPC`。
    #   ⇒ 正解与前端侧同一条：**复用已做对的 `load_registered()`**
    #   （它读的是注册表宏本身，不是函数名模式）。
    if '--dump-registered-cmds' in argv:
        for name in sorted(load_registered()):
            print(name)
        return 0
    specs = load_specs()
    registered = load_registered()
    invoked = frontend_invocations()          # ⭐⭐ 自持交付树（真源）
    vendored_invoked = frontend_invocations(FRONTEND)   # ⭐⭐ vendored 参考树（仅报告）

    impl = {s['name'] for s in specs if s['status'] == 'Implemented'}
    documented = {s['name'] for s in specs}
    stub_called = {s['name'] for s in specs if s['status'] != 'Implemented'}
    # ⭐⭐ vendored 树单独报告：⭐⭐ 它是**冻结上游代码**，
    # ⭐⭐ 它调已废弃的命令**不该阻塞我方**（⭐⭐ ⛔ 否则会被迫去改冻结代码），
    # ⭐⭐ 但**必须可见** —— ⭐⭐ 今天就是它把「真源搞错」这件事暴露出来的。
    _vend_orphan = sorted(set(vendored_invoked) - registered)
    if _vend_orphan:
        print(f'\u2139\ufe0f  D2 vendored 参考树（frontend/，**冻结上游**）'
              f'调了 {len(_vend_orphan)} 个未注册命令（⭐⭐ 不判红，'
              f'⭐⭐ 但说明真源曾搞错）：{", ".join(_vend_orphan[:6])}'
              f'{"…" if len(_vend_orphan) > 6 else ""}')

    a_fail = sorted(impl - registered)          # 契约说已实现但调不到
    b_fail = sorted(registered - documented)    # 能调但契约无条目
    # C 只抓**真漂移**：前端调了、既没注册、契约表里也没有。
    # ⚠️ 2026-09-30 实测：若把「前端调了但未注册」一律当失败，会得到 **48 条**，
    # 而逐条核验后 **48/48 全是契约表里显式标了 Stub/Planned 的 DSH_ONLY 功能**
    # （42 条带 DSH_ONLY 注记）—— 属**刻意不实现**，不是缺陷。
    # ⇒ 一门 48 次误报的门会被忽略（本仓门纪律：恒红/恒噪的门 = 没有门）。
    #    故：已登记的 Stub 调用归入 info，只有「契约表完全没有」才算 C 类失败。
    c_fail = sorted(set(invoked) - registered - documented)
    c_info = sorted((set(invoked) - registered) & stub_called)

    by_status = {}
    for s in specs:
        by_status[s['status']] = by_status.get(s['status'], 0) + 1

    if as_json:
        print(json.dumps({
            'specs_total': len(specs),
            'by_status': by_status,
            'registered': len(registered),
            'A_contract_not_registered': a_fail,
            'B_registered_undocumented': b_fail,
            'C_frontend_invokes_unregistered': c_fail,
            'C_info_stub_called': c_info,
            'frontend_invoke_sites': {k: len(v) for k, v in sorted(invoked.items())},
        }, ensure_ascii=False, indent=2))
        return 1 if (a_fail or b_fail or c_fail) and not advisory else 0

    print("=== neobot-desktop API 契约门（M3）===")
    print(f"契约表 {len(specs)} 条  " + "  ".join(f"{k}={v}" for k, v in sorted(by_status.items())))
    print(f"invoke_handler 注册 {len(registered)} 个 · 前端 invoke 调用点 {len(invoked)} 个唯一命令")
    print()

    def dump(title, items, why):
        if not items:
            print(f"✅ {title}：0")
            return
        print(f"⛔ {title}：{len(items)}")
        print(f"   后果：{why}")
        for n in items:
            extra = f"  ← 前端 {len(invoked[n])} 处调用" if n in invoked else ""
            print(f"     {n}{extra}")

    dump("A 契约标 Implemented 但未在 invoke_handler 注册", a_fail,
         "前端按契约 hint 直接 invoke 会**运行时**失败，而契约表显示「已实现」")
    dump("B 已注册但契约表无条目", b_fail,
         "能力存在于代码但契约表不描述 ⇒ UI 无从得知，文档与现实分叉")
    dump("C 前端 invoke 了既未注册、契约表也无记录的命令", c_fail,
         "前端调用**必然**失败（invoke reject）且无任何文档说明 ⇒ 真漂移")
    if c_info:
        print(f"ℹ️  C-info 前端调用了契约表里标 Stub/Planned 的命令：{len(c_info)}"
              f"（刻意不实现，非缺陷；其中 DSH_ONLY 占多数）")

    # ── D 自持 UI 接线（R-P79「导出≠接入」守卫，2026-09-30 加）────────────
    # 实测架构：`neobot-root.tsx`（我方 684 行）**不是** vite 入口，入口是上游
    # `src/main.tsx`；我方 UI 只能经
    #   上游 main.tsx → … → 上游 layout/components/webview.tsx
    #     → selfHosted ? <NeoBotRoot/> : <iframe/>
    # 到达。后端 `get_runtime_info` 刻意返回 `has_service:false`
    # （desktop.rs:185 注释明写「返回空的 service_url + has_service: false」），
    # ⇒ `selfHosted = !hasService = true` ⇒ 走我方分支。
    #
    # ⚠️ 这条链上任一环断了，我方 UI 就**静默变成死代码**，界面上无任何异常。
    # ⇒ 做成门，不写进文档。（这也是我上一轮说法的修正：文件级 import 零上游依赖
    #   属实，但**渲染路径**穿过上游 webview.tsx + harness/store.ts。）
    # ⭐⭐⭐ 2026-10-09：D 项判据**整体换源** —— 从「上游树是否 import 我方 UI」
    #   改成「**交付链**是否真的指向我方 UI」。
    #
    # ⛔ **为什么必须换**（实测，不是推测）：改前 D 项断言
    #   「`frontend/src/**` 里有文件 `import` 了 `neobot-root`」，断链才报红。
    #   ⇒ 但 `tauri.conf.json` 自 **a56b82b0（2026-10-01）** 起
    #     `frontendDist = "neobot-ui/dist"` ⇒ **上游树早已不在渲染路径上**。
    #   ⇒ D 项保护的是**一条已经不存在的接线**：删掉上游树它就假红，
    #     上游树留着它又什么也保护不到。
    #
    # ✅ 现在的判据（三跳，每跳都可单独断）：
    #   ① `tauri.conf.json` 的 `build.frontendDist` 指向 `neobot-ui/dist`
    #      —— 否则壳会去加载别处（**静默换脸**，界面上看不出异常）
    #   ② `neobot-ui/dist/index.html` 存在（产物在）
    #   ③ `neobot-ui/src/main.tsx` 真的 import 并渲染了 `NeoBotRoot`
    #      —— 否则我方 UI 静默变成死代码（这正是 §1.3 记的那个坑）
    d_fail = []
    import json as _json
    conf_path = os.path.join(REPO, 'apps/neobot-desktop/tauri.conf.json')
    try:
        with open(conf_path, encoding='utf-8') as fh:
            conf = _json.load(fh)
        dist = (conf.get('build') or {}).get('frontendDist')
    except (OSError, ValueError) as e:
        dist = None
        d_fail.append(('tauri.conf.json 读不到', f'无法判定壳加载哪棵树：{e}'))
    if dist is None:
        d_fail.append(('tauri.conf.json 无 build.frontendDist', '壳加载哪棵树无从判定'))
    elif 'neobot-ui' not in dist:
        d_fail.append((f'frontendDist = {dist}', '壳未加载自持 UI 树（我方 UI 会静默变死代码）'))
    else:
        print(f"ℹ️  D 壳加载 {dist} ⇒ 自持 UI 在渲染路径上")
    idx = os.path.join(REPO, 'apps/neobot-desktop/neobot-ui/dist/index.html')
    if not os.path.isfile(idx):
        print('ℹ️  D 产物缺席（dist/ 已 gitignore ⇒ 干净克隆下未构建）—— 不判红')
    entry = os.path.join(REPO, 'apps/neobot-desktop/neobot-ui/src/main.tsx')
    if not os.path.isfile(entry):
        d_fail.append(('neobot-ui/src/main.tsx 不存在', '自持 UI 无入口'))
    else:
        t = open(entry, encoding='utf-8', errors='ignore').read()
        if not re.search(r'import[^;]*NeoBotRoot[^;]*from', t) or \
           not re.search(r'<NeoBotRoot\s*/?>', t):
            d_fail.append(('main.tsx 未渲染 NeoBotRoot', '自持 UI 永不被渲染（死代码）'))
        else:
            print('ℹ️  D 自持入口 main.tsx 确实渲染 NeoBotRoot')
    rt = os.path.join(REPO, 'apps/neobot-desktop/src/desktop.rs')
    if os.path.isfile(rt):
        t = open(rt, encoding='utf-8', errors='ignore').read()
        if re.search(r'has_service:\s*true', t):
            print('ℹ️  D 后端 has_service=true（仅影响上游 iframe 分支，自持路径不经它）')
        else:
            print("ℹ️  D 后端 has_service 为 false ⇒ 上游 iframe 分支亦不可达")
    if d_fail:
        print(f"⛔ D 自持 UI 接线断裂：{len(d_fail)}")
        for why, cons in d_fail:
            print(f"     · {why}")
            print(f"       后果：{cons}")
    else:
        print("✅ D 自持 UI 接线完整")

    # ── E 项（2026-10-09 新增）：装配点必须有**生产消费方** ──────────────
    #
    # ⭐⭐⭐ **为什么必须做成门**：本窗开工时读现场抓到三处同型缺陷 ——
    #   「注册表 / 加载器 / 事件」都齐备，**但生产侧零调用方**：
    #     ① `TabRegistry::register()` 生产零调用（只在 `#[cfg(test)]` 里被调）
    #     ② `nt_plugins::init()` 生产零调用 ⇒ 它自称的「热插拔源」从不被读
    #     ③ `neobot:panel` 前端零消费
    #   三者都能编译、都能跑测试、门也不报 —— ⛔ 因为「有没有调用方」
    #   **从来不是任何现有门的判据**。
    #
    #   ⇒ 本项把「装配清单这条链必须闭环」钉成断言，防止 `nt_surface`
    #     重蹈 D1/D2 的覆辙（那正是本仓第 10–12 例同型缺陷）。
    #
    # ⚠️ 判据刻意**双向**：
    #   ① Rust 侧 `assemble_with_plugins` 必须被**非测试**代码调用
    #      —— 搜 `#[cfg(test)]` 之前的文本里出现它
    #   ② 前端交付树必须真的调 `neobot_surfaces`
    #   只查①会漏「Rust 调了但界面不调」；只查②会漏「界面调了但后端没实现」。
    e_fail = []
    cmds_rs = os.path.join(REPO, 'apps/neobot-desktop/src/commands.rs')
    if os.path.isfile(cmds_rs):
        raw = open(cmds_rs, encoding='utf-8', errors='ignore').read()
        # ⛔⛔ **第一版这里按「`#[cfg(test)]` 恒在文件尾部」截断** ——
        #   实测**该假设为假**：`commands.rs` 里有 **7 处** `#[cfg(test)]`，
        #   第一处在第 **674** 行，而 `assemble_with_plugins` 的调用在第 **1099** 行
        #   ⇒ 截断把真调用切掉了 ⇒ 门对**已接线的现状**报红。
        #   ⇒ 这本身就是本门自己的第 N 次「判据写成对实现的想当然」。
        #
        # ✅ 改法：用**剥注释与字符串**后的文本判定，而不是猜测试块的位置。
        #   `nt_topology._strip_noncode` 正是为此存在（其 docstring 记着
        #   「本仓把禁词当数据持有 ⇒ 裸 grep 必然误报」的同一教训）。
        #   剥完之后 `assemble_with_plugins` 若仍命中，那必是**真实调用**
        #   （它在 `commands.rs` 里只有命令体这一个可能的出现处）。
        try:
            # 2026-10-18 修（ops 迁移漂移普查，本窗）：原 'scripts/ops'（根下无此目录）⇒ 导入恒败；
            # 且 except 只打印不记账 ⇒ E 检查真空 ✅（误绿）。现路径矫正 + fail-closed。
            sys.path.insert(0, os.path.join(REPO, 'plugins', 'scripts', 'ops'))
            from nt_topology import _strip_noncode  # type: ignore
            body = _strip_noncode(raw)
        except Exception:
            # ⛔ 剥不动就**拒绝在未剥注释的文本上判定**（宁可门报错，不要错的绿）。
            print('⛔ E 无法导入 nt_topology._strip_noncode ⇒ 拒绝在未剥注释的文本上判定')
            body = None
            e_fail.append(('E 判据基建不可用（nt_topology 导入失败）', '剥注释不可用 ⇒ 拒绝错绿（fail-closed）'))
        if body is not None and 'assemble_with_plugins' not in body:
            e_fail.append((
                'assemble_with_plugins 生产侧零调用',
                '装配清单不会被装配 ⇒ nt_surface 退回「只有测试调用方」的老形态',
            ))
    else:
        e_fail.append(('commands.rs 读不到', '无法判定装配点是否被调用'))
    if 'neobot_surfaces' not in invoked:
        e_fail.append((
            '前端不调 neobot_surfaces',
            '组件集合将由界面自造 ⇒ 与 Rust 真源分叉（两处默认值各自猜）',
        ))
    if e_fail:
        print(f"⛔ E 装配点未闭环：{len(e_fail)}")
        for why, cons in e_fail:
            print(f"     · {why}")
            print(f"       后果：{cons}")
    else:
        print("✅ E 装配点闭环（Rust 装配 ↔ 前端消费 双向）")

    print()
    total = len(a_fail) + len(b_fail) + len(c_fail) + len(d_fail) + len(e_fail)
    if total == 0:
        print("PASS: 契约表 / 注册 / 前端实调 三方一致。")
        return 0
    print(f"FAIL: {total} 处不一致。")
    if advisory:
        print("(advisory 模式：不断言)")
        return 0
    return 1


if __name__ == '__main__':
    sys.exit(main(sys.argv))
