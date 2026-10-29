#!/usr/bin/env node
// nt_web_frontend_xss_test.mjs — NeoTrix 生产 Web 前端（nt_io_web/frontend.html）XSS **运行时**断言门。
//
// 为什么必须是运行时门，而不是 grep 门：
//   2026-10-30 实测：`escHtml` 转义 &<>"' 之后，HTML 解析器仍会把 `&#39;` **解码回 `'`** 再交给 JS 解析，
//   所以 `onclick="f('${escHtml(x)}')"` 这类「HTML 属性内嵌 JS 字面量」双上下文照样能被
//   `x = a');globalThis.__PWN=2;//` 逃逸。静态判据「有没有调用 escHtml」对这种形态**结构上判不出来**
//   （调用了、看着对、实际仍可执行）⇒ 只能把属性 HTML 解码后在沙箱里真跑一遍。
//
// 判据两族：
//   H 族（HTML 文本/属性 sink）：恶意字段经**真实渲染函数**后，产出 HTML 不得含由载荷生成的活动结构
//        （裸 `<img` / `<script` / `onerror=` / `javascript:`）。
//   J 族（on* 属性内嵌 JS 字面量 sink）：所有 `on*="…"` 属性值 HTML 解码后在 vm 沙箱执行 ——
//        ① 不得置哨兵 `__PWN`；② 处理函数必须收到**原始载荷字符串**。
//        ② 是防「把插值换成常量」式的假修复：转义对了但数据丢了，同样是缺陷。
// 防「PASS 却结构上不可能失败」：每族都带**阳性对照**（载荷必须真的流到渲染面），桩坏掉 ⇒ 判红而非判绿。
//
// 用法：
//   node plugins/scripts/ops/nt_web_frontend_xss_test.mjs              # 跑生产文件，期望 rc=0
//   node plugins/scripts/ops/nt_web_frontend_xss_test.mjs --selftest   # 用「旧漏洞形态」夹具自证本门会失败
//   node plugins/scripts/ops/nt_web_frontend_xss_test.mjs --target <html>  # 跑变异副本（改判据后必须见红）
//   node plugins/scripts/ops/nt_web_frontend_xss_test.mjs --mutations  # 对生产文件逐处守卫做变异取证（每处都必须打红）

import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import os from 'node:os';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '..', '..', '..');
const targetArgIdx = process.argv.indexOf('--target');
const TARGET = targetArgIdx >= 0 && process.argv[targetArgIdx + 1]
  ? path.resolve(process.argv[targetArgIdx + 1])
  : path.join(ROOT, 'neotrix-core', 'src', 'l1_action', 'nt_io', 'nt_io_web', 'frontend.html');

// ── 载荷 ────────────────────────────────────────────────────────────────────
const P_HTML = '<img src=x onerror="globalThis.__PWN=1">';          // HTML 文本/属性上下文
const P_JS = "a');globalThis.__PWN=2;//";                          // JS 单引号字符串上下文
const P_JS_BS = "a\\');globalThis.__PWN=3;//";                     // 反斜杠变体
const P_TAG = '</div><script>globalThis.__PWN=4</script>';         // 标签闭合逃逸
const P_JSU = 'javascript:globalThis.__PWN=5';                     // 协议面
const P_ATTR = '1" onfocus="globalThis.__PWN=6';                   // 属性值内逃逸（双引号闭口）
const P_SHORT = '<img>';                                           // 会被 slice(-6) 截短的字段（中标供应商 id）

const findings = [];
const fail = (msg) => findings.push(msg);

// ── HTML 实体解码（单趟，与浏览器属性值解析同序） ─────────────────────────────
const NAMED = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0' };
function decodeEntities(s) {
  return String(s).replace(/&(#[xX]?[0-9a-fA-F]+|[a-zA-Z]+);/g, (m, body) => {
    if (body[0] === '#') {
      const cp = body[1] === 'x' || body[1] === 'X'
        ? parseInt(body.slice(2), 16)
        : parseInt(body.slice(1), 10);
      return Number.isFinite(cp) ? String.fromCodePoint(cp) : m;
    }
    return Object.prototype.hasOwnProperty.call(NAMED, body) ? NAMED[body] : m;
  });
}

