/**
 * vendored markdown 渲染器的**预热**。
 *
 * ⭐ 为什么单独一个模块：⛔ 渲染器是 **动态 import**（它 30KB+，⛔ 不该进主包），
 *   但若等到每条消息的 effect 里才首次触发 ⇒
 *   ① 首屏若干条 bot 消息会先渲染出**原文**再跳成 HTML（肉眼可见的闪一下）
 *   ② 自动化测量会抓到那个中间态。
 * ⇒ 在 `main.tsx` **启动时并行**预热：⛔ 不 await（⛔ 那会把首屏堵在渲染器上），
 *   ⛔ 但也不阻塞任何 UI。
 *
 * 渲染器本体是仓内保留的 MIT vendored 三件套之一（`vendor/openghost`），非新依赖。
 */

type Renderer = (src: string) => string

let pending: Promise<Renderer> | null = null
let ready: Renderer | null = null

function load(): Promise<Renderer> {
  if (!pending) {
    pending = (async () => {
      // ⛔⛔ 顺序与**完整性**都很重要：
      //   · `shim.ts`   —— 补 `I18n.t`（代码块复制按钮的 aria-label）
      //   · `tex.js`    —— 挂 `window.Tex`（行内/块级公式）
      //   · `highlight.js` —— 挂 `window.Highlight`（代码高亮）
      //   · `markdown.js` —— 挂 `window.Markdown`
      // ⛔ 前两个我**漏了** ⇒ markdown.js 在**渲染时**调 `Highlight.code(...)`
      //   ⇒ 抛 `Highlight.code is not a function`
      //   ⇒ ⛔ 而且只在**含代码块的消息**上抛 ⇒ 表现为「那几条消息整块消失」，
      //     纯文字消息却好着 —— 症状与「渲染器坏了」完全不同，极难定位。
      const { installOpenghostShim } = await import('../vendor/openghost/shim')
      installOpenghostShim()
      await import('../vendor/openghost/tex.js')
      await import('../vendor/openghost/highlight.js')
      await import('../vendor/openghost/markdown.js')
      const fn: Renderer = (src) => window.Markdown?.render(src) ?? src
      ready = fn
      return fn
    })()
  }
  return pending
}

/** 启动时调用一次即可。⛔ 不需要 await。 */
export function warmMarkdown(): void {
  void load().catch((e: unknown) => {
    // ⛔ 预热失败必须出声：否则后面每条消息都静默退回纯文本，
    //   而「全部为原文」看起来像「这段没有 markdown」。
    console.error('[neobot] markdown 渲染器预热失败 ⇒ bot 消息将显示原文', e)
  })
}

/** 拿渲染函数；未就绪时返回 null（**不是** src）—— 让调用方能区分两者。 */
export function markdownRenderer(): Promise<Renderer> {
  if (ready) return Promise.resolve(ready)
  return load()
}

/**
 * ⭐⭐ 渲染结果缓存（按源文本）。
 *
 * ⛔⛔ 为什么必须：**虚拟列表会反复挂载/卸载**同一条消息（滚出再滚回）。
 *   没有缓存时每次挂载都要重新渲染 ⇒ 而渲染是**异步**的 ⇒
 *   ⛔ 每滚一次，那些消息就**闪一下 markdown 原文**再跳成 HTML。
 *   这不只是自动化测量难看 —— ⛔ 真实用户滚动长会话时会看到**满屏跳动**。
 *
 * ⭐ 有了缓存：命中即**同步**拿到 HTML（无异步、无闪烁）。
 *
 * ⛔ 容量上限：长会话会把**每一条不同**的文本都留一份 ⇒ 无上限会涨内存。
 *   256 条足够（虚拟窗口 ±10 来回滚的复用范围远小于此）。
 */
const CACHE = new Map<string, string>()
const CACHE_MAX = 256

/**
 * ⭐⭐ 缓存键**必须含语言**。
 *
 * ⛔⛔ 我第一遍只用 `src` 做键 ⇒ ⛔ **切换语言后缓存不失效**：
 *   而 vendored 垫片的 `t()` 是**动态**读 `document.documentElement.lang` 的
 *   ⇒ 重新渲染本该拿到英文「Copy code」，⛔ 实际拿到缓存里的中文「复制代码」。
 *   症状极怪：正文切了、按钮文案没切 ⇒ 像「漏翻了一个字符串」，
 *   而真因是**缓存键漏了一个维度**。
 *
 * ⛔ 一般化：凡渲染结果**依赖运行环境**的（语言、平台），键就必须带上那个维度。
 */
function cacheKey(src: string): string {
  const lang = typeof document === 'undefined' ? '' : document.documentElement.lang || ''
  return `${lang}\u0000${src}`
}

/** 同步取：命中缓存立刻返回；未命中返回 null（调用方据此显示占位，⛔ 不显示原文）。 */
export function cachedMarkdown(src: string): string | null {
  const hit = CACHE.get(cacheKey(src))
  return hit === undefined ? null : hit
}

export function rememberMarkdown(src: string, html: string): void {
  if (CACHE.size >= CACHE_MAX) {
    // ⛔ Map 保持插入序 ⇒ 第一条就是最老的
    const oldest = CACHE.keys().next()
    if (!oldest.done) CACHE.delete(oldest.value)
  }
  CACHE.set(cacheKey(src), html)
}

/** ⭐ 切语言时清空缓存（比「键带语言」更省：⛔ 不必让缓存随语言翻倍）。 */
export function forgetMarkdownCache(): void {
  CACHE.clear()
}

/**
 * ⭐ **同步**渲染 —— 渲染器已就绪时用。
 *
 * ⭐⭐ 为什么这是关键：预热在 `main.tsx` 启动时并行发起，⛔ 不 await。
 *   真实时序里，「首条消息挂载」总是**晚于**「渲染器就绪」——
 *   ⛔ 若还走 `useEffect` + Promise，消息挂载那一帧必然是空的，
 *   下一帧才变成 HTML ⇒ **滚动时仍会看到一次空白→内容的跳变**。
 *   ⇒ 渲染器就绪后**同步**出结果 ⇒ 挂载即可见，⛔ 没有中间态。
 *
 * @returns 就绪且渲染成功 → HTML；尚未就绪 → null（调用方显示占位，⛔ 不显示原文）
 */
export function renderNow(src: string): string | null {
  if (!ready) return null
  const out = ready(src)
  rememberMarkdown(src, out)
  return out
}
