/**
 * NeoBot 主界面入口（薄壳）。
 *
 * ⭐ 2026-10-09 重写：实现在 `app/`（React 组件树）。
 *   旧版是单文件 2395 行的**命令式 DOM**（`el()` + 手工 append）——
 *   React 19 早就在 `package.json` 里，却一行没用上。
 * ⛔ 本文件只做三件事：接外壳、挂错误边界、导出 `NeoBotRoot`。
 *    ⛔ 不在此处堆任何界面逻辑 —— 那会让「入口」再次长成 2000 行。
 */
import { NeoBotRoot } from './app/App'

export { NeoBotRoot }
export default NeoBotRoot