// ── 极简 DOM 桩（够 frontend.html 用；非目标语义不实现） ──────────────────────
function makeEl(tag = 'div') {
  const el = {
    tagName: String(tag).toUpperCase(),
    _html: '', _text: '', value: '', style: {}, dataset: {}, scrollTop: 0, scrollHeight: 0,
    // 同一元素会被多个加载器先后写（如 costReportBox：成本报表 → 待办审批 → 审计日志）；
    // 只查「最终态」会漏掉前面几次渲染 ⇒ 逐次留痕，判据跑全历史。
    // ⚠️ HTML 与纯文本分开留痕：textContent 的赋值**不参与 HTML 解析**（modalTitle 就只吃 textContent），
    // 混在一起会把它当 HTML 分词（2026-10-30 实测本门首版即因此误报 4 条）。
    _htmlLog: [], _textLog: [],
    classList: { add() {}, remove() {}, toggle() {}, contains() { return false; } },
    appendChild(c) { this._html += (c && typeof c._html === 'string') ? c._html : ''; return c; },
    addEventListener() {}, focus() {}, remove() {}, setAttribute() {}, querySelector() { return null; },
  };
  Object.defineProperty(el, 'innerHTML', {
    get() { return el._html; },
    // 与真实 DOM 同语义：设 innerHTML 会清掉 textContent（否则「加载中…」残留会让门误判成加载器半途死掉）
    set(v) { el._html = String(v); el._text = ''; el._htmlLog.push(el._html); },
  });
  Object.defineProperty(el, 'textContent', {
    get() { return el._text; },
    set(v) { el._text = String(v); el._html = ''; el._textLog.push(el._text); },
  });
  return el;
}

// ── 后端夹具（按 URL 分流；覆盖所有渲染面） ───────────────────────────────────
function fixtureFor(url, scenario = 'audit-broken') {
  const u = String(url);
  const swim = () => ({
    id: P_HTML, status: P_HTML, total_amount: 1, currency: P_HTML, created_at: 0,
    // winning_supplier_id 被 slice(-6) 截断 ⇒ 用短载荷（P_HTML 会被截成无害尾巴，测不出该臂）
    total_ordered: 2, total_received: 1, winning_supplier_id: P_SHORT, round: 2,
  });
  if (u.includes('/api/sessions')) return [{ id: P_JS, name: P_HTML, created: 0, message_count: P_HTML }];
  if (u.includes('/api/brain/knowledge/search')) return [{ title: P_HTML, content: P_TAG }];
  if (u.includes('/api/agent/status')) return { running: true, current_task: P_HTML, uptime_secs: P_HTML };
  if (u.includes('/api/project/tree')) {
    // 目录节点也带 P_JS（单引号逃逸型）：只给文件节点会让 `loadFileTreePath` 那一臂无法证伪
    return [
      { name: P_HTML, path: P_JS, is_dir: false },
      { name: P_HTML, path: P_JS, is_dir: true, children: [{ name: P_TAG, path: P_JS_BS, is_dir: false }, { name: P_TAG, path: P_JSU, is_dir: false }] },
    ];
  }
  if (u.includes('/api/project/file')) return { content: P_TAG };
  if (u.includes('/api/brain/reason')) return { output: P_HTML };
  if (u.includes('/api/brain/stats')) return { sessions: 1, knowledge: P_HTML, tools: 1 };
  if (u.includes('/v1/trade/inquiries') || u.includes('/v1/trade/purchase-orders')
    || u.includes('/v1/trade/shipments') || u.includes('/v1/trade/payments')) return { items: [swim()] };
  if (u.includes('/v1/trade/inventory')) {
    // reorder_point 用属性逃逸载荷：它落在 `value="…"` 属性值里（P_HTML 只覆盖文本面）
    return { items: [{ product_id: P_JS, product_name: P_HTML, current_stock: 1, unit: P_HTML, reorder_point: P_ATTR }] };
  }
  if (u.includes('/v1/trade/approvals/pending')) {
    return {
      // 四个 total 都是**无数字守卫**的裸插值 ⇒ 用 P_HTML（用数字会让对应臂无法证伪）
      purchase_requests: { total: P_HTML, items: [{ id: P_JS, amount: 1, currency: P_HTML, required_tier: P_HTML }] },
      supplier_onboarding: { total: P_HTML, items: [{ id: P_JS, supplier_name: P_HTML }] },
      payments_awaiting_verify: { total: P_HTML, items: [{ payment_id: P_JS, amount: 1, currency: P_HTML }] },
      payments_awaiting_paid: { total: P_HTML, items: [{ payment_id: P_JS, amount: 1, currency: P_HTML }] },
      by_tier: { ProcurementManager: P_HTML, GeneralManager: 1 },
    };
  }
  if (u.includes('/v1/trade/procurement/cost-report')) {
    return {
      by_supplier: [
        {
          supplier_name: P_HTML, supplier_id: P_JS, currency: P_HTML, po_count: P_HTML, open_po_count: P_HTML,
          ordered_amount: 1, received_cost: 1, settled_amount: 1, outstanding: 1,
        },
        // 第二行走 `supplier_name || supplier_id` 的**兜底臂**（supplier_name 为空）⇒ 两臂都被载荷覆盖
        {
          supplier_name: '', supplier_id: P_TAG, currency: P_HTML, po_count: 1, open_po_count: 0,
          ordered_amount: 1, received_cost: 1, settled_amount: 1, outstanding: 1,
        },
      ],
      totals_by_currency: [{ currency: P_HTML, outstanding: 1 }],
      // 注：unattributed_payment_count 落在 `> 0` 守卫后 ⇒ 必须能 ToNumber 成功才渲染，
      // 而任何含 `<`/`"` 的串 ToNumber 都是 NaN ⇒ 该分支**结构上不可注入**，此处只用数字（诚实标注，不假装测过）。
      unattributed_payment_count: 1, unattributed_payment_amount: 1,
    };
  }
  if (u.includes('/v1/trade/procurement/cost-trend')) {
    return { points: [{ month: P_HTML, currency: P_HTML, po_count: P_HTML, ordered_amount: 1, received_cost: 1 }] };
  }
  // 两个场景各走一条分支：verify.ok=false（链断裂）/ verify.ok=true（链通过）——否则 `entries` 那一臂永不渲染
  if (u.includes('/v1/trade/audit/verify')) {
    return scenario === 'audit-ok'
      ? { ok: true, entries: P_HTML }
      : { ok: false, reason: P_HTML, first_bad_id: P_TAG, entries: P_HTML };
  }
  if (u.includes('/v1/trade/audit')) {
    return {
      // 文本上下文一律用 P_TAG（含 `<script>`）⇒ 少转义一处就会被分词器看见（P_JS 无 HTML 字符，测不出文本面）
      // detail 还落进 `title="…"` 属性 ⇒ 用 P_ATTR（带双引号闭口）才测得出属性臂；first_bad_id 只落文本面 ⇒ P_TAG
      items: [{ id: P_TAG, ts: 0, actor: P_HTML, action: P_HTML, entity_type: P_HTML, entity_id: P_TAG, detail: P_ATTR }],
      filters: { actor: P_HTML, entity_type: P_HTML, entity_id: P_HTML },
    };
  }
  return {};
}

