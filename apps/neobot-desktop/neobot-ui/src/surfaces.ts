/**
 * 宿主装配清单的消费端 —— 前端组件的**唯一**来源。
 *
 * # 为什么有这个文件（2026-10-09 实测）
 *
 * 读 Rust 侧现场发现三处「有能力没接线」（本仓已记 9 例同型，此处为第 10–12 例）：
 *
 * | # | 事实 | 用户看到的 |
 * |---|---|---|
 * | 1 | `TabRegistry::register()` 生产零调用方（`nt_sidebar.rs:183` 定义；调用点全在 `#[cfg(test)]`） | 插件**结构上不可能**加页签 |
 * | 2 | `nt_plugins::init()` 生产零调用方（`nt_plugins.rs:80`） | `data_dir/plugins/*.json` 从不被读 |
 * | 3 | `neobot:panel` 前端零消费方（`commands.rs:920`） | `nt_panel.rs` 的候选集版本不变量，界面看不见 |
 *
 * ⇒ 本文件 + `neobot_surfaces` 命令 = **一处**给出「有哪些组件 / 为什么少了某些」。
 *
 * # 熔炼来源（`ABSORPTION-HOST-FRAMEWORK-2026-10-09.md` §2.1）
 *
 * - **row-bot**（Apache-2.0）：「插件**不得**加任意面板 / 自绘 UI / 设置页」⇒
 *   本文件**不提供**任何 `registerSurface()` 运行时 API：组件集合只能来自后端，
 *   而后端的 `SurfaceKind` 是**闭合枚举**。⛔ 若日后有人在此加「前端可注册组件」，
 *   那就等于把 row-bot 明确拒绝的东西引进来了。
 * - **Captain_Who** §3：「preload 只暴露固定方法，不提供通用 escape hatch」
 *   ⇒ 前端只经 `neobot_surfaces` 读清单。
 * - **openhanako**（Apache-2.0）：错误隔离 —— 装配失败**不整页崩**，
 *   而是渲染「不可用 + 原因 + 重试」（C3 契约）。
 *
 * # ⛔ 本期组件仍是**内建的**
 *
 * 后端 `assemble_with_plugins` 返回的 `plugin_surfaces` **恒为 0**：
 * 插件 manifest（`nt_plugins::PluginManifest`）当前只有工具语义
 * （`name`/`command`/`args`），**没有** `trust`/`min_host`/表面字段。
 * ⇒ 本文件**不假装**插件已经能加页签。S3 起才把内建四组件改为经注册挂载。
 */
import { invokeCmd } from './ipc'

/** 与 Rust `nt_surface::SurfaceKind` **逐字对齐**（`snake_case` 序列化）。
 *
 * ⛔ 闭合联合，不是 `string`：拼错的值在编译期就该红，而不是运行时静默不过滤。
 * ⛔ 顺序即 Rust 侧 `kind_rank`（0/1/2）⇒ `Object.values(SURFACE_KINDS)` 是槽位序。
 */
export const SURFACE_KINDS = ['sidebar', 'conversation', 'statusline'] as const
export type SurfaceKind = (typeof SURFACE_KINDS)[number]

/** 与 Rust `nt_surface::Trust` 对齐（`kebab-case` 序列化）。 */
export type Trust = 'restricted' | 'full-access'

/** 与 Rust `nt_surface::RejectReason` 对齐（`#[serde(tag="kind")]` ⇒ 判别联合）。
 *
 * ⛔ `unknown_needs` 与 `unbound_needs` **不可合并**（熔炼自 rutis §严格读
 * 「区分 undeclared / unavailable 两种失败」）：
 * 前者是**拼错**（改代码），后者是**宿主没提供**（改部署）—— 修复动作不同。
 */
export type RejectReason =
  | { kind: 'empty_id' }
  | { kind: 'duplicate_id'; holder: string }
  | { kind: 'incompatible'; min_host: string; current: string }
  | { kind: 'unknown_needs'; needs: string }
  | { kind: 'unbound_needs'; needs: string }
  | { kind: 'trust_denied' }
  | { kind: 'plugin_dir'; detail: string }

/** 与 Rust `nt_surface::Stage` 对齐。
 *
 * ⛔ **闭合枚举**：Rust 侧用 `&'static str` 无法 `Deserialize`（编译期实测），
 *    改用 `String` 又会退化成自由字符串 ⇒ 两侧都定成枚举，靠门对齐。
 * 用途（rutis §严格读「保留调用点」）：`load` 阶段拒绝 ⇒ 组件声明**压根没进来**，
 * 与 `declare` 阶段的「进来了但没过判据」在界面上必须说得不一样。
 */
export type SurfaceStage = 'load' | 'declare'

/** 一个组件的声明。**不含任何路径字段** —— 展示 DTO 是脱权投影（Captain_Who §3）。 */
export interface SurfaceSpec {
  id: string
  /** i18n **键**，不是文案（收文案 = 每个组件各带一套语言）。 */
  title_key: string
  kind: SurfaceKind
  order: number
  needs: string[]
  min_host: string | null
  trust: Trust
}

