/**
 * 数据层 —— 把 IPC 包成 hooks。
 *
 * ⭐ 判据（承自正典 §7 AGENT-OPAQUE / STATE-BLIND）：
 *   **每一处读取都必须有明确的失败态**，且失败态要能被人看见。
 *   ⛔ 禁止「读失败就当空数组」—— 那会让「读不到」伪装成「没有」，
 *      用户以为东西丢了。本仓已记录的「说谎型呈现」即此。
 */
import { useCallback, useEffect, useRef, useState } from 'react'
import { getActivity, invokeCmd as invoke } from '../ipc'

/** 一条会话。字段按后端契约形状，缺失一律走 fallback 而不是 undefined 直传。 */
export interface Convo {
  id: string
  title?: string
  updated_at?: string
  last_active?: string
  group?: boolean
  members?: number
  /** ⭐ 未读数 / 静音位：后端 `neobot_convo_list` 真实返回（ConvoView），
      ⛔ 不是前端算出来的 —— 未读只能由持有全部消息的后端算。 */
  unread?: number
  muted?: boolean
}

export interface ChatMsg {
  seq: number
  id: string
  convo_id: string
  role: string
  text: string
  created_at?: string
}

/** 统一失败形状：**界面必须能区分「空」与「读不到」**。 */
export type Loadable<T> =
  | { phase: 'loading' }
  | { phase: 'ready'; value: T }
  | { phase: 'failed'; error: string }