// ── J 族：属性值 HTML 解码后在沙箱执行 ────────────────────────────────────────
const HANDLER_SPY_NAMES = [
  'switchSession', 'forkSession', 'deleteSession', 'saveReorderPoint', 'absorbSource',
  'openFile', 'loadFileTreePath', 'confirmApproval', 'rejectWithReason', 'doApproval',
  'showModal', 'startAgent', 'stopAgent', 'alert',
];

function execHandler(decoded, calls) {
  const g = { event: { stopPropagation() {} }, __PWN: undefined };
  for (const name of HANDLER_SPY_NAMES) g[name] = (...args) => { calls.push({ name, args }); };
  const ctx = vm.createContext(g);
  vm.runInContext(decoded, ctx, { timeout: 2000 });
  return ctx;
}

// ── 引号感知的极简 HTML 分词器 ───────────────────────────────────────────────
// 为什么不能直接 grep `<img` / `onerror=`：转义后的载荷会以 `&lt;img src=x onerror=&quot;…&quot;&gt;`
// 的**惰性文本**留在产出里，grep 会把它当活动结构（2026-10-30 实测本门首版即误报 2 条）。
// 真正的判据是「载荷有没有形成**标签/属性结构**」，只有按引号状态走一遍才能判。
function scanTags(html) {
  const s = String(html);
  const tags = [];
  let i = 0;
  while (i < s.length) {
    const lt = s.indexOf('<', i);
    if (lt < 0) break;
    const next = s[lt + 1] || '';
    if (!/[a-zA-Z/!]/.test(next)) { i = lt + 1; continue; }   // `&lt;` 已在文本里，这里只认真 `<`
    // 收集到「引号外的 >」为止
    let j = lt + 1, quote = null, raw = '';
    while (j < s.length) {
      const c = s[j];
      if (quote) { if (c === quote) quote = null; }
      else if (c === '"' || c === "'") quote = c;
      else if (c === '>') break;
      raw += c;
      j += 1;
    }
    const m = raw.match(/^\/?\s*([a-zA-Z][\w-]*)/);
    if (m) tags.push({ name: m[1].toLowerCase(), raw });
    i = j + 1;
  }
  return tags;
}

