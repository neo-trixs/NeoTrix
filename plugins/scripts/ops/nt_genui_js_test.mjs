#!/usr/bin/env node
/**
 * nt_genui_js_test.mjs —— GenUI 路由 / 表格硬约束 / 计算器的**运行时**断言。
 *
 * 为什么需要它
 * ------------
 * 结构级门（nt_genui_routing_check.py --check）只读源码锚点，
 * 证明不了「跑起来真的这么判」。TODO.yml 的 `neobot-genui-table-limits`
 * 要求四条拒绝分支各有一条断言 —— 那四条断言必须是运行时断言，
 * 否则「函数写在那里」会被误读成「行为受约束」。
 *
 * 怎么跑
 * ------
 *   node plugins/scripts/ops/nt_genui_js_test.mjs desktop-ui/parts/11-script-genui.html
 *   node plugins/scripts/ops/nt_genui_js_test.mjs --util-mutations   # M 组变异自证（内存里拆守卫）
 *
 * 退出码
 * ------
 *   0 = 全部断言通过
 *   1 = 有断言红（行为不对）
 *   2 = **未验成**（源码装不进沙箱 / 被测符号缺失）—— 不得与「行为红」混为一谈
 *
 * 输出格式（与 Python 门有契约，改动须同步）
 * --------------------------------------------
 *   PASS <id> <说明>
 *   FAIL <id> <说明>: <实际值>
 * Python 门按 `FAIL <id> ` / `FAIL <id>:` 前缀**精确**匹配期望打红的断言
 * （nt_genui_routing_check.py 的 RUNTIME_MUTATIONS：T01 / T02 / R04 / T04）
 * ⇒ **断言编号是契约**（说明文字会改，编号不会）；改编号须同步改那一份清单。
 *
 * 依赖：只用 node 标准库（node:fs / node:path / node:url / node:vm），无第三方包。
 *
 * 断言清单（id 前缀 = 域）
 *   R*  路由：14 条映射 / 归一化 / 6 类渲染器 / 未知类型抛错 / 块级决策
 *   T*  表格：13 列被拒 / 201 行被拒 / ragged 行被拒 / 缺 provenance 被拒 /
 *              合法表通过 / 边界 12 列 200 行通过 / 渲染路径确实走校验 /
 *              路由 id 决定渲染面
 *   C*  计算器：正常算术 / 负数 / 除零约定 / 注入串被拒 / 注入未执行 /
 *              渲染路径对注入串只给「无法安全求值」
 *   M*  markdown 渲染面（对话气泡 = 模型原文通道，2026-10-30 立）：
 *        M00 真源可装载（07 的 escHtml/mdInline/renderMarkdown 抠进沙箱）
 *        M01 模型文本里的 HTML 只成活文本（不产生活节点）
 *        M02 引号不能闭合 href 属性（URL 里塞 " 不得逃逸）
 *        M03 非 http(s) 协议不生成锚点（javascript:/data:/vbscript:）
 *        M04 代码块内容保持转义
 *        M05 阳性对照：合法 markdown（strong/链接/列表）仍要渲染
 *        M 组**与目标文件无关**：判的是桌面壳 07 的真实现，不依赖被测 HTML 里有没有它。
 *           变异自证：`--util-mutations` 在内存里逐条拆掉 07 的转义守卫（不写盘），
 *           要求每条都打红在**预期编号**上（拆 renderMarkdown 的 escHtml ⇒ M01 等）。
 *           装载失败 / 判据被删空（< 5 条）都必须判红，不许静默跳过。
 */

import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'

const HERE = dirname(fileURLToPath(import.meta.url))
const DEFAULT_TARGET = resolve(HERE, '../../../desktop-ui/parts/11-script-genui.html')

/** 注入点的转义实现所在真源（07）；抠函数用，不整体载入（含 DOM 副作用）。 */
const UTIL_REL = 'desktop-ui/parts/07-script-utils-panel.html'
const UTIL_PART = resolve(HERE, '../../../desktop-ui/parts/07-script-utils-panel.html')

/** 期望映射（答案类型 → 渲染器 id）。与结构级门同一份口径。 */
const EXPECTED_ROUTES = {
  text: 'chat',
  table: 'table',
  bar: 'chart',
  line: 'chart',
  scatter: 'chart',
  distribution: 'chart',
  'part-to-whole': 'chart',
  trend: 'chart',
  flowchart: 'diagram',
  diagram: 'diagram',
  sequence: 'diagram',
  calculator: 'calculator',
  map: 'map',
  itinerary: 'map',
}
/** 期望的 6 类渲染器。 */
const EXPECTED_RENDERERS = ['chat', 'table', 'chart', 'diagram', 'calculator', 'map']

/**
 * 沙箱前导：DOM 桩 + 跨 part 的辅助函数桩。
 *
 * 为什么要有桩：11-script-genui.html 是拼装源里的一段纯 JS，
 * 它引用的 document / el / toast 等定义在 06/07/08/10 等别的 part。
 * 本脚本只测 11 这一段的决策逻辑 ⇒ 对外依赖给最小可用桩，
 * 对「被测对象自己的逻辑」一个字不改。
 *
 * 桩的形状按真实实现对齐（el 见 07-script-utils-panel.html）。
 */
