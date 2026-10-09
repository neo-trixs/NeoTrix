/**
 * vendored `markdown.js`（MIT，见同目录 VENDOR-OPENGHOST.md）的类型声明。
 *
 * ⭐ **为什么放在同目录**：TS 对 `import './x.js'` 会自动找 `x.d.ts`。
 * ⛔ 两种「看起来对」的做法都**不行**（本轮都踩了）：
 *   ① `declare module '../vendor/x.js'` ⇒ TS2436，**ambient 声明禁止相对说明符**
 *   ② 配 tsconfig `paths` 别名 ⇒ 别名**解析到真实文件后，ambient 声明被遮蔽** ⇒ 仍 TS7016
 * ⇒ 同目录伴生声明是唯一既精确又不放宽的做法。
 *
 * ⛔ 只声明实际用到的入口，⛔ 不把渲染器摊成 any ——
 *   摊成 any = tsc 与门都失去约束，而它直接处理**模型输出**。
 */
declare const _default: void
export default _default

declare global {
  interface Window {
    Markdown?: { render: (src: string) => string }
    /** ⭐ markdown.js 在**渲染时**调它（代码高亮）⇒ 漏加载即抛 \`Highlight.code is not a function\`。 */
    Highlight?: { code: (body: string, lang: string) => string }
    /** ⭐ markdown.js 在**渲染时**调它（行内/块级公式）。 */
    Tex?: { render: (body: string, opts?: unknown) => string }
    LinkChip?: unknown
  }
}