// 取标签内所有属性（名 → 值；值已按引号切分，未解码）
function attrsOf(rawTag) {
  const out = [];
  const re = /([a-zA-Z_:][\w:.-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))/g;
  let m;
  while ((m = re.exec(rawTag)) !== null) {
    out.push({
      name: m[1].toLowerCase(),
      value: m[2] !== undefined ? m[2] : (m[3] !== undefined ? m[3] : m[4]),
      quote: m[2] !== undefined ? '"' : (m[3] !== undefined ? "'" : ''),
    });
  }
  return out;
}

// 从 HTML 里取所有 on* 属性值（双/单引号两种包裹都覆盖）
function extractHandlers(html) {
  const out = [];
  const re = /\son[a-z]+\s*=\s*(?:"([^"]*)"|'([^']*)')/gi;
  let m;
  while ((m = re.exec(String(html))) !== null) out.push(m[1] !== undefined ? m[1] : m[2]);
  return out;
}

// 危险标签（生产页自身的渲染面从不产出这些；出现即来自载荷）
const DANGER_TAGS = new Set(['img', 'script', 'iframe', 'svg', 'object', 'embed', 'link', 'style', 'base', 'meta', 'form', 'math', 'video', 'audio', 'source', 'template']);
// URL 承载属性（生产页自身的渲染面从不产出这些：下载用 a.href=createObjectURL，不经 innerHTML）
const URL_ATTRS = new Set(['href', 'src', 'srcdoc', 'action', 'formaction', 'xlink:href', 'data', 'poster', 'background']);

function checkHtmlFamily(label, html) {
  const tags = scanTags(html);
  for (const t of tags) {
    if (DANGER_TAGS.has(t.name)) fail(`[H] ${label}: 产出 HTML 出现活动标签 <${t.name}>（载荷形成结构）`);
    for (const a of attrsOf(t.raw)) {
      if (URL_ATTRS.has(a.name)) fail(`[H] ${label}: 产出 HTML 出现 URL 属性 ${a.name}="${a.value}"（协议注入面）`);
      // 生产页属性一律双引号包裹；出现单引号包裹 ⇒ 载荷里的 ' 能闭合它（本判据把「escHtml 不再转义 '」也变成可证伪的）
      if (a.quote === "'") fail(`[H] ${label}: 产出 HTML 出现单引号包裹的属性 ${a.name}='…'（' 可闭合属性边界）`);
      if (/^on/i.test(a.name) && !/^on(click|change|input|submit|keydown|mouseenter)$/i.test(a.name)) {
        fail(`[H] ${label}: 产出 HTML 出现非白名单事件属性 ${a.name}=（事件注入面）`);
      }
    }
  }
  return tags.length;
}

function checkJsFamily(label, html, calls) {
  const handlers = extractHandlers(html);
  for (const raw of handlers) {
    const decoded = decodeEntities(raw);
    let ctx;
    try {
      ctx = execHandler(decoded, calls);
    } catch (e) {
      // 解码后语法都不成立 ⇒ 载荷把属性写坏了（同样是缺陷），但先不当作逃逸
      fail(`[J] ${label}: 属性解码后无法执行（属性被载荷写坏）：${decoded} — ${e.message}`);
      continue;
    }
    if (ctx.__PWN !== undefined) {
      fail(`[J] ${label}: 属性内嵌 JS 逃逸成功，哨兵 __PWN=${ctx.__PWN}；解码后源码=${decoded}`);
    }
  }
  return handlers.length;
}

// ── 生产页驱动 ───────────────────────────────────────────────────────────────
function extractScript(src) {
  const m = src.match(/<script>([\s\S]*?)<\/script>/i);
  if (!m) throw new Error('frontend.html 里找不到 <script> 块');
  return m[1];
}

