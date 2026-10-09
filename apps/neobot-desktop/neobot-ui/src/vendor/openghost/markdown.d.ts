/**
 * 逐字入库的 MIT vendored `markdown.js` 无类型声明。
 * ⛔ 只声明**实际用到**的那一个入口，不把整个渲染器摊成 any：
 *   摊成 any = 门与 tsc 都失去对它的约束，而它直接处理**模型输出**。
 */
declare module '../vendor/openghost/markdown.js' {
  /** 渲染文本为 HTML 字符串。⛔ 调用方**不得**直接插入 DOM（见 App.tsx 的 toSafeNodes）。 */
  const _default: void
  export default _default
}

declare global {
  interface Window {
    Markdown?: { render: (src: string) => string }
  }
}
export {}
