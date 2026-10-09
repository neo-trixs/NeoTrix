#!/usr/bin/env node
/**
 * neobot-check-payload-shape —— 交付前端的 **IPC 载荷形状**门。
 *
 * # 它防的是哪一类事故（不是风格问题，是白屏）
 *
 * 【实测，本仓 2026-10-09 一天内连中 5 次】
 * `neobot-root.tsx` 里多处把 IPC 载荷**直接当可信形状**用：
 *
 *   setConvos(v); setSel(s => s ?? v[0]?.id)   ← 可选链只护了 `.id`，没护 `v`
 *   .then(setLease)                            ← `lease.active` 随后抛错
 *   setRuns(v.runs)                            ← `v` 为 null 时抛错
 *   setMem(v)                                  ← 下游读 `mem.lines` 时抛错
 *   .then(setMembers)                          ← 下游 `members.map` 时抛错
 *
 * 五个的共同形态：**载荷为 `null` 时抛 `TypeError` ⇒ 整个 React 树渲染中断
 * ⇒ 整页白屏**，而界面**没有任何错误提示**。
 *
 * # 不变量从哪来（外部吸收，MIT）
 *
 * `earendil-works/pi`（MIT，113,618★）`packages/ai/README.md`
 * §「Important notes about partial tool arguments」把流式载荷的契约写成七条，
 * 其中**第 6 条**是本门的直接依据：
 *
 * > At minimum, `arguments` will be an empty object `{}`, **never `undefined`**.
 *
 * 它的含义是：**SDK 保证「形状最差也还是个对象」**，于是消费点不必到处判空。
 * ⛔ 而本仓的 IPC **没有这条保证** —— `invokeCmd` 只是 `rawInvoke` 的仪表化包装
 * （见 `ipc.ts`：「仪表化是**旁路**，不能改变控制流」）。
 * ⇒ 既然没有 SDK 兜底，**消费点就必须自己兜**。
 *
 * ⭐ 这也解释了本门为何**判空而不是判类型**：七条里还有
 * 「字段可能缺失 / 字符串可能截断 / 数组可能不完整 / 嵌套对象可能只填了一半」。
 * ⇒ 判据只能是「**消费点是否对该载荷做了形状归一**」，不可能是「类型对不对」
 * （跨语言，tsc 抓不到）。
 *
 * # 判据（结构性，不是 grep 关键词）
 *
 * 对每个 `invoke...(...)` 调用点，看它的结果**是否未经归一就进了 state**：
 *   · `.then(setX)`（裸 setter）⇒ ❌ 判红
 *   · `.then((v) => ...)` 里首行就是 `setX(v)` ⇒ ❌ 判红
 *   · 有 `Array.isArray(v)` / `v ?? <缺省>` / `v?.` / `rows = ...` 之类归一 ⇒ ✅
 *
 * ⛔ **刻意不判「注释里有没有写 ⛔」** —— 那是本仓反复吃过亏的
 * 「靠约定不靠结构」。本门只看**代码形状**。
 *
 * # 退出码
 *   0 = 全部归一；1 = 有未归一的消费点；2 = 门自己跑不起来（读不到交付树）。
 *
 * 用法：`node scripts/ops/neobot-check-payload-shape.mjs`
 */
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join, relative, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..')
const SRC = join(ROOT, 'apps/neobot-desktop/neobot-ui/src')

/** 递归取 .ts/.tsx（跳过 vendor 与 d.ts）。 */
function walk(dir, out = []) {
  for (const name of readdirSync(dir)) {
    if (name === 'vendor' || name === 'node_modules' || name === 'dist') continue
    const p = join(dir, name)
    if (statSync(p).isDirectory()) walk(p, out)
    else if (/\.tsx?$/.test(name) && !name.endsWith('.d.ts')) out.push(p)
  }
  return out
}

/** 剥掉注释与字符串字面量 —— 判据必须落在**代码**上，不是注释上。 */
function strip(txt) {
  return txt
    .replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, ' '))
    .replace(/(^|[^:])\/\/[^\n]*/g, (m) => m.replace(/[^\n]/g, ' '))
}