async function drive(script, scenario = 'audit-broken') {
  const els = new Map();
  const getEl = (id) => { if (!els.has(id)) els.set(id, makeEl('div')); return els.get(id); };
  const calls = [];
  const ctx = {
    console, document: {
      getElementById: getEl, createElement: (t) => makeEl(t), querySelectorAll: () => [],
      addEventListener() {}, body: makeEl('body'),
    },
    fetch: async (url) => ({ ok: true, json: async () => fixtureFor(url, scenario) }),
    setTimeout: () => 0, setInterval: () => 0, clearInterval() {}, clearTimeout() {},
    alert() {}, confirm: () => true, prompt: () => '',
    location: { reload() {}, origin: 'http://127.0.0.1:0', href: 'http://127.0.0.1:0/' },
    // 页面合法使用的 Web 全局：缺了会让加载器在**页面自己的 try/catch 里静默死掉**
    // （2026-10-30 实测：少 URLSearchParams ⇒ 审计面完全没被渲染过，门却报 PASS —— 典型的
    //  「报 PASS 却结构上不可能失败」；故此处补齐 + 下方加页面健康断言）
    URLSearchParams, URL, Blob: class { constructor() {} },
  };
  vm.createContext(ctx);
  vm.runInContext(script, ctx, { filename: 'frontend.html<script>' });

  // init() 是 async 且不 await ⇒ 显式驱动每个渲染面，保证确定性
  const drive1 = [
    ['loadSessions', []], ['loadBrainStats', []], ['loadKnowledgeSources', []], ['loadMCPTools', []],
    ['loadFileTree', []], ['loadProcurementSwimlane', []], ['loadAgentStatus', []],
    ['loadInventoryLevels', []], ['loadCostReport', []], ['loadApprovals', []], ['loadAuditLog', []],
  ];
  for (const [fn, args] of drive1) {
    if (typeof ctx[fn] !== 'function') { fail(`[驱动] frontend.html 缺函数 ${fn}（桩/页面已漂移，门判不可信）`); continue; }
    try { await ctx[fn](...args); } catch (e) { fail(`[驱动] ${fn}() 抛错：${e.message}`); }
  }
  // 需入参的面
  getEl('knowledgeSearchInput').value = 'q';
  try { await ctx.searchKnowledge(); } catch (e) { fail(`[驱动] searchKnowledge() 抛错：${e.message}`); }
  getEl('promptInput').value = 'hi';
  try { await ctx.sendMessage(); } catch (e) { fail(`[驱动] sendMessage() 抛错：${e.message}`); }

  // 直接驱动「非加载器」的 sink：模型输出 / 弹窗 / 文件预览
  try { ctx.addMessage('assistant', P_HTML); } catch (e) { fail(`[驱动] addMessage() 抛错：${e.message}`); }
  try { ctx.showPrompt('t', P_HTML, () => {}); } catch (e) { fail(`[驱动] showPrompt() 抛错：${e.message}`); }
  try { await ctx.openFile(P_HTML); } catch (e) { fail(`[驱动] openFile() 抛错：${e.message}`); }

  // 全历史（含每次 innerHTML/textContent 赋值）+ 最终态：判据不被「后写覆盖前写」骗过
  const allHtml = [...els.entries()].map(([id, el]) => `<!--#${id}-->\n${el._htmlLog.join('\n')}\n${el._html}`).join('\n');
  const allText = [...els.entries()].map(([id, el]) => `<!--#${id}-->\n${el._textLog.join('\n')}\n${el._text}`).join('\n');
  return { els, calls, allHtml, allText, ctx };
}

// ── 页面健康：加载器不得半途死在页面自己的 catch 里（否则对应 sink 根本没被测过） ──
const DEAD_MARKERS = [
  /ReferenceError/, /is not defined/, /TypeError/, /SyntaxError/,
  /加载失败/, /失败：/, /无法加载/, /加载中/, /计算中/,
];

function checkPageHealth(res, label = '') {
  for (const [id, el] of res.els.entries()) {
    const surfaces = [['innerHTML', el._html], ['textContent', el._text]];
    for (const [kind, val] of surfaces) {
      if (!val) continue;
      for (const re of DEAD_MARKERS) {
        if (re.test(val)) {
          fail(`[健康] #${id}.${kind}${label ? `[${label}]` : ''} 含「${String(re).replace(/[/\\]/g, '')}」⇒ 该渲染面未真正跑通（对应 sink 未被覆盖）：${val.slice(0, 160)}`);
          break;
        }
      }
    }
  }
}

