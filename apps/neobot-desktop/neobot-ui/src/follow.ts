/**
 * 消息流的**滚动跟随** —— 精确对齐 openmuse `apps/mobile/src/chat.tsx:344-358, 560-573`。
 *
 * ## 为什么单独成文件
 *
 * 这段逻辑出过一个**肉眼看不出来**的 bug：流式输出时每一帧都
 * `scrollTop = scrollHeight`，于是**用户往上翻历史会被强行拽回底部**。
 * 屏幕上「在滚」和「被拽」几乎分不出来 —— 只有刻意去翻才撞见。
 * 而 openmuse 的判据恰恰相反：**距底 < 100px 才跟随**，否则浮出
 * 「Latest messages」浮层让用户自己决定何时回底。
 *
 * 所以判据抽成纯函数 `shouldFollow`（零 DOM、可单测），
 * 装配留在 `main.ts` —— 与 `tree.ts` 同一分层约定。
 */

/** 纯判据：给定滚动几何，是否应该自动跟随到底部。 */
export interface ScrollGeom {
  /** 距底距离（px），由 `scrollHeight - scrollTop - clientHeight` 算出 */
  distance: number;
  /** 跟隨阈值（px），openmuse chat.tsx:349 = 100 */
  threshold: number;
  /** 容器可视高度。内容装得下时（无溢出）没有「回底」概念，应恒跟随 */
  viewport: number;
  /** 内容总高。`<= viewport` 意味着整段可见，不需要浮层 */
  content: number;
}

/**
 * 是否自动跟随到底。
 *
 * 三条判据，任一成立即跟随：
 *  1. 距底 < threshold —— 用户本就在底部附近，粘着底部是预期行为；
 *  2. 内容不溢出 —— 没有「底部」可言，浮层是无意义的噪音；
 *  3. 距离恰为 0 —— 容差，浮点误差不该让浮层闪一下。
 *
 * 返 `false` 时调用方应显示「Latest messages」浮层。
 */
export function shouldFollow(g: ScrollGeom): boolean {
  if (g.content <= g.viewport) return true;
  if (g.distance <= 0) return true;
  return g.distance < g.threshold;
}

/** 从一个滚动容器算出 {@link ScrollGeom}。 */
export function geomOf(el: {
  scrollTop: number;
  scrollHeight: number;
  clientHeight: number;
}, threshold: number): ScrollGeom {
  return {
    distance: el.scrollHeight - el.scrollTop - el.clientHeight,
    threshold,
    viewport: el.clientHeight,
    content: el.scrollHeight,
  };
}

/** 浮层所需的最小 DOM 形状 —— 让 `mountLatestFloat` 能在 plain node 里被单测。 */
export interface FloatHost {
  scrollTop: number;
  scrollHeight: number;
  clientHeight: number;
  appendChild(el: unknown): void;
  querySelector(sel: string): unknown;
}

/** 挂在浮层上的东西，够 `mountLatestFloat` 摆弄即可。 */
export interface FloatEl {
  className: string;
  textContent: string;
  type: string;
  onclick: (() => void) | null;
  classList: { toggle(c: string, on: boolean): void; contains(c: string): boolean };
}

/**
 * 「Latest messages」浮层的挂载与同步 —— 对齐 openmuse `chat.tsx:560-573`。
 *
 * 抽出来是为了能单测**接线**，而不只是判据：`shouldFollow` 全绿但读错元素
 * （第一版读 `.thread` 而滚动在 `.thread-scroll`）时，浮层**永远不出现**，
 * 而判据测试一点都发现不了。
 *
 * @param host 滚动容器（必须是**真正滚动**的那个元素）
 * @param threshold 跟随阈值，openmuse = 100
 * @param create 造一个按钮元素（node 里塞 stub，浏览器里 `document.createElement`）
 */
export function mountLatestFloat<T extends FloatEl>(host: FloatHost, threshold: number, create: () => T): T {
  let btn = host.querySelector(".latest-float") as T | null;
  if (!btn) {
    btn = create();
    btn.className = "latest-float";
    btn.textContent = "Latest messages ↓";
    btn.type = "button";
    // 幂等由上面的 `if (!btn)` 单点保证。
    //
    // 此前这里还写了一句 `if (!host.querySelector(...)) append`，看着像第二道
    // 防线，实测是**死分支**：进了这个 if 就说明 querySelector 刚返回过 null，
    // 在 append 之前它必然还是 null ⇒ 条件恒真 ⇒ 什么也没挡。
    // 去掉它后 `testLatestFloat` 的「只挂了一个」照样抓得住变异（两道都去掉时红）。
    host.appendChild(btn);
  }
  btn.onclick = () => {
    host.scrollTop = host.scrollHeight;
    syncFloat(btn as FloatEl, host, threshold);
  };
  syncFloat(btn, host, threshold);
  return btn;
}

/** 按当前几何刷新浮层显隐。贴底则隐藏，翻上去则显示。 */
export function syncFloat(btn: FloatEl, host: FloatHost, threshold: number): boolean {
  const show = !shouldFollow(geomOf(host, threshold));
  btn.classList.toggle("hidden", !show);
  return show;
}