/** 这一段是否把载荷归一化了。 */
const NORMALIZE = [
  /Array\.isArray\s*\(/,
  /\?\?\s*[A-Za-z_$]/,      // v ?? LEASE_IDLE / v ?? null
  /\?\./,                    // v?.runs
  /=\s*Array\.isArray/,      // const rows = Array.isArray(v) ? v : []
  /\|\|\s*\[\]/,
]
/** 早退守卫 —— ⚠️ 必须**绑定到载荷变量本身**。
 *
 * ⛔ 早先写成「任意 `if (!x)` 都算守卫」，⛔ 结果 `if (!alive) return`（**存活标志**，
 *   与载荷形状毫无关系）也被当成守卫 ⇒ 注入 `setAsset(a)` 竟然判绿。
 *   ⇒ 教训：守卫必须问「**它守的是不是这个变量**」，而不是「有没有守卫」。
 */
function hasGuard(text, v) {
  const esc = v.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return [
    new RegExp(`if\\s*\\(\\s*!\\s*${esc}\\s*\\)`),
    new RegExp(`if\\s*\\(\\s*${esc}\\s*===?\\s*null\\s*\\)`),
    new RegExp(`if\\s*\\(\\s*null\\s*===?\\s*${esc}\\s*\\)`),
    new RegExp(`if\\s*\\(\\s*!\\s*Array\\.isArray\\(\\s*${esc}\\s*\\)`),
  ].some((re) => re.test(text))
}

/**
 * 找出「未经归一就把 invoke 载荷塞进 state」的行。
 *
 * ## 为什么用「前向扫描 + 归一必须出现在使用之前」
 *
 * ⚠️ 第二版踩过的坑（敏感度测试抓出）：原实现取「`.then((v) => {` 之后**固定 3 行**」
 *   作为窗口 ⇒ 而本仓的归一处上方常有 **5 行以上**的说明注释
 *   （剥注释后仍是空行，仍占行号）⇒ `setMem(v ?? EMPTY_MEMORY)` 落在窗口外，
 *   于是注入 `setMem(v)` 竟然**判绿**。
 *   ⇒ 教训与本仓多处同型：**固定窗口是「对代码排布的想当然」**。
 *
 * ✅ 现在：从 `.then((V) => {` 起**前向扫描**到 `MAX_SCAN` 行，
 *   找到**第一处** `setX(V…)`；只在其**之前**的片段里找归一/守卫。
 *   —— 语义正是「你必须在用之前把它弄对」。
 */
const MAX_SCAN = 24

function checkFile(path, rel) {
  const raw = strip(readFileSync(path, 'utf8'))
  const lines = raw.split('\n')
  const bad = []
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]
    // 形态 A：`.then(setX)` —— 裸 setter，载荷零加工
    const bare = line.match(/\.then\(\s*(set[A-Z]\w*)\s*\)/)
    if (bare) {
      bad.push({ line: i + 1, why: `.then(${bare[1]}) —— 裸 setter，载荷未经任何归一` })
      continue
    }
    // 形态 B-单行：`.then((v) => setX(v))` 写在同一行
    // ⚠️ 第三版漏判：`.then((v) => setMembers(v))` 不在行尾 ⇒ 形态 B 的
    //   「行尾锚定」匹配不到。⇒ 单行形态必须单独判。
    const oneLine = line.match(new RegExp(
      `\\.then\\(\\s*\\(\\s*(\\w+)\\s*\\)\\s*=>\\s*(set[A-Z]\\w*\\(\\s*\\1(?![\\w$]))`,
    ))
    if (oneLine) {
      const v1 = oneLine[1]
      const normText = line
      const normed = NORMALIZE.some((re) => re.test(normText)) || hasGuard(normText, v1)
      if (!normed) {
        bad.push({ line: i + 1, why: `${oneLine[2].trim()} —— 载荷未经归一（null 会抛 ⇒ 白屏）` })
      }
      continue
    }
    // 形态 B：`.then((V) => {` 后把载荷直接塞进 state
    const arrow = line.match(/\.then\(\s*\(\s*(\w+)\s*\)\s*=>\s*\{?\s*$/)
    if (!arrow) continue
    const v = arrow[1]
    for (let k = i + 1; k < Math.min(lines.length, i + 1 + MAX_SCAN); k++) {
      const seg = lines[k]
      // 参数**以该变量开头**即算「直接用载荷」：`v` / `v.runs` / `v.lines`
      const direct = seg.match(new RegExp(`set[A-Z]\\w*\\(\\s*${v}(?![\\w$])`))
      if (!direct) continue
      // ⚠️ 归一**可以与使用同行**（`setRuns(Array.isArray(v?.runs) ? …)`、
      //   `setCaps(v ?? null)`）⇒ 扫描范围必须含第 k 行本身。
      //   ⛔ 早先只扫 `i+1..k-1` ⇒ 把这些**正确写法**判红（敏感度测试顺带抓出）。
      const normText = lines.slice(i + 1, k + 1).join('\n')
      const normed = NORMALIZE.some((re) => re.test(normText)) || hasGuard(normText, v)
      if (normed) break
      bad.push({
        line: k + 1,
        why: `${direct[0].trim()} —— 载荷未经归一（null 会抛 ⇒ 白屏）`,
      })
      break
    }
  }
  return bad.map((b) => ({ file: rel, ...b }))
}

let files
try {
  files = walk(SRC)
} catch (e) {
  console.log(`⛔ payload-shape 门读不到交付树 ${relative(ROOT, SRC)}: ${e.message}`)
  console.log('  ⇒ **无法判定**，这不等于「合规」')
  process.exit(2)
}

const all = files.flatMap((f) => checkFile(f, relative(ROOT, f)))
console.log('IPC 载荷形状门（消费点必须归一化，否则 null 载荷 ⇒ 白屏）')
console.log(`  扫描 ${files.length} 个源文件`)
if (all.length === 0) {
  console.log('✅ 每个 IPC 消费点都对载荷做了形状归一')
  process.exit(0)
}
console.log(`⛔ ${all.length} 处未归一：`)
for (const b of all) console.log(`     ${b.file}:${b.line}  ${b.why}`)
console.log('  修法：`Array.isArray(v) ? v : []` / `v ?? <缺省>` / 提取具名缺省常量')
process.exit(1)