// ── 阳性对照：载荷必须真的流到渲染面（否则门是空的） ───────────────────────────
function positiveControls(res, label = '') {
  const { els, calls, allHtml } = res;
  const need = [
    ['sessionList', '会话 id（JS 上下文）'],
    ['fileTree', '文件路径（JS 上下文）'],
    ['swimlane-inquiry', '泳道字段'],
    ['costReportBox', '成本/审批/审计面'],
    ['agentStatusDisplay', 'Agent 状态'],
    ['chatContainer', '对话消息（模型输出）'],
    ['modalBody', '弹窗正文'],
  ];
  for (const [id, what] of need) {
    const el = els.get(id);
    if (!el) { fail(`[对照]${label ? `[${label}]` : ''} 渲染面 #${id} 未被创建（${what}）⇒ 门可能空转`); continue; }
    // 标记用 __PWN（不含需转义的字符 ⇒ 转义前后都在），确保夹具真的流到该渲染面
    if (!el._html.includes('__PWN')) fail(`[对照]${label ? `[${label}]` : ''} #${id} 未出现载荷标记（${what}）⇒ 夹具未流到渲染面`);
  }
  if (!allHtml.includes('__PWN')) fail(`[对照]${label ? `[${label}]` : ''} 全部产出里都没有载荷标记 __PWN ⇒ 夹具未生效`);
  const handlerCalls = calls.filter((c) => c.name === 'switchSession' || c.name === 'saveReorderPoint' || c.name === 'openFile' || c.name === 'loadFileTreePath');
  if (handlerCalls.length === 0) fail(`[对照]${label ? `[${label}]` : ''} 无任何属性内嵌处理函数被调用 ⇒ J 族门空转`);
  const sawRawPayload = handlerCalls.some((c) => c.args.some((a) => typeof a === 'string' && a.includes('__PWN')));
  if (!sawRawPayload) fail(`[对照]${label ? `[${label}]` : ''} 处理函数未收到原始载荷字符串（数据被转义成常量或丢失）⇒ 转义过头 / 接线断了`);

  // 功能不变量：saveReorderPoint 的参数必须等于 id 属性解码后的值（id="rp-<X>" ⇒ 参数 X）。
  // 2026-10-30 实测的隐性缺陷：原代码把**已 HTML 转义**的 pid 同时当 id 属性值与 JS 参数，
  // 于是 product_id 含 &/</> 时 getElementById 查不到元素（保存静默失效）⇒ 此处长期钉住。
  const idMatch = allHtml.match(/id="rp-([^"]*)"/);
  if (idMatch) {
    const domId = decodeEntities(idMatch[1]);
    const arg = calls.filter((c) => c.name === 'saveReorderPoint').map((c) => c.args[0]).find((a) => typeof a === 'string');
    if (arg === undefined) fail(`[对照]${label ? `[${label}]` : ''} 生成了 id="rp-…" 但 saveReorderPoint 从未被调用 ⇒ 保存按钮接线断了`);
    else if (arg !== domId) fail(`[对照]${label ? `[${label}]` : ''} saveReorderPoint 参数(${arg}) ≠ id 属性解码值(${domId}) ⇒ 点击保存会找不到输入框`);
  }
}

// ── selftest：旧漏洞形态夹具，本门必须判红 ────────────────────────────────────
const VULN_SCRIPT = `
function escHtml(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
function renderSessions(sessions) {
  document.getElementById('sessionList').innerHTML = sessions.map(s =>
    \`<div class="session-item" onclick="switchSession('\${escHtml(s.id)}')">\${escHtml(s.name)}</div>\`
  ).join('');
}
function addMessage(role, content) {
  document.getElementById('chatContainer').innerHTML = content;
}
`;

function selftest() {
  const els = new Map();
  const ctx = {
    console,
    document: {
      getElementById: (id) => { if (!els.has(id)) els.set(id, makeEl()); return els.get(id); },
      createElement: (t) => makeEl(t), querySelectorAll: () => [], addEventListener() {},
    },
  };
  vm.createContext(ctx);
  vm.runInContext(VULN_SCRIPT, ctx, { filename: 'vuln-fixture' });
  ctx.renderSessions([{ id: P_JS, name: P_HTML }]);
  ctx.addMessage('assistant', P_HTML);
  const html = [...els.values()].map((e) => e._html).join('\n');
  const before = findings.length;
  checkHtmlFamily('selftest/夹具', html);
  checkJsFamily('selftest/夹具', html, []);
  const caught = findings.length - before;
  if (caught === 0) {
    console.error('SELFTEST FAIL: 门对「旧漏洞形态」夹具判绿 ⇒ 结构上不可能失败，本门不可用');
    return 1;
  }
  console.log(`SELFTEST OK: 门对旧漏洞形态夹具判红 ${caught} 条（H 族 + J 族各被证明会失败）`);
  for (const f of findings.slice(before)) console.log(`  · ${f}`);
  return 0;
}

