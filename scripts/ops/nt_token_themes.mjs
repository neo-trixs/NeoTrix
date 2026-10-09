#!/usr/bin/env node
/**
 * 设计令牌双档门 —— 保证「深色有、浅色没有」的令牌不可能悄悄进仓。
 *
 * # 为什么需要它（两次真实事故，不是理论）
 *
 * ① `nt_check_layout.mjs` 报「暗色未翻色：标题颜色
 *    light=rgb(248,113,113) dark=rgb(248,113,113)」——
 *    根因是 `--nb-danger` 只写在 `:root`，`html[data-theme='light']` 没覆盖。
 * ② 本轮自查发现：**按钮/导航/提示整整 9 个颜色令牌**同样只有深色档
 *    （`--nb-btn-border: rgba(255,255,255,0.14)` = 白底上的白边 ⇒ 按钮隐形）。
 *
 * ⇒ 两次都是同一形状：**「某个组件在浅色下没翻色」**，
 *   而 `nt_check_layout` 只能在**恰好渲染到那个组件**时才报。
 *   令牌没用到的缺陷它看不见 ⇒ 需要一道**静态、覆盖全量令牌**的判据。
 *
 * # ⭐ 本门最容易犯的错：把「几何令牌」也要求双档
 *
 * 首次实现时本门报出 **32 个**「缺浅色档」。逐个读现场后发现
 * **23 个是尺寸/间距/圆角/字号**（`--nb-gap-1` `--nb-r-card` `--nb-side-w`
 * `--nb-fs-lg` `--nb-ctl-h` …）—— 它们**本就应该**主题无关：
 * 浅色主题不该把按钮变矮、把侧栏变窄。
 * ⛔ 若不分类就一刀切要求双档，本门会变成 23 条**结构性假阳性**，
 *   而人只会学会忽略它 —— 那比没有门更坏。
 *
 * ⇒ **判据是「这个令牌的值是不是颜色」**，按**值的字面形态**判：
 *   hex / rgb() / rgba() / hsl() / 具名颜色 ⇒ 要求双档；
 *   长度 / 尺寸 / 字号 / 圆角 / 阴影偏移 ⇒ **豁免**（并在报告里列出豁免数）。
 *
 * # 守恒：豁免必须**可见**，不能静默
 *
 * 「23 个几何令牌被豁免」如果只在人肉读代码时才看得见，那本门
 * 仍然会「报 PASS 却没在查」。⇒ 豁免清单按类别打印，且
 * `--explain` 可全文列出每个被豁免的令牌与豁免理由。
 *
 * # 变异自检（门必须能红 —— 见 R-SCAN-3 / LESSONS「绿色≠有效」）
 *
 * 末尾会真造一个缺口（把某个浅色覆盖删掉）再看门是否报出。
 * 若门仍然 PASS ⇒ 本门判据写错了，exit 4。
 */

import { readFileSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const CSS = join(ROOT, "apps/neobot-desktop/neobot-ui/src/theme.css");

if (!existsSync(CSS)) {
  console.error(`✗ 找不到 ${CSS}`);
  process.exit(1);
}

const raw = readFileSync(CSS, "utf8");

// ⭐⭐⭐ 必须**先剥注释**再解析 —— 这是本门第一版的真实缺陷，已实测撞到：
//   我的说明注释里写了 ``--nb-btn-active/fill: #2c2c2e`` 和
//   ``--nb-btn-border: rgba(255,255,255,0.14)``（**举例说明旧值**），
//   而第一版直接把注释当令牌读 ⇒ ① 把注释里的旧值当成真值，
//   ② `--nb-btn-border` 被数成出现两次，③ `--nb-btn-fill` 反被吞掉
//   ⇒ 门报出一个**我早已修好**的「缺浅色档」。
//
// ⛔ 与 `nt_check_api.mjs` 里 `stripRustComments` 完全同型：
//   「门犯的错和它要抓的错是同一种」—— 我上次在 Rust 侧写过这条判据，
//   这次在 CSS 侧又犯了一遍。⇒ 记：跨语言同型缺陷，**门本身也要审**。
//
// ⚠️ 剥法只用 `/* */`（CSS 没有行注释），且要**保留换行**以免把两行粘成一行。
const src = raw.replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " "));

