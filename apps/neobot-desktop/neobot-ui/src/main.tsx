/**
 * NeoBot **自持入口**。
 *
 * ⭐ 2026-10-09 重写：不再挂 `Shell`。
 *   旧 `Shell` 自己渲染顶栏/设置/日志/活动面板，而新界面自己也有——
 *   两层壳叠起来 ⇒ **同一个 testid 出现两次**（设置按钮、模态、活动行），
 *   门按选择器取到的是外层那份，于是全部断言失效。
 *   ⛔ 壳只能有一层。本文件因此只做四件事：外链拦截 → 主题引导 → 挂载 → 错误边界。
 *
 * ⛔ 保留的旧纪律（都写在原注释里，仍然成立）：
 *   · 入口不得 import 任何 vendored 代码
 *   · `#root` 缺失属**接线断裂**而非运行时故障 ⇒ 抛可定位的错，不静默退出（静默 = 白屏）
 *   · 外链拦截必须在**任何内容挂载前**注册，且用捕获阶段
 */
import React from 'react'
import ReactDOM from 'react-dom/client'

import { NeoBotRoot } from './neobot-root'
import { useExternalLinks } from './external-links'
import { useThemeBootstrap } from './theme-mode'
// 副作用导入：模块加载即同步 document.documentElement.lang
import './i18n'
import './theme.css'
import './nb-scroll.css'
import './nb-reduced-motion.css'
import { warmMarkdown } from './app/markdown'

/** ⭐ 白屏的最后一道防线：⛔ 没有它，一次异常 = 整页空白且零解释。 */
class Boundary extends React.Component<{ children: React.ReactNode }, { err: Error | null }> {
  override state: { err: Error | null } = { err: null }
  static getDerivedStateFromError(e: Error) {
    return { err: e }
  }
  override componentDidCatch(e: Error) {
    // ⛔ 不静默：把失败摆在屏幕上，且给出可定位信息
    console.error('[neobot] render failed', e)
  }
  override render() {
    if (this.state.err) {
      return (
        <pre
          data-testid="nb-render-error"
          style={{ padding: 24, color: '#b3261e', whiteSpace: 'pre-wrap', fontFamily: 'ui-monospace, monospace' }}
        >
          {`界面渲染失败：\n${this.state.err.message}\n\n（这不是白屏无解释 —— 请把上面这行报给开发）`}
        </pre>
      )
    }
    return this.props.children
  }
}

function Root() {
  // ⭐ 与首屏并行预热渲染器：⛔ 不 await（会堵首屏），但也别等消息挂载才触发
  warmMarkdown()
  useExternalLinks()
  // ⭐ 主题必须在**首次绘制前**落到 html[data-theme]，否则会闪一帧默认档
  useThemeBootstrap()
  return <NeoBotRoot />
}

/**
 * ⭐ 平台标记：⛔ 为什么必须**在挂载前**写 ——
 *   `--nb-traffic-inset` 决定顶栏左侧给不给 macOS 交通灯让位，
 *   而样式是在首次绘制时读的 ⇒ 晚写一帧就会看到「文字压在红黄绿三灯上」。
 *   ⛔ 且未知平台一律给非 macOS 档（无交通灯 ⇒ 让位 = 纯浪费空白）。
 */
function markPlatform(): void {
  const ua = navigator.userAgent
  const mac = /Macintosh|Mac OS X/.test(ua)
  document.documentElement.dataset.platform = mac ? 'macos' : 'other'
}

markPlatform()

const host = document.getElementById('root')
if (!host) {
  throw new Error('neobot-ui: #root not found in index.html — 入口与宿主页不同源')
}

ReactDOM.createRoot(host).render(
  <React.StrictMode>
    <Boundary>
      <Root />
    </Boundary>
  </React.StrictMode>,
)