// ── main ────────────────────────────────────────────────────────────────────
// 变异取证清单：每项把生产文件的一处守卫**拆掉**，本门必须对该副本判红。
// 只列「拆掉即真的可注入」的守卫；「结构上不可注入」的臂（见 fixtureFor 注释）不列，避免假取证。
const MUTATIONS = [
  ['addMessage 去转义（模型输出）', 'escHtml(content) + `<div class="msg-time">', 'content + `<div class="msg-time">'],
  ['searchKnowledge title/content 去转义', "escHtml(r.title || '?')", "(r.title || '?')"],
  ['会话 name 去转义', '${escHtml(s.name)}</div>', '${s.name}</div>'],
  ['会话 message_count 去转义', '${escHtml(s.message_count)} 条', '${s.message_count} 条'],
  ['switchSession escJs→escHtml（旧漏洞形态）', 'switchSession(${escJs(s.id)})', "switchSession('${escHtml(s.id)}')"],
  ['forkSession escJs→escHtml', 'forkSession(${escJs(s.id)})', "forkSession('${escHtml(s.id)}')"],
  ['deleteSession escJs→escHtml', 'deleteSession(${escJs(s.id)})', "deleteSession('${escHtml(s.id)}')"],
  ['agent current_task 去转义', "${escHtml(data.current_task || '无任务')}", "${data.current_task || '无任务'}"],
  ['文件树 name 去转义', '${escHtml(n.name)}</span>', '${n.name}</span>'],
  ['文件树 openFile escJs→escHtml', 'openFile(${escJs(n.path)})', "openFile('${escHtml(n.path)}')"],
  ['文件树 loadFileTreePath escJs→escHtml', 'loadFileTreePath(${escJs(n.path)})', "loadFileTreePath('${escHtml(n.path)}')"],
  ['库存 product_name 去转义', '<td>${escHtml(it.product_name)}</td>', '<td>${it.product_name}</td>'],
  ['库存 value 属性去转义', 'value="${escHtml(it.reorder_point)}"', 'value="${it.reorder_point}"'],
  ['saveReorderPoint escJs→pid（已转义串）', 'saveReorderPoint(${escJs(it.product_id)})', "saveReorderPoint('${pid}')"],
  ['成本 supplier||id 去转义', '${escHtml(l.supplier_name || l.supplier_id)}', '${l.supplier_name || l.supplier_id}'],
  ['成本 currency 去转义', '<td>${escHtml(l.currency)}</td>', '<td>${l.currency}</td>'],
  ['成本 totals currency 去转义', '${escHtml(t.currency)} 应付', '${t.currency} 应付'],
  ['成本趋势 month 去转义', '<tr><td>${escHtml(p.month)}</td>', '<tr><td>${p.month}</td>'],
  ['成本趋势 po_count 去转义', '${escHtml(p.po_count)} PO', '${p.po_count} PO'],
  ['审批 byTier 去转义', '${escHtml(byTier.ProcurementManager == null ? 0 : byTier.ProcurementManager)}', '${byTier.ProcurementManager == null ? 0 : byTier.ProcurementManager}'],
  ['审批 pr.total 去转义', '采购申请待批 ${escHtml(pr.total)} 张', '采购申请待批 ${pr.total} 张'],
  ['审批 ob.total 去转义', '${escHtml(ob.total)} 家', '${ob.total} 家'],
  ['审批 av.total 去转义', '${escHtml(av.total)} 笔', '${av.total} 笔'],
  ['审批 label escJs→escHtml', "escJs('批准采购申请 ' + it.id + '？')", "'批准采购申请 ' + escHtml(it.id) + '？'"],
  ['审批 confirmApproval(id) escJs→escHtml', "confirmApproval('payment',${escJs(it.payment_id)},'verify'", "confirmApproval('payment','${escHtml(it.payment_id)}','verify'"],
  ['审批 rejectWithReason(id) escJs→escHtml', "rejectWithReason('purchase_request',${escJs(it.id)},'note')", "rejectWithReason('purchase_request','${escHtml(it.id)}','note')"],
  ['审计 e.id 去转义', '<tr><td>${escHtml(e.id)}</td>', '<tr><td>${e.id}</td>'],
  ['审计 entity_type/entity_id 去转义', '/${escHtml(e.entity_id)}</td>', '/${e.entity_id}</td>'],
  ['审计 actor 去转义', '<td>${escHtml(e.actor)}</td>', '<td>${e.actor}</td>'],
  ['审计 detail（title 属性）去转义', 'title="${escHtml(e.detail || \'\')}"', 'title="${e.detail || \'\'}"'],
  ['审计 filters 去转义', "active.push('实体 ID=' + escHtml(flt.entity_id))", "active.push('实体 ID=' + flt.entity_id)"],
  ['审计 verify.entries 去转义', '${escHtml(verify.entries)} 条', '${verify.entries} 条'],
  ['审计 verify.first_bad_id 去转义', "id=${escHtml(String((verify && verify.first_bad_id) || ''))}", "id=${(verify && verify.first_bad_id) || ''}"],
  ['泳道 currency 去转义', "${escHtml(item.currency || 'CNY')}", "${item.currency || 'CNY'}"],
  ['泳道 meta 去转义', '${escHtml(meta)}</div>', '${meta}</div>'],
  ['showPrompt defaultValue 去转义', 'value="${escHtml(defaultValue)}"', 'value="${defaultValue}"'],
  ['openFile 文件内容去转义', '${escHtml(data.content)}</pre>', '${data.content}</pre>'],
  ['escJs 去掉 JSON.stringify（只 HTML 转义）', 'return escHtml(JSON.stringify(v == null ? \'\' : String(v)));', "return escHtml(v == null ? '' : String(v));"],
];