export interface SurfaceRejection {
  id: string
  reason: RejectReason
  /** 判据出处：`load` = 声明没进来；`declare` = 进来了但没过判据。 */
  stage: SurfaceStage
}

export interface AssembledSurfaces {
  host_version: string
  surfaces: SurfaceSpec[]
  rejections: SurfaceRejection[]
  /** 本期**恒为 0**（插件 manifest 无表面字段）。 */
  plugin_surfaces: number
}

/** 一次读清单的结果（把「成功」与「失败」都变成可渲染的状态，⛔ 不抛）。 */
export type SurfacesResult =
  | { state: 'ready'; data: AssembledSurfaces }
  | { state: 'error'; message: string }

/** ⛔ 形状校验：拒绝「resolve 了但形状不对」的载荷。
 *
 * ## 为什么必须校验（实测踩到的坑，非推理）
 *
 * IPC 桩（或任何后端缺陷）可能对所有命令返回 `null`。而
 * `AssembledSurfaces` 里有三个**必读数组/字符串**字段 ⇒ 直接 `got.data.surfaces`
 * 会在 `.map` 处抛 `TypeError`，**整个 `NeoBotRoot` 渲染中断** ⇒ 白屏。
 *
 * ⚠️ 这与 `docs/architecture/FRONTEND-REBUILD-2026-10-01.md` §1.5 记的是**同一条**：
 * 「冒烟测试的桩必须按声明类型建模，否则测的是桩的 bug」。但那条讲的是**桩**要改，
 * 而这里更进一步：**即便桩写错了，产品也不该崩** ⇒ 前端自己也必须有兜底。
 * C3 契约：「不可用 + 原因 + 重试」，不是「整页白屏」。
 */
function isAssembled(v: unknown): v is AssembledSurfaces {
  if (typeof v !== 'object' || v === null) return false
  const o = v as Record<string, unknown>
  return (
    typeof o.host_version === 'string'
    && Array.isArray(o.surfaces)
    && Array.isArray(o.rejections)
    && typeof o.plugin_surfaces === 'number'
  )
}

async function read(): Promise<SurfacesResult> {
  try {
    const raw = await invokeCmd<unknown>('neobot_surfaces')
    if (!isAssembled(raw)) {
      // ⛔ 不把原始载荷塞进消息：那可能很大，且用户看不懂。
      return { state: 'error', message: '装配清单形状不对（缺 surfaces/rejections）' }
    }
    return { state: 'ready', data: raw }
  } catch (e) {
    // ⛔ **绝不让这一条失败把整个界面带崩**：装配清单是增强，不是前置条件。
    //   但也 ⛔ 不静默 —— C3 契约要求界面上写明「不可用 + 原因」。
    return { state: 'error', message: String(e).slice(0, 200) }
  }
}

/**
 * 取某槽位的组件清单（**已按槽内 `order` 排好**）。
 *
 * ⛔ 返回**新数组**：后端返回的 `surfaces` 是单一数组，前端按 kind 过滤后
 * 若直接给调用方 mutate，会污染下一次过滤的结果（共享引用陷阱）。
 */
export function byKind(surfaces: readonly SurfaceSpec[], kind: SurfaceKind): SurfaceSpec[] {
  return surfaces.filter((s) => s.kind === kind)
}

/** 某组件是否在装配清单里（前端据此决定「渲染它」还是「显示占位 + 原因」）。 */
export function has(surfaces: readonly SurfaceSpec[], id: string): boolean {
  return surfaces.some((s) => s.id === id)
}

/** 把拒绝原因翻成一句人话（⛔ 未知 kind 也要有兜底，不能显示 `[object Object]`）。 */
export function explain(r: SurfaceRejection): string {
  // ⛔ 先说 stage：`load` 阶段失败意味着**所有**组件都没被读到，
  //   此时逐条列 reason 是误导（用户会以为只有这一个坏了）。
  if (r.stage === 'load') return `组件声明读不到：${r.id}`
  switch (r.reason.kind) {
    case 'empty_id':
      return `${r.id}: 组件没有 id`
    case 'duplicate_id':
      return `${r.id}: id 与已有组件重复`
    case 'incompatible':
      return `${r.id}: 需要宿主 ≥ ${r.reason.min_host}，当前 ${r.reason.current}`
    case 'unknown_needs':
      return `${r.id}: 未知数据源「${r.reason.needs}」（拼错了？）`
    case 'unbound_needs':
      return `${r.id}: 数据源「${r.reason.needs}」本轮未就绪`
    case 'trust_denied':
      return `${r.id}: 需要全权授权，本期未开放该开关`
    case 'plugin_dir':
      return `插件目录读取失败：${r.reason.detail}`
    default:
      // ⛔ 兜底：Rust 加了新 variant 而前端还没跟上时，**说得出是什么**，
      //   而不是渲染一个空 div（那正是「静默失败」的定义）。
      return `${r.id}: 未知拒绝原因`
  }
}

/** 读一次装配清单。**每次现读**，⛔ 不缓存（缓存必然与真源漂移）。 */
export { read as readSurfaces }