#!/usr/bin/env node
/**
 * DOM id 引用门（2026-10-10，两次真事故）。
 *
 * 事故：
 *  ① nt_commands.rs 记过一次：`null.textContent=` 中断整个模块（`$()` 是断言无 null 检查）。
 *  ② 本次：删行内搜索盒 HTML 漏了 `renderPanes` 里的 `$("search-count")` ——
 *     每次渲染抛 TypeError，+ 号看着全死，启动卡死在 window.onerror。
 *
 * 判据：`src/*.ts` 里 `$("x")` / `getElementById("x")` / `#x` 选择器引用的 id，
 * 必须在 `index.html` / `settings.html` / TS 内动态创建（`.id="x"` / 模板 `id="x"`）
 * 三处之一存在。⛔ $() 断言风格不改（改它要动全仓调用点），门保"引用的都存在"。
 *
 * ⛔ 误报控制：只扫静态字面量 `$("字面")`，模板拼接 `$("pre-"+v)` 跳过并计数（门要诚实报"X 个动态跳过"）。
 */
import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const UI = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "apps", "neobot-desktop", "neobot-ui");
const defined = new Set();
// ① HTML 里的 id
/* 2026-10-10 settings.html 退役（设置进主窗），id 池只读 index.html。 */
for (const f of ["index.html"]) {
  const html = readFileSync(join(UI, f), "utf-8");
  for (const m of html.matchAll(/id="([\w-]+)"/g)) defined.add(m[1]);
}
// ② TS 里动态创建的 id（root.id = "palette" / 模板字符串 id="xxx"）
const tsFiles = readdirSync(join(UI, "src")).filter((f) => f.endsWith(".ts"));
const tsBodies = {};
for (const f of tsFiles) {
  let body = readFileSync(join(UI, "src", f), "utf-8");
  // ⛔ 先剥注释+字符串里的假引用（R-SCAN-1b：注释里的命中全是误报；llamacpp.ts 的 "s-xxx" 就是文档示例）。
  //   简化剥离：删 // 行注释与 /* */ 块注释。⛔ URL 里 // 会误伤？$("x") 匹配只认引号内 \w-，URL 含 :/ 匹配不上，无影响。
  body = body.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1");
  tsBodies[f] = body;
  for (const m of body.matchAll(/\.id\s*=\s*["']([\w-]+)["']/g)) defined.add(m[1]);
  for (const m of body.matchAll(/id="([\w-]+)"/g)) defined.add(m[1]);
}
// 白名单：有守卫（`if (!el) return`）+ 文档说明的故意防御引用。加白必须有名有姓。
const ALLOW = new Set([
  "s-storage", // settings.ts paintStorage：无宿主就返回（2026-09-29 修，有注释为证）
]);
let fail = 0, skipped = 0, allowed = 0;
for (const [f, body] of Object.entries(tsBodies)) {
  const refs = [
    ...body.matchAll(/\$\("([\w-]+)"\)/g),
    ...body.matchAll(/getElementById\("([\w-]+)"\)/g),
    ...body.matchAll(/querySelector(?:All)?\(["']#([\w-]+)["']/g),
  ];
  for (const m of refs) {
    const id = m[1];
    if (defined.has(id)) continue;
    if (ALLOW.has(id)) { allowed++; continue; }
    console.log(`FAIL  ${f}: "${id}" 无定义（HTML/动态创建两处都找不到）`);
    fail++;
  }
  // 动态拼接跳过计数
  const dyn = (body.match(/\$\("[^"]*" *\+|\+\s*\$|querySelector\([^)]*\+/g) || []).length;
  skipped += dyn;
}
console.log(`动态拼接跳过 ${skipped} 处，白名单放行 ${allowed} 处`);
console.log(fail === 0 ? "ALL PASS" : `${fail} FAIL`);
process.exit(fail === 0 ? 0 : 1);