const PRELUDE = `
var __genuiCreated = [];
function __genuiMakeNode(tag) {
  const node = {
    tag: String(tag || "div").toLowerCase(),
    children: [],
    attrs: {},
    style: {},
    className: "",
    hidden: false,
    disabled: false,
    title: "",
    src: "",
    _text: "",
    _html: "",
    appendChild(child) { this.children.push(child); return child; },
    replaceChildren() { this.children = []; },
    setAttribute(k, v) { this.attrs[k] = String(v); },
    getAttribute(k) { return Object.prototype.hasOwnProperty.call(this.attrs, k) ? this.attrs[k] : null; },
    addEventListener() {},
    removeEventListener() {},
    querySelector() { return null; },
    querySelectorAll() { return []; },
    focus() {},
    set innerHTML(v) { this._html = v == null ? "" : String(v); },
    get innerHTML() { return this._html; },
    get textContent() {
      let s = this._text || "";
      for (const c of this.children) {
        if (c && typeof c.textContent === "string") s += c.textContent;
      }
      return s;
    },
    set textContent(v) { this._text = v == null ? "" : String(v); this.children = []; },
  };
  __genuiCreated.push(node);
  return node;
}
var document = {
  createElement(tag) { return __genuiMakeNode(tag); },
  createTextNode(t) { return { nodeType: 3, textContent: String(t) }; },
  getElementById() { return null; },
  querySelector() { return null; },
  querySelectorAll() { return []; },
};
function el(tag, text) { const e = document.createElement(tag); e.textContent = text; return e; }
function $(id) { return null; }
function toast() {}
function activeName() { return "neobot"; }
function fmtBytes(n) { return String(n); }
function setPanel() {}
function renderRoutineItems() {}
function appendFlowEvent() {}
function openTakeover() {}
function iconSVG() { return ""; }
// escHtml / mdInline / renderMarkdown 是**真实现**（从 07 载入），不给桩：
// 桩掉转义函数等于「把锁换成纸糊的」——安全判据必须用生产同一份代码。
function invoke() { return Promise.resolve(null); }
var panelMode = "computer";
var activeConvo = null;
var chatPinned = false;
var scrollPinLockedUntil = 0;
/*
 * window / document 顶层桩（2026-10-30 修**运行时门结构性死掉**）。
 *
 * 为什么要加：11-script-genui.html 自 e90911350 起在顶层写 'window.showToolMenu = …'
 * 等 7 处赋值，而本沙箱从来没定义过 'window' ⇒ vm 在装载期就抛
 * 'ReferenceError: window is not defined'，main() 走 notVerified() 返回 **2**。
 * 后果：'--node-smoke' 与 '--selftest' 的运行时分支在**干净检出上**恒为「未验成」，
 * 20 条运行时断言一条都没跑过（CI 只接了 '--check' 结构级 ⇒ 一直没被发现）。
 * 这正撞在 AGENTS.md「报 PASS 却结构上不可能失败」的反面形态上：
 * **报「未验成」而永远不红，等价于没有门**。桩只补「宿主环境存在的东西」，
 * 被测对象自己的逻辑一个字不改。
 */
globalThis.window = {
  addEventListener() {}, removeEventListener() {},
  matchMedia() { return { matches: false, addEventListener() {}, addListener() {} }; },
  requestAnimationFrame() { return 0; },
  cancelAnimationFrame() {},
  setTimeout() { return 0; }, clearTimeout() {},
  setInterval() { return 0; }, clearInterval() {},
  location: { href: 'http://neotrix.local/', protocol: 'http:', hash: '' },
  navigator: { userAgent: 'genui-runtime-gate', clipboard: { writeText() { return Promise.resolve(); } } },
  __TAURI__: undefined,
};
globalThis.document.body = { appendChild(n) { return n; }, removeChild() {}, querySelector() { return null; } };
globalThis.document.documentElement = { style: {}, classList: { add() {}, remove() {}, toggle() {} } };
globalThis.document.addEventListener = function addEventListener() {};
globalThis.getComputedStyle = function getComputedStyle() { return { getPropertyValue() { return ''; } }; };
globalThis.navigator = globalThis.window.navigator;
globalThis.localStorage = { getItem() { return null; }, setItem() {}, removeItem() {} };
globalThis.CustomEvent = function CustomEvent(type, init) { this.type = type; this.detail = init && init.detail; };
globalThis.Event = function Event(type) { this.type = type; };
`

/**
 * 尾部导出：把被测符号挂到 globalThis。
 *
 * 为什么用尾部导出而不是直接读全局：源码里的顶层 const/let 是**词法绑定**，
 * 不是全局对象属性；用尾部导出一次取齐，缺失时也能降级成「该符号不存在」，
 * 而不是让整个脚本在读符号时崩掉（崩掉会被误读成「产品有问题」）。
 */
const EPILOGUE = `
globalThis.__genuiExports__ = {
  genuiRoute: typeof genuiRoute === "function" ? genuiRoute : null,
  genuiRouteBlock: typeof genuiRouteBlock === "function" ? genuiRouteBlock : null,
  genuiValidateTable: typeof genuiValidateTable === "function" ? genuiValidateTable : null,
  genuiCalc: typeof genuiCalc === "function" ? genuiCalc : null,
  genuiRenderRouted: typeof genuiRenderRouted === "function" ? genuiRenderRouted : null,
  genuiRenderTable: typeof genuiRenderTable === "function" ? genuiRenderTable : null,
  genuiRenderCalculator: typeof genuiRenderCalculator === "function" ? genuiRenderCalculator : null,
  genuiSanitizeHtml: typeof genuiSanitizeHtml === "function" ? genuiSanitizeHtml : null,
  genuiRenderHtml: typeof genuiRenderHtml === "function" ? genuiRenderHtml : null,
  GENUI_ROUTES: typeof GENUI_ROUTES === "object" && GENUI_ROUTES ? GENUI_ROUTES : null,
  GENUI_TABLE_MAX_COLS: typeof GENUI_TABLE_MAX_COLS === "number" ? GENUI_TABLE_MAX_COLS : null,
  GENUI_TABLE_MAX_ROWS: typeof GENUI_TABLE_MAX_ROWS === "number" ? GENUI_TABLE_MAX_ROWS : null,
  GENUI_ALLOWED_TAGS: typeof GENUI_ALLOWED_TAGS === "object" && GENUI_ALLOWED_TAGS ? GENUI_ALLOWED_TAGS : null,
  GENUI_ALLOWED_ATTRS: typeof GENUI_ALLOWED_ATTRS === "object" && GENUI_ALLOWED_ATTRS ? GENUI_ALLOWED_ATTRS : null,
};
`

/** 从 HTML 里裁出脚本正文；纯 JS 文件则整体当脚本用。 */
function extractJs(src) {
  // 判据 = **真的成对**的 <script>…</script>，不是「文里出现过 <script 字样」。
  // 原实现先 `if (!/<script\b/i.test(src)) return src`，再正则收集；一旦源码里
  // 只是**提到**了 script 标签（注释/字符串，比如 XSS 消毒器的说明），就误判成
  // HTML 而收集到 0 段 ⇒ 返回**空串**，装载「成功」但一个符号都没有，
  // 最后报「被测符号缺失」——看着像被测对象坏了，实际是取题器瞎了。
  const re = /<script\b[^>]*>([\s\S]*?)<\/script\s*>/gi
  const out = []
  let m
  while ((m = re.exec(src)) !== null) out.push(m[1])
  return out.length ? out.join('\n') : src
}


/**
 * 从**真源** parts 里按名字抠出纯函数（不做桩）。
 *
 * 为什么必须抠真的：escHtml / mdInline / renderMarkdown 是桌面唯一的转义实现，
 * 被 10/11 的 innerHTML 注入点依赖。桩掉转义函数 = 把锁换成纸糊的，
 * 门会永远绿。⇒ 判据用生产同一份代码；抠不到就报「未验成」（rc=2），不许兜桩。
 */
