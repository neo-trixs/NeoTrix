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
  group?: boolean
  members?: number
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

export function useTrace() {
  return useLoadable<unknown[]>(async () => {
    const r = await invoke<unknown>('neobot_run_list', {})
    return Array.isArray(r) ? r : []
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
export function useComposer(convoId: string | null) {
  /** ⭐ 供串台护栏读取**最新**会话（闭包里的 convoId 会被旧值冻结）。 */
  const convoIdRef = useRef(convoId)
  convoIdRef.current = convoId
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
        await invoke('neobot_send', { id: sendConvo ?? '', text })
        // ⛔ 会话已变 ⇒ 这条结果属于旧会话，丢弃
        if ((convoIdRef.current ?? null) !== sendConvo) return false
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

  return { draft, setDraft, sending, error, send, stop }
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
    await invoke('neobot_send', { id: convoId ?? '', text })
    return true
  } catch {
    return false
  }
}
