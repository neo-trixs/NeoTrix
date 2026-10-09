/**
 * 外链拦截（`open_external_url`）。
 *
 * # 为什么独立成文件（2026-10-09）
 *
 * 这段逻辑原先住在 `shell.tsx`，而 `main.tsx` 只为了它 import 整个 `shell.tsx`
 * ⇒ **顺带把旧的 `shell.css` 也拖进来** ⇒ 新旧两套 `.nb-bar` 同时生效，
 * 由源码顺序决定谁赢（实测旧的 32px 赢，于是新设计的 48px 顶栏**从未生效**）。
 *
 * ⛔ 症状极具欺骗性：CSS 变量**明明在产物里**、tsc 通过、构建通过，
 *   只有视觉门量出「顶栏 32px、控件高度参差 10px」才暴露。
 *   ⇒ **教训：重写时若保留了旧模块的某个引用，就等于保留了整个旧样式表。**
 *
 * ⛔ 注册时机不变：必须在**任何内容挂载前**注册，且用**捕获阶段** ——
 *   否则已被 React 处理��点击不会冒泡到 document。
 */
import { useEffect } from 'react'
import { invokeCmd as invoke } from './ipc'

export function useExternalLinks(): void {
  useEffect(() => {
    const onClick = (e: MouseEvent) => {
      const a = (e.target as HTMLElement | null)?.closest?.('a[href]')
      if (!(a instanceof HTMLAnchorElement)) return
      const href = a.getAttribute('href') ?? ''
      if (!/^https?:\/\//i.test(href)) return
      e.preventDefault()
      // ⛔ 不用 window.open：那会开一个**应用外**浏览器窗口，
      //   绕过应用生命周期与「外链须经审计」的约束。
      void invoke('open_external_url', { url: href }).catch(() => {
        /* 外链被系统策略拒绝：不做二次提示，避免与聊天区提示打架 */
      })
    }
    document.addEventListener('click', onClick, true)
    return () => document.removeEventListener('click', onClick, true)
  }, [])
}