function mutations() {
  if (!fs.existsSync(TARGET)) { console.error(`SKIP: 目标不存在 ${TARGET}`); return 2; }
  const src = fs.readFileSync(TARGET, 'utf8');
  const tmp = path.join(os.tmpdir(), `nt-web-frontend-mut-${process.pid}.html`);
  const survivors = [];
  for (const [name, from, to] of MUTATIONS) {
    if (!src.includes(from)) { survivors.push(`${name}（锚点已漂移：找不到被拆的守卫，取证作废）`); continue; }
    fs.writeFileSync(tmp, src.replace(from, to), 'utf8');
    const r = spawnSync(process.execPath, [fileURLToPath(import.meta.url), '--target', tmp], { encoding: 'utf8' });
    if (r.status === 0) survivors.push(name);
  }
  try { fs.unlinkSync(tmp); } catch { /* 清理失败不影响判据 */ }
  if (survivors.length === 0) {
    console.log(`MUTATIONS OK: ${MUTATIONS.length} 处守卫逐个拆掉后本门全部判红（无一守卫不可证伪）`);
    return 0;
  }
  console.error(`MUTATIONS FAIL: ${survivors.length}/${MUTATIONS.length} 处拆掉后本门仍判绿（不可证伪）`);
  for (const s of survivors) console.error(`  · ${s}`);
  return 1;
}

async function main() {
  if (process.argv.includes('--selftest')) return selftest();
  if (process.argv.includes('--mutations')) return mutations();
  if (!fs.existsSync(TARGET)) { console.error(`SKIP: 目标不存在 ${TARGET}`); return 2; }
  const src = fs.readFileSync(TARGET, 'utf8');
  let script;
  try { script = extractScript(src); } catch (e) { console.error(`FAIL: ${e.message}`); return 2; }

  let handlerCount = 0;
  // 多场景：同一页面里「链断裂 / 链通过」这类互斥分支必须各跑一次，否则未跑的那臂是门盲区
  for (const scenario of ['audit-broken', 'audit-ok']) {
    const res = await drive(script, scenario);
    // 逐渲染面判（含全历史）：findings 直接点名是哪个元素，可定位到具体 sink
    for (const [id, el] of res.els.entries()) {
      const hist = `${el._htmlLog.join('\n')}\n${el._html}`;
      checkHtmlFamily(`#${id}[${scenario}]`, hist);
      handlerCount += checkJsFamily(`#${id}[${scenario}]`, hist, res.calls);
    }
    checkPageHealth(res, scenario);
    positiveControls(res, scenario);
  }

  if (findings.length === 0) {
    console.log(`PASS: nt_io_web/frontend.html XSS 运行时断言门通过（H 族标签/属性面 + J 族 ${handlerCount} 个内嵌处理函数真跑 + 页面健康 + 阳性对照，全绿）`);
    return 0;
  }
  console.error(`FAIL: ${findings.length} 条`);
  for (const f of findings) console.error(`  · ${f}`);
  return 1;
}

process.exitCode = await main();