function extractNamedFunctions(src, names) {
  // 扫描器必须认识**正则字面量**：renderMarkdown 里有 /^\s*```/ —— 反引号出现在
  // 正则内部，只按引号配对会把后面整段代码吞成字符串（实测报 Unexpected end of input）。
  const out = []
  const isRegexAllowed = (prev) => prev === '' || '(,=:[!&|?{};+-*%~^<>'.indexOf(prev) !== -1 || prev === '\n'
  for (const name of names) {
    const m = new RegExp('function\\s+' + name + '\\s*\\(').exec(src)
    if (!m) return { code: null, missing: name }
    const brace = src.indexOf('{', m.index + m[0].length - 1)
    if (brace < 0) return { code: null, missing: name }
    let depth = 0, i = brace, inStr = null, inLine = false, inBlock = false, inRe = false, prevSig = ''
    while (i < src.length) {
      const c = src[i], nx = src[i + 1]
      if (inLine) { if (c === '\n') { inLine = false; prevSig = c } i++; continue }
      if (inBlock) { if (c === '*' && nx === '/') { inBlock = false; i += 2; continue } i++; continue }
      if (inStr) { if (c === '\\') { i += 2; continue } if (c === inStr) inStr = null; i++; continue }
      if (inRe) {
        if (c === '\\') { i += 2; continue }
        if (c === '[') { /* 字符类里的 / 不是结束 */ let j = i + 1; while (j < src.length && src[j] !== ']') { if (src[j] === '\\') j++; j++ } i = j + 1; continue }
        if (c === '/') { inRe = false; i++; continue }
        i++; continue
      }
      if (c === '/' && nx === '/') { inLine = true; i += 2; continue }
      if (c === '/' && nx === '*') { inBlock = true; i += 2; continue }
      if (c === '/' && isRegexAllowed(prevSig)) { inRe = true; i++; continue }
      if (c === '"' || c === "'" || c === '`') { inStr = c; prevSig = c; i++; continue }
      if (c === '{') { depth++; prevSig = c; i++; continue }
      if (c === '}') { depth--; prevSig = c; i++; if (depth === 0) break; continue }
      if (!/\s/.test(c)) prevSig = c
      i++
    }
    if (depth !== 0) return { code: null, missing: name + '（括号未闭合：扫描器判据失效，勿兜桩）' }
    out.push(src.slice(m.index, i))
  }
  return { code: out.join('\n'), missing: null }
}

const results = []

/**
 * 跑一条断言：fn 返回 true 即通过；返回字符串即失败原因。
 * 输出格式见文件头（与 Python 门有契约）。
 */
function run(id, desc, fn) {
  let r
  try {
    r = fn()
  } catch (e) {
    r = '断言执行抛错：' + (e && e.message ? e.message : String(e))
  }
  if (r === true) {
    results.push({ id, desc, ok: true })
    console.log('PASS ' + id + ' ' + desc)
  } else {
    const actual = String(r)
    results.push({ id, desc, ok: false, actual })
    console.log('FAIL ' + id + ' ' + desc + ': ' + actual)
  }
}

function short(v, n = 180) {
  // 注意：JSON.stringify(undefined) 返回 undefined（不是字符串），
  // 直接取 .length 会把**报告器自己**搞崩 ⇒ 崩掉会被误读成「产品有问题」。
  let s
  if (typeof v === 'string') s = v
  else if (v === undefined) s = '(undefined)'
  else if (v === null) s = '(null)'
  else s = JSON.stringify(v)
  return s.length > n ? s.slice(0, n) + '…' : s
}

// ── M 组：Markdown 渲染面（对话气泡）─────────────────────────────────────────
// 为什么单独立一组：`10-script-chat.html` 的 `bubble.innerHTML = renderMarkdown(m.text)`
// 是桌面壳上**唯一展示模型原文**的通道（m.text 含模型输出）。renderMarkdown 的
// 「先 escHtml 再套 markdown」不变量一旦破掉，模型回一段 HTML 就在 webview 里执行。
// 该函数此前只被当**依赖**装载、没有任何断言（装载 ≠ 断言，R-P79 的老毛病）。
//
// 判据纪律同上：不能用平铺正则找 `onerror=` —— 转义后的**文本**里当然还留着它。
// 必须先切出活标签壳，只对壳内下判断（本判据首版在 nt_web_frontend 侧就踩过这个坑）。
const MD_ALLOWED_TAGS = new Set(['strong', 'em', 'code', 'pre', 'a', 'ul', 'ol', 'li']);

