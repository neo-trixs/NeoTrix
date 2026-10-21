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
 */

import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'

const HERE = dirname(fileURLToPath(import.meta.url))
const DEFAULT_TARGET = resolve(HERE, '../../../desktop-ui/parts/11-script-genui.html')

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
function invoke() { return Promise.resolve(null); }
var panelMode = "computer";
var activeConvo = null;
var chatPinned = false;
var scrollPinLockedUntil = 0;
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
  GENUI_ROUTES: typeof GENUI_ROUTES === "object" && GENUI_ROUTES ? GENUI_ROUTES : null,
  GENUI_TABLE_MAX_COLS: typeof GENUI_TABLE_MAX_COLS === "number" ? GENUI_TABLE_MAX_COLS : null,
  GENUI_TABLE_MAX_ROWS: typeof GENUI_TABLE_MAX_ROWS === "number" ? GENUI_TABLE_MAX_ROWS : null,
};
`

/** 从 HTML 里裁出脚本正文；纯 JS 文件则整体当脚本用。 */
function extractJs(src) {
  if (!/<script\b/i.test(src)) return src
  const out = []
  const re = /<script\b[^>]*>([\s\S]*?)<\/script\s*>/gi
  let m
  while ((m = re.exec(src)) !== null) out.push(m[1])
  return out.join('\n')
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
  const target = resolve(process.argv[2] || DEFAULT_TARGET)
  let src
  try {
    src = readFileSync(target, 'utf8')
  } catch (e) {
    return notVerified('读不到目标文件 ' + (e && e.message ? e.message : String(e)))
  }

  const js = extractJs(src)
  const ctx = vm.createContext({ console })
  try {
    vm.runInContext(PRELUDE, ctx, { filename: 'genui-prelude.js' })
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
