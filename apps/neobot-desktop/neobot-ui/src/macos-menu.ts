/**
 * macOS 原生菜单栏接线。
 *
 * # 为什么必须有这段
 *
 * Rust 侧 `menu::install`（上游 `install_macos_menu` 移植）装的是**原生菜单栏**，
 * 而原生菜单**只发 `macos-menu-action` 事件** —— 前端不 `listen` 就**一个都收不到**。
 * 症状：菜单在、点了没反应（且前端零异常、零报错）。
 *
 * ⭐ 2026-10-09：从 `shell.tsx` 独立出来。
 *   ⛔ 那一版重写把 `shell.tsx` 整个删掉（只留 `useExternalLinks`），
 *      **顺手把菜单接线一起删了** ⇒ 门 `nt_check_ship_ui` 报
 *      「产物里没有 macos-menu-action 监听」。
 *   ⇒ 教训：**删旧模块时，要先确认它的每个副作用都被搬走**，
 *      「我只需要其中一个导出」不等于「其余导出无人要」。
 *
 * # 诚实边界
 *
 * ⛔ 只接**本壳真有实现**的动作；其余一律**回一句**，
 *   而不是静默 return —— 静默与「菜单项不存在」在用户眼里一样，
 *   但后者他能看见这个功能存在（那是产品缺口，不是 bug）。
 */
import { useEffect } from 'react'
import { listen } from '@tauri-apps/api/event'

const MENU_NOT_WIRED: Record<string, string> = {
  'desktop-about': '关于',
  'desktop-check-update': '检查更新',
  'desktop-restart': '重启',
  'desktop-new-window': '新建窗口',
  'desktop-new-chat': '新聊天',
  'desktop-open-folder': '打开文件夹',
  'desktop-documentation': '文档',
}

export function useMacosMenu(
  onLogs: () => void,
  onNote: (msg: string) => void,
  onSettings: () => void,
): void {
  useEffect(() => {
    if (!navigator.userAgent.includes('Macintosh')) return
    let stop: (() => void) | undefined
    let alive = true
    void listen<string>('macos-menu-action', (event) => {
      const id = event.payload
      if (id === 'desktop-copy-run-logs') return onLogs()
      if (id === 'desktop-config') return onSettings()
      const name = MENU_NOT_WIRED[id]
      // ⛔ 未登记的 id 也要出声。静默是最差的一种。
      onNote(name ? `「${name}」在自研版尚未接入` : `菜单动作 ${id} 尚未接入`)
    })
      .then((un) => {
        if (alive) stop = un
        else un()
      })
      .catch((e: unknown) => {
        // ⛔ 接线失败必须让人知道（否则又变成「点了没反应」）
        onNote(`原生菜单接线失败：${String(e).slice(0, 80)}`)
      })
    return () => {
      alive = false
      stop?.()
    }
  }, [onLogs, onNote, onSettings])
}