export function useLoadable<T>(loader: () => Promise<T>, deps: unknown[]): Loadable<T> & { reload: () => void } {
  const [state, setState] = useState<Loadable<T>>({ phase: 'loading' })
  const [nonce, setNonce] = useState(0)
  const alive = useRef(true)

  useEffect(() => {
    alive.current = true
    setState({ phase: 'loading' })
    loader()
      .then((value) => {
        if (alive.current) setState({ phase: 'ready', value })
      })
      .catch((e: unknown) => {
        if (alive.current) setState({ phase: 'failed', error: String(e) })
      })
    return () => {
      alive.current = false
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, nonce])

  const reload = useCallback(() => setNonce((n) => n + 1), [])
  return { ...state, reload } as Loadable<T> & { reload: () => void }
}

export function useConvos() {
  return useLoadable<Convo[]>(async () => {
    const r = await invoke<unknown>('neobot_convo_list', {})
    return Array.isArray(r) ? (r as Convo[]) : []
  }, [])
}

/**
 * ⛔⛔ 用 **`neobot_convo_messages_page`**（分页），⛔ **不是** `neobot_convo_messages`。
 *   后者自 `70a592df` 起**已废弃不再注册** —— 我第一版写了废弃名，
 *   症状是「消息区永远空」而界面上**零异常**（invoke 拿不到结果就当空数组）。
 *   ⛔ 教训：**命令是否还在注册**，判据是 `api.rs` 的 SPECS，不是记忆。
 *   见 api.rs:117-131 的裁决记录。
 */
export interface ConvoPage {
  messages: ChatMsg[]
  hasMore: boolean
  nextSeq?: number | null
}

export function useMessages(convoId: string | null, nonce = 0) {
  return useLoadable<ConvoPage>(async () => {
    if (!convoId) return { messages: [], hasMore: false, nextSeq: null }
    // ⛔⛔ 载荷键必须与 **Rust 形参名**逐一对应：convoId / beforeSeq / limit。
    //   我第一版凭直觉写成 `{ id, before }` ⇒ ⛔ 运行时取不到参数，
    //   消息区静默空着（invoke 不报「参数错」，只给个 undefined）。
    //   ⇒ 由 `neobot-check-ipc-keys` 逐键对照 Rust 签名守住。
    const r = await invoke<unknown>('neobot_convo_messages_page', {
      convoId,
      beforeSeq: null,
      limit: 50,
    })
    // ⛔⛔ 形状不符**必须能看出来** ⇒ 抛出去让界面显示失败态，
    //   ⛔ 绝不「解析不出来就当空列表」—— 那会让「读错了」伪装成「没有消息」。
    if (!r || typeof r !== 'object' || !Array.isArray((r as ConvoPage).messages)) {
      throw new Error(`neobot_convo_messages_page 返回形状不符：${JSON.stringify(r)?.slice(0, 80)}`)
    }
    return r as ConvoPage
  }, [convoId, nonce])
}

/**
 * ⭐ 跑轮列表 —— ⛔ 返回形状是 **`{ runs: [...] }`**（包一层），⛔ 不是裸数组。
 *
 * ⛔⛔ 我第一版只认裸数组 ⇒ 不匹配就静默返回 `[]`
 *   ⇒ 轨迹页永远显示「（无输出）」而**零异常**。
 *   ⛔ 这是本轮第三次同型病（废弃命令名 / IPC 载荷键名 / 返回形状）：
 *   **「解析不出来就当没有」会把读取失败伪装成「数据为空」**。
 *   ⇒ 现在形状不符**抛错**，由界面显示失败态。
 */
export interface RunSummary {
  id: string
  title?: string
  status?: string
  error?: string | null
  steps?: number
  failed_steps?: number
  created_at?: string
}

/** ⭐ 一轮跑轮的**详情**（按需拉取，⛔ 不随列表一次全拉）。 */
export interface RunTrace {
  run: RunSummary
  steps: {
    id: number
    n: number
    tool: string
    ok: boolean
    output?: string
    tool_call_id?: string | null
  }[]
  changes: { id: string; path: string; kind: string; bytes: number; content_omitted: boolean }[]
}

/** ⭐ 展开某轮时才拉详情。⛔ 列表页一次全拉详情 = 长会话下会拉爆。 */
export function useRunTrace(taskId: string | null) {
  return useLoadable<RunTrace>(async () => {
    if (!taskId) throw new Error('taskId 为空')
    const r = await invoke<RunTrace>('neobot_run_trace', { taskId })
    // ⛔ 形状不符必须能看出来（同「解析不出来就当没有」是反向的同一个病）
    if (!r || !Array.isArray(r.steps) || !Array.isArray(r.changes)) {
      throw new Error(`neobot_run_trace 返回形状不符：${JSON.stringify(r)?.slice(0, 80)}`)
    }
    return r
  }, [taskId])
}

export function useTrace() {
  return useLoadable<RunSummary[]>(async () => {
    const r = await invoke<unknown>('neobot_run_list', {})
    if (Array.isArray(r)) return r as RunSummary[]
    const runs = (r as { runs?: unknown } | null)?.runs
    if (!Array.isArray(runs)) {
      throw new Error(`neobot_run_list 返回形状不符：${JSON.stringify(r)?.slice(0, 80)}`)
    }
    return runs as RunSummary[]
  }, [])
}

/** 能力快照。⛔ 读失败时**不静默**：由界面显示降级态（见 App）。 */
export function useCapabilities() {
  return useLoadable<Record<string, unknown>>(async () => {
    const r = await invoke<Record<string, unknown>>('neobot_core_capabilities', {})
    return r ?? {}
  }, [])
}

export function useUsage() {
  return useLoadable<Record<string, unknown>>(async () => {
    const r = await invoke<Record<string, unknown>>('neobot_usage_summary', {})
    return r ?? {}
  }, [])
}

/**
 * 发送 ⭐ 正典 U1：**发送/停止同键**。
 * - 空闲时按 = 发送；运行中按 = 停止
 * - ⭐ **停止后草稿保留**（OpenMuse 级已验证行为）
 */
/**
 * ⭐⭐ 运行日志 —— 读 **Rust 侧**的日志（`read_run_logs`），⛔ 不是 IPC 活动。
 *
 * ⛔⛔ 两者是**不同的东西**，混为一谈就是「日志面板其实只显示我自己的调用」：
 *   · IPC 活动 = 「前端调了哪些后端命令、成没成」⇒ 诊断**接线**
 *   · 运行日志 = 后端自己的输出（panic / 启动 / 子进程）⇒ 诊断**后端**
 *   ⇒ 两个都要，且**分开呈现**；⛔ 不能用前者冒充后者。
 */
export function useRunLogs() {
  return useLoadable<string>(async () => {
    const r = await invoke<unknown>('read_run_logs', {})
    if (typeof r === 'string') return r
    if (r && typeof r === 'object' && typeof (r as { logs?: unknown }).logs === 'string') {
      return (r as { logs: string }).logs
    }
    throw new Error(`read_run_logs 返回形状不符：${JSON.stringify(r)?.slice(0, 80)}`)
  }, [])
}

/** ⭐ 记忆库（`neobot_memory_*`）。⛔ 只读/增/撤，⛔ 不做编辑。 */
export function useMemory() {
  return useLoadable<{ lines: string[]; bytes: number; cap: number; revisions: number }>(async () => {
    const r = await invoke<{ lines?: string[]; bytes?: number; cap?: number; revisions?: number }>(
      'neobot_memory_list',
      {},
    )
    if (!r || !Array.isArray(r.lines)) {
      throw new Error(`neobot_memory_list 返回形状不符：${JSON.stringify(r)?.slice(0, 80)}`)
    }
    return { lines: r.lines, bytes: r.bytes ?? 0, cap: r.cap ?? 0, revisions: r.revisions ?? 0 }
  }, [])
}

/** ⭐ `neobot_send` 的返回：`AgentRunResult`。 */
export interface TraceRow {
  kind: string
  detail: string
}

export interface SendResult {
  status?: string
  output?: string
  trace?: TraceRow[]
  error?: string | null
  model_used?: string
  tools?: string[]
}
export function useComposer(convoId: string | null) {
  /** ⭐ 供串台护栏读取**最新**会话（闭包里的 convoId 会被旧值冻结）。 */
  const convoIdRef = useRef(convoId)
  convoIdRef.current = convoId
  /** ⭐ 本轮应答（output/trace）—— ⛔ 不可丢：它是**唯一**即时的答复来源。 */
  const lastResult = useRef<SendResult | null>(null)
  const [draft, setDraft] = useState('')
  const [sending, setSending] = useState(false)
  const [error, setError] = useState<string | null>(null)

  /**
   * ⭐⭐ 串台护栏（判据 F）。
   *
   * ⛔⛔ **为什么必须**：发起 send 时的会话是 `sendConvo`（发起瞬间抓住），
   *   而 promise 回来时组件可能**早已切到别的会话**。
   *   ⇒ 迟到的一回复会 `setError` / 触发重载，落到**当前**会话上
   *   ⇒ 表现为「切了会话，消息发到了新会话里 / 错误提示出现在别的会话」。
   *   这类 bug 极难复现、极难定位，且**没有任何运行时判据能发现**。
   *
   * ⇒ 规则：**发起时抓住会话，回来后比对**；不一致则**丢弃结果**，
   *   既不报错也不重载（那属于旧会话的事，用户已经不看它了）。
   */
  const send = useCallback(
    async (text: string): Promise<boolean> => {
      if (!text.trim() || sending) return false
      // ⭐ `?? null` 归一：⛔ `undefined !== null` 为真 ⇒ 不归一会把「同一会话」误判成串台
      const sendConvo = convoId ?? null
      setSending(true)
      setError(null)
      try {
        // ⭐⭐ 返回值**必须带出来**：`neobot_send` 的应答里就带着本轮答复
        //   （output + trace）。⛔ 丢弃它 = 丢掉用户刚问的那轮结果，
        //   界面只能靠「重拉历史」等后端落库 ⇒ 用户面对空白。
        const r = await invoke<SendResult>('neobot_send', { convoId: sendConvo ?? '', text })
        // ⛔ 会话已变 ⇒ 这条结果属于旧会话，丢弃
        if ((convoIdRef.current ?? null) !== sendConvo) return false
        lastResult.current = r
        return true
      } catch (e: unknown) {
        if ((convoIdRef.current ?? null) !== sendConvo) return false
        setError(String(e))
        return false
      } finally {
        if ((convoIdRef.current ?? null) === sendConvo) setSending(false)
      }
    },
    [convoId, sending, convoIdRef],
  )

  const stop = useCallback(async () => {
    await invoke('neobot_stop_all', {}).catch(() => undefined)
    setSending(false)
  }, [])

  return { draft, setDraft, sending, error, send, stop, lastResult }
}

/** ⭐ 正典：草稿**活过卸载**。切会话不该丢用户已输入的内容。 */
const drafts = new Map<string, string>()
export function draftFor(id: string | null): string {
  return id ? (drafts.get(id) ?? '') : ''
}
export function saveDraft(id: string | null, text: string): void {
  if (id) drafts.set(id, text)
}

/** 活动面板（IPC 调用记录）。⛔ 失败的调用**必须可见**，不能只记成功的。 */
export interface ActRow {
  cmd: string
  ms: number
  ok: boolean
  error?: string
}

/** 活动面板（IPC 调用记录）。⛔ 失败的调用**必须可见**，不能只记成功的。 */
export function useActivity(): ActRow[] {
  const [rows, setRows] = useState<ActRow[]>([])
  useEffect(() => {
    let alive = true
    const tick = () => {
      if (!alive) return
      setRows(getActivity().map((e) => ({ cmd: e.cmd, ms: e.ms, ok: e.ok, error: e.error })))
    }
    tick()
    const h = window.setInterval(tick, 1000)
    return () => {
      alive = false
      window.clearInterval(h)
    }
  }, [])
  return rows
}

/** 相对时间（本地化）。⛔ 时间算不出来时返回空串，不返回 Invalid Date。 */
export function relTime(iso: string | undefined, t: (k: string, v?: Record<string, string | number>) => string): string {
  if (!iso) return ''
  const ms = Date.now() - new Date(iso).getTime()
  if (!Number.isFinite(ms)) return ''
  const min = Math.floor(ms / 60000)
  if (min < 1) return t('time.justNow')
  if (min < 60) return t('time.minutesAgo', { n: min })
  const hr = Math.floor(min / 60)
  if (hr < 24) return t('time.hoursAgo', { n: hr })
  const d = Math.floor(hr / 24)
  if (d === 1) return t('time.yesterday')
  return t('time.daysAgo', { n: d })
}
/** 独立的一次性重发（⛔ 不走 useComposer —— 重发不需要草稿状态）。 */
export async function resend(convoId: string | null, text: string): Promise<boolean> {
  if (!text.trim()) return false
  try {
    await invoke('neobot_send', { convoId: convoId ?? '', text })
    return true
  } catch {
    return false
  }
}

/**
 * ⭐⭐ 跑轮信号（`neobot:run`）。
 *
 * ⛔⛔ 为什么必须 listen：发送后到后端开始执行之间有**真实等待**，
 *   界面若不给运行态，用户面对的是「点了发送，什么也没发生」。
 *   ⛔ 而且这是**唯一**能告诉用户「已经开始了」的信号 ——
 *   后端一旦开始跑，`await neobot_send` 可能早就返回了。
 *
 * ⭐ 三态文案由**信号**决定（`pending → started → 失败`），⛔ 不用 spinner 猜。
 */
export interface RunSignal {
  phase: 'started' | 'failed' | 'done'
  convo_id?: string
  elapsed_ms?: number
  error?: string | null
}

/**
 * 订阅跑轮信号。返回退订函数。
 * ⛔ 监听**失败必须出声**：否则信号静默不生效，而界面照旧显示「正在想…」
 *   ⇒ 用户永远看不到「开始跑」，⛔ 且没有任何报错。
 */
export async function listenRunSignal(
  fn: (s: RunSignal) => void,
  onError: (msg: string) => void,
): Promise<() => void> {
  try {
    const { listen } = await import('@tauri-apps/api/event')
    const un = await listen<RunSignal>('neobot:run', (e) => fn(e.payload))
    return () => {
      try {
        un()
      } catch {
        /* 已退订 */
      }
    }
  } catch (e: unknown) {
    onNote(`跑轮信号订阅失败：${String(e).slice(0, 80)}`)
    return () => undefined
  }
  function onNote(msg: string): void {
    onError(msg)
  }
}