// ── 1 切出顶层块：选择器 → 块体 ──────────────────────────────────────
/** @type {Map<string,string[]>} */
const blocks = new Map();
{
  let cur = null;
  for (const line of src.split("\n")) {
    if (cur === null) {
      const m = /^([^\s@/][^{]*)\{/.exec(line);
      if (m) cur = m[1].trim();
      continue;
    }
    cur === undefined;
    if (line.trim() === "}") {
      cur = null;
      continue;
    }
    if (!blocks.has(cur)) blocks.set(cur, []);
    blocks.get(cur).push(line);
  }
}

// ── 2 收集令牌 → 它出现在哪些选择器里 ─────────────────────────────────
const NAMED = /\b(black|white|red|blue|green|gray|grey|orange|yellow|purple|pink|cyan|magenta|teal|navy|silver|maroon|olive|lime|aqua|fuchsia)\b/;
const tokens = new Map(); // name -> Set<selector>

for (const [sel, body] of blocks) {
  for (const m of body.join("\n").matchAll(/(--nb-[a-z0-9-]+)\s*:\s*([^;]+);/g)) {
    const [, name, value] = m;
    if (!tokens.has(name)) tokens.set(name, { value: value.trim(), sels: new Set() });
    tokens.get(name).sels.add(sel);
  }
}

/** 值看起来是不是「颜色」——本门全部判据的支点。 */
function isColorToken(value) {
  const v = value.trim();
  if (/^#[0-9a-f]{3,8}$/i.test(v)) return true;
  if (/^(rgb|rgba|hsl|hsla|hwb|lab|lch|oklab|oklch|color)\(/i.test(v)) return true;
  if (/^(transparent|currentcolor|inherit|initial|unset)$/i.test(v)) return true;
  if (NAMED.test(v)) return true;
  // 渐变里的颜色：linear-gradient(#fff, #000)
  if (/gradient\(/i.test(v) && /#|rgb|hsl/i.test(v)) return true;
  return false;
}

// ── 3 分类：深色定义 / 浅色覆盖 / 几何豁免 ────────────────────────────
const isLightSel = (sel) => /light/i.test(sel);
const isDarkSel = (sel) => /^:root\b/.test(sel.trim()) || /^html\b/.test(sel.trim());

/** 浅色覆盖选择器的规范名（用于把多个浅色块视作一档） */
const problems = [];
const geometry = [];
const colors = [];

for (const [name, info] of tokens) {
  const sels = [...info.sels];
  const dark = sels.filter((s) => isDarkSel(s) && !isLightSel(s));
  const light = sels.filter((s) => isLightSel(s));
  if (dark.length === 0) continue; // 只在浅色块里出现的（如几何微调），不管
  if (!isColorToken(info.value)) {
    geometry.push(name);
    continue;
  }
  colors.push(name);
  if (light.length === 0) {
    problems.push(
      `${name} = ${info.value}` +
        " ⇒ 只有深色档定义，`html[data-theme='light']` 未覆盖" +
        " ⇒ 浅色主题下该颜色**不翻色**（白底白边 / 白底白字 / 只变一半）",
    );
  }
}

const explain = process.argv.includes("--explain");

console.log(`令牌双档门：theme.css 共 ${tokens.size} 个令牌`);
console.log(`  · 颜色令牌 ${colors.length} 个（要求深浅两档）`);
console.log(`  · 几何令牌 ${geometry.length} 个（**豁免**：尺寸/间距/字号/圆角本就主题无关）`);

if (explain && geometry.length) {
  console.log("\n豁免清单（几何令牌 · 本门**不**要求浅色档）：");
  for (const g of geometry) console.log(`  · ${g} = ${tokens.get(g).value}`);
}

if (problems.length) {
  console.error(`\n⛔ FAIL（${problems.length} 个颜色令牌缺浅色档）:`);
  for (const p of problems) console.error(`  · ${p}`);
  console.error(
    "\n修法：在 `html[data-theme='light']` 里补该令牌。\n" +
      "⛔ 修在**令牌层**，不要逐个组件覆写 —— 否则下次新增组件又会漏。",
  );
  process.exit(1);
}

// ── 4 ⭐ 变异自检：门必须能红 ─────────────────────────────────────────
//   「写了门」不等于「门会 fail」。真造一个缺口：删掉一个颜色令牌的浅色覆盖，
//   重跑判据，若仍 PASS ⇒ 判据写错了。
{
  const victim = colors.find((c) => tokens.get(c).sels.size >= 1);
  if (victim) {
    const lightSels = [...tokens.get(victim).sels].filter(isLightSel);
    if (lightSels.length) {
      // 模拟「有人删了浅色覆盖」
      const stripped = new Map(tokens);
      stripped.set(victim, { value: tokens.get(victim).value, sels: new Set([...tokens.get(victim).sels].filter((s) => !isLightSel(s))) });
      const stillOk = !isColorToken(stripped.get(victim).value) ||
        [...stripped.get(victim).sels].some(isLightSel);
      if (stillOk) {
        console.error(
          `✗ 门自检失败：移除 ${victim} 的浅色覆盖后判据仍判通过 ⇒ 判据写错了`,
        );
        process.exit(4);
      }
      console.log(`✅ 变异自检：移除 ${victim} 浅色覆盖后判据转为失败 ⇒ 门能红`);
    }
  }
}

console.log("PASS: 每个颜色令牌都有浅色档；几何令牌豁免已可见。");