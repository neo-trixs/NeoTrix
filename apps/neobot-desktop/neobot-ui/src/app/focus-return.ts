/**
 * 浮层**焦点归还**（同一时刻只记一个触发元素）。
 *
 * ⛔⛔ 为什么必须单独成文件：调用方需要在 `setState` **之前**抓住
 *   `document.activeElement`；若把钩子留在渲染浮层的组件里，
 *   抓取时机就晚在挂载之后 ⇒ 抓到的是模态内的 `autoFocus` 元素。
 *   ⇒ 「抓取」与「归还」分离成两个 API，由**持有浮层状态的那一层**协调。
 *
 * ⛔ 归还前必须判 `isConnected`：触发元素可能已被卸载（切会话 / 列表刷新）。
 */

let opener: HTMLElement | null = null

/** ⭐ 打开浮层**前**调一次。 */
export function rememberOpener(): void {
  const a = document.activeElement
  opener = a instanceof HTMLElement ? a : null
}

/** ⭐ 浮层**卸载时**调：把焦点还给触发元素（若它还在）。 */
export function restoreOpener(): void {
  const el = opener
  opener = null
  if (el && el.isConnected) el.focus()
}