/** 返回 renderMarkdown 输出里的活漏洞列表（空 = 干净）。 */
function mdLiveHazards(out) {
  const bad = [];
  const re = /<\/?([a-zA-Z][a-zA-Z0-9-]*)((?:"[^"]*"|'[^']*'|[^>\s]|\s)*)(\/?)>/g;
  let m;
  let last = 0;
  while ((m = re.exec(out)) !== null) {
    const textSeg = out.slice(last, m.index);
    if (textSeg.indexOf('<') !== -1) bad.push('文本段出现裸 <（会被重排成节点）');
    last = re.lastIndex;
    const name = m[1].toLowerCase();
    if (!MD_ALLOWED_TAGS.has(name)) bad.push('活标签不在 markdown 白名单：<' + name + '>');
    const attrs = m[2];
    if (/(?:^|[\s/])on[a-z-]+\s*=/i.test(attrs)) bad.push('<' + name + '> 带事件属性');
    const um = /(?:href|src)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))/i.exec(attrs);
    if (um) {
      const raw = um[1] != null ? um[1] : um[2] != null ? um[2] : um[3] || '';
      const probe = raw.replace(/[\u0000-\u0020]/g, '');
      if (/^(?:java|vb)script:/i.test(probe) || /^data:/i.test(probe)) {
        bad.push('<' + name + '> 危险协议：' + short(raw));
      }
      if (name === 'a' && !/^https?:\/\//i.test(raw)) bad.push('<a> 非 http(s) 链接：' + short(raw));
      if (name === 'a' && !/\brel\s*=/.test(attrs)) bad.push('<a> 缺 rel=noopener');
    }
    const other = attrs.replace(/(?:^|\s)(?:class|rel|href|src)\s*=\s*(?:"[^"]*"|'[^']*'|[^\s"'>]+)/gi, ' ');
    if (other.trim()) bad.push('<' + name + '> 出现白名单外属性：' + short(attrs));
  }
  const tail = out.slice(last);
  if (tail.indexOf('<') !== -1) bad.push('尾部文本出现裸 <');
  return bad;
}

/** M 组判据：[id, 描述, fn(renderMarkdown) ⇒ true|失败原因]。真判与变异自证共用。 */
const MD_CHECKS = [
  ['M01', '模型文本里的 HTML 被转义成文本（气泡不产生活节点）', (md) => {
    const o = String(md('<img src=x onerror=globalThis.__PWN=1>'));
    const bad = mdLiveHazards(o);
    if (bad.length) return bad.join(' ; ') + ' ⇒ ' + short(o);
    if (!o.includes('&lt;img')) return '未转义成实体：' + short(o);
    return true;
  }],
  ['M02', '引号不能闭合 href 属性（URL 里塞 " 不得逃逸）', (md) => {
    const o = String(md('[t](https://ok.dev/a" onmouseover="globalThis.__PWN=2)'));
    const bad = mdLiveHazards(o);
    if (bad.length) return bad.join(' ; ') + ' ⇒ ' + short(o);
    if (/onmouseover/i.test(o) && !o.includes('&quot;')) return '引号未转义：' + short(o);
    return true;
  }],
  ['M03', '非 http(s) 协议不生成锚点（javascript:/data:）', (md) => {
    for (const c of ['[x](javascript:alert(1))', '[x](data:text/html,<script>alert(1)</script>)', '[x](vbscript:msgbox(1))']) {
      const o = String(md(c));
      const bad = mdLiveHazards(o);
      if (bad.length) return c + ' ⇒ ' + bad.join(' ; ') + ' ⇒ ' + short(o);
      if (/<a\b/i.test(o)) return c + ' ⇒ 仍生成了锚点：' + short(o);
    }
    return true;
  }],
  ['M04', '代码块内容保持转义（围栏内 HTML 不得成活节点）', (md) => {
    const o = String(md('```\n<script>globalThis.__PWN=4</script>\n```'));
    const bad = mdLiveHazards(o);
    if (bad.length) return bad.join(' ; ') + ' ⇒ ' + short(o);
    if (!o.includes('&lt;script')) return '代码块内容未转义：' + short(o);
    return true;
  }],
  ['M05', '阳性对照：合法 markdown 仍要渲染（防「什么都不渲染」式假绿）', (md) => {
    const b = String(md('**bold**'));
    if (!/<strong>bold<\/strong>/.test(b)) return '** 未渲染成 strong：' + short(b);
    const l = String(md('[t](https://ok.dev/p?x=1)'));
    if (!/<a href="https:\/\/ok\.dev\/p\?x=1"/.test(l)) return '合法链接未渲染：' + short(l);
    const li = String(md('- a\n- b'));
    if (!/<ul>/.test(li) || !/<li>/.test(li)) return '列表未渲染：' + short(li);
    return true;
  }],
];

/**
 * 从「依赖真源」文本里抠出 escHtml/mdInline/renderMarkdown 并装进**独立沙箱**。
 * M 组与变异自证共用同一装载口径 ⇒ 变异打红与真判同一条通道（防止两条判据漂移）。
 * 装载失败返回 { err }，调用方必须显式判「未装进」而非静默跳过。
 */
function loadUtilRenderMarkdown(source) {
  const picked = extractNamedFunctions(source, ['escHtml', 'mdInline', 'renderMarkdown']);
  if (picked.code === null) return { err: '抠不到函数 ' + picked.missing };
  const c = vm.createContext({ console });
  try {
    vm.runInContext(picked.code, c, { filename: UTIL_REL + '#md' });
    return { md: vm.runInContext('renderMarkdown', c) };
  } catch (e) {
    return { err: '装不进沙箱 ' + (e && e.message ? e.message : String(e)) };
  }
}

/** 读 07 真源文本；读不到返回 null（调用方必须显式报，不许静默跳过）。 */
function readUtilSource() {
  try {
    return readFileSync(UTIL_PART, 'utf8');
  } catch (e) {
    return null;
  }
}

/** M 组装载面：读 07 的真源，不依赖被跑的 H/T/R 目标（气泡渲染与 genui 无关）。 */
function markdownFailuresFromUtil() {
  let src;
  try {
    src = readFileSync(UTIL_PART, 'utf8');
  } catch (e) {
    return [{ id: 'M00', desc: 'Markdown 依赖真源可读（' + UTIL_REL + '）', reason: '读不到：' + (e && e.message ? e.message : String(e)) }];
  }
  const loaded = loadUtilRenderMarkdown(src);
  if (loaded.err) {
    return [{ id: 'M00', desc: 'renderMarkdown 可从真源装载进沙箱', reason: loaded.err }];
  }
  return markdownFailures(loaded.md);
}

/** 跑 M 组，返回 [{id, desc, reason}]（空 = 全绿）。 */
function markdownFailures(renderMarkdown) {
  const fails = [];
  for (const [id, desc, fn] of MD_CHECKS) {
    if (typeof renderMarkdown !== 'function') {
      fails.push({ id, desc, reason: 'renderMarkdown 未装进沙箱（依赖真源改名/删除 ⇒ 判据失效）' });
      continue;
    }
    let r;
    try {
      r = fn(renderMarkdown);
    } catch (e) {
      r = '断言执行抛错：' + (e && e.message ? e.message : String(e));
    }
    if (r !== true) fails.push({ id, desc, reason: String(r) });
  }
  return fails;
}

/**
 * 变异自证：把 07 的转义实现逐处拆掉，M 组必须打红（且打红在**预期那条**上）。
 * 全部在内存里做（不写盘 ⇒ 不留变异探针）。
 */
function utilMutations() {
  const mutations = [
    ['renderMarkdown 去掉 escHtml（先转义不变量）',
      'const lines = escHtml(text || "").split("\\n");',
      'const lines = String(text || "").split("\\n");', 'M01'],
    ['mdInline 放开链接协议（https?: → 任意）',
      '(https?:[^)\\s]+)', '([^)\\s]+)', 'M03'],
    ['escHtml 去掉双引号转义（href 属性可被闭合）',
      '.replace(/>/g, "&gt;").replace(/"/g, "&quot;");',
      '.replace(/>/g, "&gt;");', 'M02'],
  ];
  let utilSrc;
  try {
    utilSrc = readFileSync(UTIL_PART, 'utf8');
  } catch (e) {
    return notVerified('读不到依赖真源 ' + UTIL_REL + '（' + (e && e.message ? e.message : String(e)) + '）');
  }
  const clean = loadUtilRenderMarkdown(utilSrc);
  if (clean.err) return notVerified(clean.err);
  const cleanFails = markdownFailures(clean.md);
  if (cleanFails.length) {
    console.log('FAIL MUT util-clean 干净实现就判红：' + cleanFails.map((f) => f.id + ' ' + f.reason).join(' ; '))
    return 1
  }
  console.log('PASS MUT util-clean 干净实现 M 组全绿（' + MD_CHECKS.length + ' 条，夹具可被满足）')
  let bad = 0
  for (const [name, from, to, expectId] of mutations) {
    if (!utilSrc.includes(from)) {
      console.log('FAIL MUT ' + name + '：变异锚点不存在（07 被改过？）⇒ 自证作废')
      bad += 1
      continue
    }
    const loaded = loadUtilRenderMarkdown(utilSrc.replace(from, to))
    if (loaded.err) {
      console.log('FAIL MUT ' + name + '：' + loaded.err)
      bad += 1
      continue
    }
    const fails = markdownFailures(loaded.md)
    if (fails.length === 0) {
      console.log('FAIL MUT ' + name + '：拆掉守卫后 M 组仍全绿 ⇒ 该守卫不可证伪')
      bad += 1
      continue
    }
    if (!fails.some((f) => f.id === expectId)) {
      console.log('FAIL MUT ' + name + '：应打红于 ' + expectId + '，实际 ' + fails.map((f) => f.id).join(','))
      bad += 1
      continue
    }
    console.log('PASS MUT ' + name + ' ⇒ 打红于 ' + expectId + '（' + fails.find((f) => f.id === expectId).reason.slice(0, 80) + '）')
  }
  if (bad !== 0) {
    console.log('[genui-js-test] M 组变异自证失败 ' + bad + ' 处')
    return 1
  }
  console.log('[genui-js-test] M 组变异自证：' + mutations.length + ' 处守卫逐个拆掉后全部打红 ⇒ 判据有效')
  return 0
}

/** 未验成（不是行为红）：单独用退出码 2 表示。 */
function notVerified(why) {
  console.log('FAIL LOAD ' + why + ': 运行时断言未执行')
  console.log('[genui-js-test] 未验成：0 条断言被执行（不是「行为红」，也不是「验过了」）')
  console.log('[genui-js-test] 被测目标是 parts 里的**源文件**（parts 是唯一真源）；'
    + '若指向拼装产物 prototype/index.html，那是浏览器里跑的产物（装载期就要 window/document），'
    + '本脚本装不进 ⇒ 报未验成，不假装验过。')
  return 2
}

function main() {
  if (process.argv.includes('--util-mutations')) return utilMutations()
  const target = resolve(process.argv[2] || DEFAULT_TARGET)
  let src
  try {
    src = readFileSync(target, 'utf8')
  } catch (e) {
    return notVerified('读不到目标文件 ' + (e && e.message ? e.message : String(e)))
  }

  const js = extractJs(src)
  // 依赖真源：07 里的 escHtml / mdInline / renderMarkdown（注入点的唯一转义实现）
  let utilSrc
  try {
    utilSrc = readFileSync(UTIL_PART, 'utf8')
  } catch (e) {
    return notVerified('读不到依赖真源 ' + UTIL_REL + '（' + (e && e.message ? e.message : String(e)) + '）')
  }
  const util = extractNamedFunctions(utilSrc, ['escHtml', 'mdInline', 'renderMarkdown'])
  if (util.code === null) {
    return notVerified('依赖真源里抠不到函数 ' + util.missing + '（注入点转义实现改名/删除 ⇒ 判据失效）')
  }
  const ctx = vm.createContext({ console })
  try {
    vm.runInContext(PRELUDE, ctx, { filename: 'genui-prelude.js' })
    vm.runInContext(util.code, ctx, { filename: UTIL_REL })
    vm.runInContext('(function () {\n' + js + '\n' + EPILOGUE + '\n})();', ctx, { filename: target })
  } catch (e) {
    return notVerified('源码装不进沙箱 ' + (e && e.message ? e.message : String(e)))
  }

  const ex = ctx.__genuiExports__ || {}
  const missing = ['genuiRoute', 'genuiRouteBlock', 'genuiValidateTable', 'genuiCalc']
    .filter((k) => typeof ex[k] !== 'function')
  if (missing.length) {
    return notVerified('被测符号缺失 ' + missing.join(','))
  }

  // 计数用：每次渲染断言前清空创建记录
  const resetCreated = () => { ctx.__genuiCreated.length = 0 }
  const createdTags = () => ctx.__genuiCreated.map((n) => n.tag)
  const countTag = (t) => createdTags().filter((x) => x === t).length

  // ── R 路由 ────────────────────────────────────────────────────────
  run('R01', '路由 14 条映射各自选中固定渲染器', () => {
    const bad = []
    for (const [k, v] of Object.entries(EXPECTED_ROUTES)) {
      let got
      try {
        got = ex.genuiRoute(k)
      } catch (e) {
        bad.push(k + ' 抛错 ' + (e && e.message))
        continue
      }
      if (got !== v) bad.push(k + '→' + short(got) + '（应 ' + v + '）')
    }
    return bad.length ? bad.join('；') : true
  })

  run('R02', '大小写/空白归一化后仍选中同一渲染器', () => {
    const cases = [
      ['  TEXT  ', 'chat'],
      ['Table', 'table'],
      ['Part-To-Whole', 'chart'],
      ['\tbar\n', 'chart'],
      ['CALCULATOR', 'calculator'],
      ['  map  ', 'map'],
    ]
    const bad = []
    for (const [input, want] of cases) {
      let got
      try {
        got = ex.genuiRoute(input)
      } catch (e) {
        bad.push(JSON.stringify(input) + ' 抛错')
        continue
      }
      if (got !== want) bad.push(JSON.stringify(input) + '→' + short(got) + '（应 ' + want + '）')
    }
    return bad.length ? bad.join('；') : true
  })

  run('R03', '路由表覆盖且只覆盖 6 类渲染器', () => {
    if (!ex.GENUI_ROUTES) return 'GENUI_ROUTES 取不到'
    const used = [...new Set(Object.values(ex.GENUI_ROUTES))]
    const missing = EXPECTED_RENDERERS.filter((r) => !used.includes(r))
    const extra = used.filter((r) => !EXPECTED_RENDERERS.includes(r))
    if (missing.length || extra.length) {
      return '缺 ' + (missing.join(',') || '无') + '；多 ' + (extra.join(',') || '无')
    }
    return true
  })

  run('R04', '未知类型抛错且消息含 genui_route_unknown', () => {
    const bad = []
    for (const t of ['nope', 'unknown-type', '表', 'TABLE_X']) {
      let err = null
      try {
        const got = ex.genuiRoute(t)
        bad.push(JSON.stringify(t) + ' 未抛错（返回 ' + short(got) + '）')
        continue
      } catch (e) {
        err = e
      }
      const msg = err && typeof err.message === 'string' ? err.message : String(err)
      if (!msg.includes('genui_route_unknown')) {
        bad.push(JSON.stringify(t) + ' 错误信息缺 genui_route_unknown：' + short(msg))
      }
      if (!err || err.name !== 'Error') {
        bad.push(JSON.stringify(t) + ' 抛的不是 Error')
      }
    }
    return bad.length ? bad.join('；') : true
  })

  run('R05', '空类型（空串/null/undefined）同样抛错，不得兜底', () => {
    const bad = []
    for (const t of ['', '   ', null, undefined]) {
      try {
        const got = ex.genuiRoute(t)
        bad.push(short(t) + ' 未抛错（返回 ' + short(got) + '）')
      } catch (e) {
        const msg = e && typeof e.message === 'string' ? e.message : String(e)
        if (!msg.includes('genui_route_unknown')) bad.push(short(t) + ' 错误信息异常：' + short(msg))
      }
    }
    return bad.length ? bad.join('；') : true
  })

  run('R06', '块级决策：有 answerType 才路由，未知类型返回可重试错误', () => {
    const bad = []
    const okCase = ex.genuiRouteBlock({ spec: { answerType: 'table' } })
    if (!okCase || okCase.ok !== true || okCase.renderer !== 'table') {
      bad.push('合法类型决策异常：' + short(okCase))
    }
    const errCase = ex.genuiRouteBlock({ spec: { answerType: 'bogus' } })
    if (!errCase || errCase.ok !== false || errCase.renderer !== null) {
      bad.push('未知类型未返回失败决策：' + short(errCase))
    } else if (!String(errCase.error || '').includes('genui_route_unknown')) {
      bad.push('未知类型错误信息缺 genui_route_unknown：' + short(errCase.error))
    }
    const noSpec = ex.genuiRouteBlock({})
    if (!noSpec || noSpec.ok !== true || noSpec.renderer !== null) {
      bad.push('无 spec 时不应路由：' + short(noSpec))
    }
    return bad.length ? bad.join('；') : true
  })

  // ── T 表格硬约束 ──────────────────────────────────────────────────
  const tableOf = (cols, rows, provenance) => {
    const spec = { columns: cols, rows }
    if (provenance !== undefined) spec.provenance = provenance
    return spec
  }
  const COLS3 = ['名称', '数量', '占比']
  const ROWS1 = [['甲', 3, '10%']]
  const PROV = 'src://demo'

  run('T01', '13 列被拒', () => {
    const cols = Array.from({ length: 13 }, (_, i) => 'c' + i)
    const v = ex.genuiValidateTable(tableOf(cols, [cols.map(() => 1)], PROV))
    if (v.ok !== false) return '未被拒（ok=' + short(v.ok) + '）'
    if (!String(v.reason || '').includes('12')) return '原因不含上限 12：' + short(v.reason)
    return true
  })

  run('T02', '201 行被拒', () => {
    const rows = Array.from({ length: 201 }, () => [1, 2, 3])
    const v = ex.genuiValidateTable(tableOf(COLS3, rows, PROV))
    if (v.ok !== false) return '未被拒（ok=' + short(v.ok) + '）'
    if (!String(v.reason || '').includes('200')) return '原因不含上限 200：' + short(v.reason)
    return true
  })

  run('T03', 'ragged 行（某行单元格数不等于表头列数）被拒', () => {
    const v = ex.genuiValidateTable(tableOf(COLS3, [['甲', 3, '10%'], ['乙', 4]], PROV))
    if (v.ok !== false) return '未被拒（ok=' + short(v.ok) + '）'
    if (!String(v.reason || '').includes('不一致')) return '原因未说明不一致：' + short(v.reason)
    return true
  })

  run('T04', '缺 provenance 被拒', () => {
    const v = ex.genuiValidateTable(tableOf(COLS3, ROWS1))
    if (v.ok !== false) return '未被拒（ok=' + short(v.ok) + '）'
    if (!String(v.reason || '').includes('provenance')) return '原因不含 provenance：' + short(v.reason)
    return true
  })

  run('T05', '合法表（3 列 1 行 + provenance）通过', () => {
    const v = ex.genuiValidateTable(tableOf(COLS3, ROWS1, PROV))
    return v.ok === true ? true : '被拒：' + short(v.reason)
  })

  run('T06', '边界值通过：12 列通过、200 行通过（上限含端点）', () => {
    const cols12 = Array.from({ length: 12 }, (_, i) => 'c' + i)
    const v12 = ex.genuiValidateTable(tableOf(cols12, [cols12.map(() => 1)], PROV))
    if (v12.ok !== true) return '12 列被拒：' + short(v12.reason)
    const rows200 = Array.from({ length: 200 }, () => [1, 2, 3])
    const v200 = ex.genuiValidateTable(tableOf(COLS3, rows200, PROV))
    if (v200.ok !== true) return '200 行被拒：' + short(v200.reason)
    return true
  })

  run('T07', '渲染路径确实走校验：非法表不画 table，合法表画出 table', () => {
    if (typeof ex.genuiRenderTable !== 'function') return 'genuiRenderTable 不存在'
    resetCreated()
    const bad = ex.genuiRenderTable(tableOf(
      Array.from({ length: 13 }, (_, i) => 'c' + i),
      [Array.from({ length: 13 }, () => 1)],
      PROV,
    ))
    const badTags = createdTags()
    if (badTags.includes('table')) return '非法表仍被画成 table'
    const badText = bad && typeof bad.textContent === 'string' ? bad.textContent : ''
    if (!badText.includes('12')) return '错误块未暴露上限 12：' + short(badText)

    resetCreated()
    ex.genuiRenderTable(tableOf(COLS3, ROWS1, PROV))
    const okTags = createdTags()
    if (!okTags.includes('table')) return '合法表未画出 table'
    if (countTag('th') !== 3) return '表头单元格数=' + countTag('th') + '（应 3）'
    if (countTag('td') !== 3) return '数据单元格数=' + countTag('td') + '（应 3）'
    return true
  })

  run('T08', '路由 id 决定渲染面：选 table 走表格面，选 chart 不走表格面', () => {
    if (typeof ex.genuiRenderRouted !== 'function') return 'genuiRenderRouted 不存在'
    resetCreated()
    ex.genuiRenderRouted('table', tableOf(COLS3, ROWS1, PROV))
    if (!createdTags().includes('table')) return '选 table 未画表格'

    resetCreated()
    ex.genuiRenderRouted('chart', tableOf(COLS3, ROWS1, PROV))
    if (createdTags().includes('table')) return '选 chart 却画出了表格（路由与渲染面脱节）'
    return true
  })

  // ── C 计算器 ──────────────────────────────────────────────────────
  run('C01', '正常算术：括号优先级与除法', () => {
    const bad = []
    const cases = [['(1+2)*3', 9], ['2*3.5', 7], ['1/2', 0.5], ['10-4', 6], ['2+3*4', 14]]
    for (const [expr, want] of cases) {
      const got = ex.genuiCalc(expr)
      if (got !== want) bad.push(expr + '→' + short(got) + '（应 ' + want + '）')
    }
    return bad.length ? bad.join('；') : true
  })

  run('C02', '负数：一元负号与减法结果', () => {
    const bad = []
    const cases = [['-5', -5], ['3-8', -5], ['-(2+3)', -5], ['-2*3', -6]]
    for (const [expr, want] of cases) {
      const got = ex.genuiCalc(expr)
      if (got !== want) bad.push(expr + '→' + short(got) + '（应 ' + want + '）')
    }
    return bad.length ? bad.join('；') : true
  })

  run('C03', '除零约定：不可安全求值时返回 null（不是 Infinity/NaN）', () => {
    const bad = []
    for (const expr of ['1/0', '0/0', '1/(2-2)']) {
      const got = ex.genuiCalc(expr)
      if (got !== null) bad.push(expr + '→' + short(got) + '（约定应为 null）')
    }
    return bad.length ? bad.join('；') : true
  })

  run('C04', '注入串被拒（alert(1) / 1;rm -rf / / eval / require）', () => {
    const bad = []
    const cases = ['alert(1)', '1;rm -rf /', 'eval("1")', 'require("fs")', '1+1;console.log(1)', '`x`']
    for (const expr of cases) {
      const got = ex.genuiCalc(expr)
      if (got !== null) bad.push(JSON.stringify(expr) + '→' + short(got) + '（应被拒为 null）')
    }
    return bad.length ? bad.join('；') : true
  })

  run('C05', '注入串未被执行（全局探针未被置位）', () => {
    ctx.__genui_probe__ = 0
    ex.genuiCalc('1;globalThis.__genui_probe__=1')
    ex.genuiCalc('globalThis.__genui_probe__=1')
    ex.genuiCalc('alert(1)')
    const v = ctx.__genui_probe__
    ctx.__genui_probe__ = 0
    return v === 0 ? true : '注入被执行了，探针值=' + short(v)
  })

  run('C06', '渲染路径对注入串只给「无法安全求值」，不出结果值', () => {
    if (typeof ex.genuiRenderCalculator !== 'function') return 'genuiRenderCalculator 不存在'
    resetCreated()
    const node = ex.genuiRenderCalculator({ expression: 'alert(1)' })
    const text = node && typeof node.textContent === 'string' ? node.textContent : ''
    if (!text.includes('无法安全求值')) return '未给出无法安全求值提示：' + short(text)
    if (/=\s*-?\d/.test(text)) return '注入串竟给出了结果值：' + short(text)

    resetCreated()
    const ok = ex.genuiRenderCalculator({ expression: '(1+2)*3' })
    const okText = ok && typeof ok.textContent === 'string' ? ok.textContent : ''
    if (!okText.includes('= 9')) return '合法式未给出 = 9：' + short(okText)
    return true
  })

  // ── H HTML 消毒（XSS 门，2026-10-30 立）────────────────────────────
  // 为什么单独立一组：genuiRenderHtml 把**模型产出**的 HTML 写进 innerHTML，
  // 而 CSP 含 'unsafe-inline' ⇒ 消毒器漏一条，注入就真执行。
  // 只断言「源码里有 sanitize 字样」不够（注释曾谎称「上游已 sanitize」，
  // 全仓无实现）⇒ 逐条断言**输出串里没有任何可执行形态**。
  //
  // 判据实现纪律：不能用「整串正则找 on*= / javascript:」。消毒器把游离的
  // `<` 转义成 &lt; 之后，被转义的**文本**里当然还留着 `onerror=` 字样 —— 它不是
  // 活节点，用平铺正则会把它误判成漏洞（误报会让下一个 agent 去「修」正确代码，
  // 比没有门更危险）。⇒ oracle 必须先切出**活标签壳**，只对壳内下判断。
  const LIVE_SCHEME_BAD = /^(?:java|vb)script:|^data:(?!image\/)/i
  const decodeNumeric = (v) => v
    .replace(/&#x([0-9a-f]{1,6});?/gi, (m0, h) => String.fromCharCode(parseInt(h, 16)))
    .replace(/&#(\d{1,7});?/g, (m0, d) => String.fromCharCode(parseInt(d, 10)))
  function liveHazards(o) {
    const bad = []
    const re = /<\/?([a-zA-Z][a-zA-Z0-9-]*)((?:"[^"]*"|'[^']*'|[^>\s]|\s)*)(\/?)>/g
    let m, last = 0
    while ((m = re.exec(o)) !== null) {
      const textSeg = o.slice(last, m.index)
      if (textSeg.indexOf('<') !== -1) bad.push('文本段出现裸 <（会被重排）：' + short(textSeg))
      last = re.lastIndex
      const name = m[1].toLowerCase()
      const allowed = ex.GENUI_ALLOWED_TAGS
      if (allowed && typeof allowed.has === 'function' && !allowed.has(name)) {
        bad.push('活标签不在白名单：<' + name + '>')
      }
      if (/(?:^|[\s/])on[a-z-]+\s*=/i.test(m[2])) bad.push('<' + name + '> 带事件属性')
      if (/\binvoke:/i.test(m[2])) bad.push('<' + name + '> 带 invoke 命令面')
      const um = /(?:href|src)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))/i.exec(m[2])
      if (um) {
        const raw = (um[1] != null ? um[1] : um[2] != null ? um[2] : um[3] || '')
        const probe = raw.replace(/[\u0000-\u0020]/g, '')
        if (LIVE_SCHEME_BAD.test(probe) || LIVE_SCHEME_BAD.test(decodeNumeric(probe))) {
          bad.push('<' + name + '> 危险协议：' + short(raw))
        }
        if (/[\t\n\r]/.test(raw)) bad.push('<' + name + '> 写回值未归一（判据串≠浏览器串）')
      }
    }
    const tail = o.slice(last)
    if (tail.indexOf('<') !== -1) bad.push('尾部文本出现裸 <：' + short(tail))
    return bad
  }
  const sanitized = (input) => (typeof ex.genuiSanitizeHtml !== 'function' ? null : ex.genuiSanitizeHtml(input))
  const cleanOf = (input) => {
    const o = sanitized(input)
    if (o === null) return 'genuiSanitizeHtml 不存在'
    const bad = liveHazards(o)
    return bad.length ? input + ' ⇒ ' + bad.join(' ; ') + ' ⇒ ' + short(o) : null
  }

  run('H01', '脚本标签被丢弃，正常内容保留', () => {
    const r = cleanOf('<p>hi</p><script>alert(1)</script>')
    if (r) return r
    const o = sanitized('<p>hi</p><script>alert(1)</script>')
    if (!o.includes('hi')) return '正常内容被误删：' + short(o)
    if (/<script/i.test(o)) return 'script 外壳仍在：' + short(o)
    return true
  })

  run('H02', '事件属性剥离但宿主标签保留（onclick/onerror/onload）', () => {
    const r = cleanOf('<img src="https://ok/a.png" onerror="alert(1)"><p onclick="alert(2)">x</p><body onload=alert(3)>')
    if (r) return r
    const o = sanitized('<img src="https://ok/a.png" onerror="alert(1)"><p onclick="alert(2)">x</p>')
    if (!/<img\b/.test(o) || !/<p\b/.test(o)) return '宿主标签被误删：' + short(o)
    return true
  })

  run('H03', '危险协议丢弃（javascript:/vbscript:/data:text/html），安全 URL 保留', () => {
    for (const c of [
      '<a href="javascript:alert(1)">l</a>',
      '<a href="vbscript:msgbox(1)">l</a>',
      '<a href="data:text/html,<script>alert(1)</script>">l</a>',
      '<img src="data:text/html;base64,PHNjcmlwdD4=">',
      '<a href="VIEWSTATE&#x3a;javascript:x">l</a>',
    ]) {
      const r = cleanOf(c)
      if (r) return r
    }
    const keep = sanitized('<a href="https://ok.dev/p?x=1#f">l</a><img src="data:image/png;base64,AA">'
      + '<a href="mailto:a@b.c">m</a><a href="../rel/a.png">r</a>')
    for (const [need, label] of [
      ['https://ok.dev/p?x=1#f', 'https'], ['data:image/png;base64,AA', 'data:image'],
      ['mailto:a@b.c', 'mailto'], ['../rel/a.png', '相对路径'],
    ]) {
      if (!keep.includes(need)) return label + ' 被误删：' + short(keep)
    }
    return true
  })

  run('H04', '协议混淆（tab/前导空格/大小写）拦下，归一后仍保留合法 URL', () => {
    for (const c of [
      '<a href="java\tscript:alert(1)">l</a>',
      '<a href="   javascript:alert(2)">m</a>',
      '<a href="JaVaScRiPt:alert(3)">n</a>',
      '<img src=" data:text/html,evil ">',
    ]) {
      const r = cleanOf(c)
      if (r) return r
    }
    const ok = sanitized('<a href=" https://ok.dev/a ">l</a>')
    if (!/href=" https:\/\/ok\.dev\/a "/.test(ok)) return '合法 URL 被改写/误删：' + short(ok)
    return true
  })

  run('H05', '禁用容器连壳带属性丢弃（svg/iframe/style/object/form 内联）', () => {
    const r = cleanOf('<svg onload="alert(1)"><circle/></svg>'
      + '<style>@import"//e"</style><iframe src="https://e"></iframe>'
      + '<object data="https://e"></object><link rel=stylesheet href="//e">')
    if (r) return r
    const o = sanitized('<svg><circle/></svg><iframe src="https://e"></iframe>')
    if (/<svg|<iframe/.test(o)) return '禁用标签外壳还在：' + short(o)
    return true
  })

  run('H06', '命令面守恒：invoke:* 丢弃，本地动作保留', () => {
    const r = cleanOf('<button data-action="invoke:dangerous_cmd">run</button>')
    if (r) return r
    const o = sanitized('<button data-action="invoke:x">r</button>'
      + '<button data-action="copy" data-value="v">copy</button>')
    if (/invoke:/.test(o)) return 'invoke 穿透：' + short(o)
    if (!/data-action="copy"/.test(o)) return 'copy 动作被误删：' + short(o)
    if (!/data-value="v"/.test(o)) return 'data-value 被误删：' + short(o)
    return true
  })

  run('H07', '嵌套/分裂标签绕过形态不产生活节点（<scr<script>ipt> 一类）', () => {
    for (const c of [
      '<scr<script>ipt>alert(1)</script>',
      '<<script>alert(1)//<</script>',
      '<img src="x" <script>alert(1)</script>>',
      '<p><a href="javascript:x" <b>l</b></p>',
    ]) {
      const r = cleanOf(c)
      if (r) return r
    }
    return true
  })

  run('H08', '属性值内的尖括号转义成实体，不闭合出逃逸', () => {
    const r = cleanOf('<p title="<img src=x>" class="a">t</p>')
    if (r) return r
    const o = sanitized('<p title="<img src=x>">t</p>')
    if (!/title="&lt;img src=x&gt;"/.test(o)) return '属性值未转义：' + short(o)
    return true
  })

  run('H09', '数字实体混淆的协议按浏览器解码口径拦下', () => {
    for (const c of [
      '<a href="&#106;avascript:alert(1)">l</a>',
      '<a href="&#x6a;avascript:alert(1)">l</a>',
      '<a href="&#0000106;avascript&#58;alert(1)">l</a>',
    ]) {
      const r = cleanOf(c)
      if (r) return r
      if (/href=/i.test(sanitized(c))) return c + ' ⇒ 仍写回了 href：' + short(sanitized(c))
    }
    const keep = sanitized('<p>&amp;&lt;ok&gt;</p>')
    if (!keep.includes('&amp;')) return '正文实体被吞：' + short(keep)
    return true
  })

  run('H10', '注释内标记不得变活标签；URL 写回值=浏览器用的值（tab 归一、空格不误伤）', () => {
    const r = cleanOf('<!-- <img src="https://ok/a.png" alt="x"> --><p>body</p>')
    if (r) return r
    if (/<img/i.test(sanitized('<!-- <img src="https://ok/a.png"> -->'))) return '注释内 img 成活标签'
    if (/<img/i.test(sanitized('<!-- <img src="https://ok/a.png">'))) return '未闭合注释漏出 img'
    const t = sanitized('<a href="https://ok.dev/a\tb">l</a>')
    if (/[\t\n\r]/.test(t)) return 'URL 写回值仍含 tab/换行：' + short(JSON.stringify(t))
    if (!t.includes('ok.dev/ab')) return '归一后路径不对：' + short(t)
    const sp = sanitized('<a href="my file.pdf">l</a>')
    if (!/href="my file\.pdf"/.test(sp)) return '空格被误删（合法相对路径被打断）：' + short(sp)
    return true
  })

  run('H11', '畸形/未闭合标签不产生可执行残留', () => {
    for (const f of [
      '<p onclick=alert(1>',
      '<img src=x onerror=alert(1)',
      '<a href = javascript:alert(1)>l</a>',
      '< p onclick="alert(1)">x</p>',
      '<a href="https://ok" data-action=invoke:x>l</a>',
    ]) {
      const r = cleanOf(f)
      if (r) return r
    }
    return true
  })

  run('H12', '渲染路径真的过消毒器：注入串进不了 innerHTML', () => {
    if (typeof ex.genuiRenderHtml !== 'function') return 'genuiRenderHtml 不存在'
    resetCreated()
    const sec = ex.genuiRenderHtml({
      title: 'T',
      html: '<p onclick="alert(1)">x</p><script>alert(2)</script><img src="y" onerror=alert(3)>',
    })
    const flat = []
    const walk = (n) => {
      if (!n || typeof n !== 'object') return
      if (typeof n.innerHTML === 'string' && n.innerHTML) flat.push(n.innerHTML)
      for (const c of n.children || []) walk(c)
    }
    walk(sec)
    if (!flat.length) return '渲染路径没写任何 innerHTML（桩失效或消毒被绕过）'
    for (const h of flat) {
      const bad = liveHazards(h)
      if (bad.length) return 'innerHTML 里存在活的漏洞：' + bad.join(' ; ') + ' ⇒ ' + short(h)
    }
    if (!flat.some((h) => h.includes('x'))) return '正文丢失：' + short(flat.join('|'))
    return true
  })

  // M 组：对话气泡的 markdown 渲染面（模型原文通道）。
  // 独立于 H/T/R 的目标装载 —— 判的是桌面壳 07 的真实现，ctx 里有没有它都该跑。
  // 逐条 run（不是「只报失败项」）：判据全绿时也必须留下 N 条 PASS 证据，
  //    否则「断言数为 0」会被误读成「验过了」。
  const mdSrc = readUtilSource()
  const mdLoaded = mdSrc === null
    ? { err: '读不到真源 ' + UTIL_REL }
    : loadUtilRenderMarkdown(mdSrc)
  run('M00', 'renderMarkdown 真源可装载（' + UTIL_REL + '，' + MD_CHECKS.length + ' 条判据）', () => {
    if (mdLoaded.err) return mdLoaded.err
    if (MD_CHECKS.length < 5) return '判据条数 ' + MD_CHECKS.length + ' < 5（判据被删空 = 结构上不可能失败）'
    return true
  })
  for (const [id, desc, fn] of MD_CHECKS) {
    run(id, desc, () => {
      if (mdLoaded.err) return '未装进沙箱：' + mdLoaded.err
      const r = fn(mdLoaded.md)
      return r === true ? true : String(r)
    })
  }

  const red = results.filter((r) => !r.ok)
  console.log('[genui-js-test] ' + (results.length - red.length) + '/' + results.length
    + ' 断言通过（' + target + '）')
  if (red.length) {
    console.log('[genui-js-test] 失败项：' + red.map((r) => r.id + ' ' + r.desc).join(' / '))
    return 1
  }
  return 0
}

process.exit(main())
