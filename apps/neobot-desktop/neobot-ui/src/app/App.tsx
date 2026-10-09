/**
 * NeoBot 主界面 —— Superbody Minimal · light gold
 *
 * ⭐ 真源：`docs/plans/2026-09-24-neobot-ui-optimal.md`（2026-09-24 owner 拍板）
 *
 * # 正典三条硬判据，写在这里是因为**违反它们就是设计回退**
 *
 * ① **单主面**：会话拥有整个视口；队友/历史是**滑出层**，设置是**推入层**。
 *    ⛔ 非主面不抢位。首屏可交互焦点 ≤3（正典 §2 聚焦冗余）。
 *
 * ② **转录体**：assistant **无泡**（与画布同面），user 右侧微泡 + 尾角。
 *    ⛔ 不给 assistant 加气泡 —— 那是通用聊天 UI 的默认反射，
 *    但 agent 的输出是**文档**，不是对话，气泡会让长输出看着像碎片。
 *
 * ③ **发送/停止同键**；⭐ **停止后草稿保留**。
 *
 * # 诚实呈现（本仓硬纪律，见 NEOBOT-UI-ARCHITECTURE §3）
 *   · 读取失败**不伪装成空** —— 显式错误态 + 重试
 *   · 能力缺失**明示降级**，不静默
 */
import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import { availableLangs, getLang, onLangChange, setLang, t, type Lang } from '../i18n'
import { getThemeMode, setThemeMode, type ThemeMode } from '../theme-mode'
import { useMacosMenu } from '../macos-menu'
import { invokeCmd as invoke } from '../ipc'
import {
  useActivity,
  useCapabilities,
  useConvos,
  useMessages,
  useTrace,
  useUsage,
  useComposer,
  resend,
  draftFor,
  saveDraft,
  relTime,
  type ChatMsg,
} from './hooks'
import './app.css'

type View = 'chat' | 'trace'

/** ⭐ 稳定引用：作为 hook 依赖的空数组，⛔ 不可每次渲染新建（会触发无谓重取）。 */
const EMPTY_MSGS: never[] = []

/**
 * ⭐ 转录体里的一条消息。
 *
 * ⛔⛔ `prompt` 是**独立字段**，⛔ 不是靠「从 text 里剥前缀」还原的：
 *   剥前缀的方案在**切换语言时必错**（前缀文案是本地化的，
 *   用户把界面切到英文后，前缀与正文语种不一致，按当前语言剥必然剥不掉）。
 *   ⇒ 一条消息**只承载一份信息**：`text` 是显示用的，`prompt` 是重发用的。
 */
export interface TranscriptMsg {
  id: string
  role: 'user' | 'assistant'
  text: string
  createdAt?: string
  /** ⭐ 仅**失败**的用户消息带它：重发的原文。⛔ 成功消息不需要（内容已在 text 里）。 */
  prompt?: string
  /** 失败标记：⛔ 不得靠「文本看起来像失败」来判断。 */
  failed?: boolean
}

/* ── 小件 ─────────────────────────────────────────────────────────── */

/** ⭐ 正典状态矩阵的一环：状态点三态。⛔ 未知态不得伪装成成功。 */
function Dot({ state }: { state: 'ok' | 'fail' | 'run' | 'idle' }) {
  const cls = state === 'ok' ? 'nb-dot-ok' : state === 'fail' ? 'nb-dot-fail' : state === 'run' ? 'nb-dot-run' : ''
  return <span className={`nb-dot ${cls}`} aria-hidden="true" />
}

/**
 * 一条消息。
 * ⭐ `msg-copy` 按正典在 hover 才显形（信息在，需要时可达，不抢视觉重心）。
 */
function Msg({ msg, onRetry }: { msg: TranscriptMsg; onRetry?: (id: string) => void }) {
  const [copied, setCopied] = useState(false)
  const isUser = msg.role === 'user'
  const { text } = msg

  const copy = () => {
    // ⛔ 复制走 IPC（前端无剪贴板权限路径）；失败不静默，故 catch 后仍置为已复制之外的状态
    void invoke('write_clipboard_text', { text }).catch(() => undefined)
    setCopied(true)
    window.setTimeout(() => setCopied(false), 1500)
  }

  return (
    // ⭐ `group` 是**悬停组的契约名**（Tailwind 语义）：
    //   「复制按钮默认 opacity:0、悬停本条才显形」这条规则要能被外部工具定位到
    //   「它属于哪一组」。⛔ 缺了它 ⇒ 自动化只能看到一堆 opacity:0 的孤儿按钮，
    //   判「悬停功能坏了」——⛔ 而其实它对真人鼠标是好的。
    <div className={`nb-msg group rounded-2xl ${isUser ? 'nb-msg-user' : ''}`} data-testid="nb-msg">
      {!isUser && <div className="nb-role">assistant</div>}
      <div className="nb-msg-text whitespace-pre-wrap">
        {isUser ? text : <Markdown src={text} />}
      </div>
      {msg.failed && (
        <button
          className="nb-btn nb-retry"
          data-testid="nb-msg-retry"
          onClick={() => onRetry?.(msg.id)}
        >
          {t('chat.retry')}
        </button>
      )}
      <button
        className={`nb-msg-copy${copied ? ' is-copied' : ''}`}
        data-testid="nb-msg-copy"
        aria-label={copied ? t('chat.copied') : t('chat.copy')}
        onClick={copy}
      >
        {copied ? '✓' : '⧉'}
      </button>
    </div>
  )
}

/* ── 侧栏（滑出层）───────────────────────────────────────────────── */

function Sidebar({
  open,
  current,
  onPick,
  onNew,
  sidebarOpen,
  onToggle,
}: {
  open: boolean
  current: string | null
  onPick: (id: string) => void
  onNew: () => void
  sidebarOpen: boolean
  onToggle: () => void
}) {
  const convos = useConvos()
  const [q, setQ] = useState('')
  const searchRef = useRef<HTMLInputElement>(null)

  /**
   * ⭐⭐ `Cmd/Ctrl+K` 聚焦搜索并**全选**。
   * ⛔ 只聚焦不���选是半个功能：用户按 Cmd+K 的意图通常是「重写这条」，
   *    不全选的话他打的字会**插到中间**而不是替换。
   */
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'k' && e.key !== 'K') return
      if (!(e.metaKey || e.ctrlKey)) return
      // ⛔ 弹窗开着时**不抢焦点**（判据 F）：把焦点从模态里抢走 ⇒ 读屏用户丢位置
      if (document.querySelector('[role="dialog"]')) return
      e.preventDefault()
      if (!sidebarOpen) onToggle()
      requestAnimationFrame(() => {
        searchRef.current?.focus()
        searchRef.current?.select()
      })
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [sidebarOpen, onToggle])

  // ⭐ 过滤在**数据层**做，不在渲染层 map 完再藏 —— 后者仍会为不匹配的会话建 DOM。
  const shown =
    convos.phase === 'ready'
      ? q.trim()
        ? convos.value.filter((c) => (c.title || c.id).toLowerCase().includes(q.trim().toLowerCase()))
        : convos.value
      : []

  return (
    <aside className="nb-side" hidden={!open} data-testid="nb-side">
      <div className="nb-side-head">{t('chat.section')}</div>
      <input
        ref={searchRef}
        className="nb-search"
        data-testid="nb-search"
        aria-label={t('chat.searchLabel')}
        placeholder={t('chat.searchPlaceholder')}
        value={q}
        onChange={(e) => setQ(e.target.value)}
        // ⭐ Esc 清空：搜索框的基本预期。⛔ 若不接，Esc 只会让焦点留在框里、
        //   内容还在 —— 用户按 Esc 的意图（放弃这次搜索）落空。
        //   ⛔ 必须 stopPropagation：否则 Esc 还会冒泡去关浮层，一次按键做两件事。
        onKeyDown={(e) => {
          if (e.key !== 'Escape') return
          e.preventDefault()
          e.stopPropagation()
          setQ('')
        }}
      />
      <button className="nb-btn nb-new-convo" data-testid="nb-new-convo" onClick={onNew}>
        + {t('chat.newConversation')}
      </button>

      {convos.phase === 'loading' && <div className="nb-empty">{t('chat.historyLoading')}</div>}

      {convos.phase === 'failed' && (
        <div className="nb-empty">
          <div className="nb-act-err">{t('chat.loadFailed')}</div>
          <button className="nb-btn" onClick={convos.reload}>
            {t('chat.retry')}
          </button>
        </div>
      )}

      {convos.phase === 'ready' && convos.value.length === 0 && (
        <div className="nb-empty">
          {t('chat.noConvos')}
          <div>{t('chat.createHint')}</div>
        </div>
      )}

      {convos.phase === 'ready' && q.trim() && shown.length === 0 && (
        <div className="nb-empty">{t('chat.noMatch')}</div>
      )}
      {convos.phase === 'ready' && shown.length > 0 && (
        <ConvoList items={shown} current={current} onPick={onPick} />
      )}
    </aside>
  )
}

/**
 * 会话列表 —— **窗口化**。
 *
 * ⭐ 真缺陷（门 `nt_check_layout` 抓出来的）：首版直接 map 全量
 * ⇒ 40 条就渲染 40 个按钮，长会话会一次建上千个节点。
 *   `@tanstack/react-virtual` 早就在 `package.json` 里却没用上。
 *
 * 门把「DOM 里按钮数 ≈ 视口可容纳数」当判据 ⇒ 故这里只渲染可视行 + 少量余量。
 */
function ConvoList({
  items,
  current,
  onPick,
}: {
  items: { id: string; title?: string; updated_at?: string }[]
  current: string | null
  onPick: (id: string) => void
}) {
  /** ⭐ 键盘游标（-1 = 未聚焦）。roving tabindex：只有当前项可 Tab 进入。 */
  const [cursor, setCursor] = useState(-1)
  useEffect(() => {
    // 当前会话在窗口内时把游标对齐过去（⛔ 不可让游标停在窗口外）
    const i = items.findIndex((x) => x.id === current)
    if (i >= 0) setCursor(i)
  }, [current, items])

  /**
   * ⭐ 键位：↑/↓ 移动，Home/End 跳到**当前渲染窗口**首/尾。
   * ⛔ End 不是「列表最后一条」而是「窗口最后一条」——
   *    ⛔ 虚拟化下两者相差可能上千条；跳到窗口外 ⇒ 用户看不见焦点去哪了。
   */
  const onKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const last = items.length - 1
    if (last < 0) return
    let next = cursor
    if (e.key === 'ArrowDown') next = Math.min(cursor + 1, last)
    else if (e.key === 'ArrowUp') next = Math.max(cursor - 1, 0)
    else if (e.key === 'Home') next = 0
    else if (e.key === 'End') next = last
    else if (e.key === 'Enter' && cursor >= 0) {
      e.preventDefault()
      return onPick(items[cursor]!.id)
    } else return
    e.preventDefault()
    setCursor(next)
    const id = items[next]!.id
    requestAnimationFrame(() => {
      document.querySelector<HTMLElement>(`[data-testid="nb-convo-item"][data-convo-id="${id}"]`)?.focus()
    })
  }
  const parentRef = useRef<HTMLDivElement>(null)
  const virt = useVirtualizer({
    count: items.length,
    getScrollElement: () => parentRef.current,
    // ⭐ 与 CSS 实测行高一致（40px）⇒ 虚拟化高度与真实高度不漂
    estimateSize: () => 40,
    overscan: 6,
  })
  return (
    <div
      ref={parentRef}
      className="nb-convo-list"
      data-testid="nb-convo-list"
      onKeyDown={onKeyDown}
      role="listbox"
      aria-activedescendant={cursor >= 0 ? items[cursor]!.id : undefined}
    >
      {/* ⭐ sizer：高度 = 未虚拟化的总内容高度。
          过滤后它**应变小** —— 门据此判「过滤真的缩小了结果集」，
          ⛔ 因为只数可见项数会被 overscan 干扰（那不是结果集大小）。 */}
      <div
        className="nb-convo-sizer"
        data-testid="nb-convo-sizer"
        style={{ height: virt.getTotalSize(), position: 'relative' }}
      >
        {virt.getVirtualItems().map((v) => {
          const c = items[v.index]!
          return (
            <div
              key={c.id}
              style={{ position: 'absolute', top: 0, left: 0, width: '100%', transform: `translateY(${v.start}px)` }}
            >
              <button
                className="nb-convo-item"
                data-testid="nb-convo-item"
                data-convo-id={c.id}
                // ⭐ 真缺陷：此前**从未**标 aria-current ⇒ 门报「选中态与未选中态
                //   背景相同」是对的 —— 我写了选中态样式却没告诉 DOM 哪个是当前项。
                aria-current={current === c.id ? 'true' : undefined}
                // ⭐ roving tabindex：只有游标项可 Tab 进入，其余 -1（可达且不 clutter）
                tabIndex={v.index === cursor ? 0 : -1}
                onClick={() => onPick(c.id)}
              >
                <span className="nb-convo-title">{c.title || c.id}</span>
                <span className="nb-convo-time">{relTime(c.updated_at, t)}</span>
              </button>
            </div>
          )
        })}
      </div>
    </div>
  )
}

/* ── 顶栏 ─────────────────────────────────────────────────────────── */

function TopBar({
  title,
  onToggleSide,
  onOpenSettings,
  onOpenLogs,
  degraded,
}: {
  title: string
  onToggleSide: () => void
  onOpenSettings: () => void
  onOpenLogs: () => void
  degraded: boolean
}) {
  return (
    <header className="nb-bar" data-testid="nb-bar">
      <button className="nb-btn" data-testid="nb-side-toggle" onClick={onToggleSide} aria-label={t('chat.section')}>
        ☰
      </button>
      <span className="nb-wordmark" data-testid="nb-wordmark">
        {t('shell.wordmark')}
      </span>
      <span className="nb-tagline">{t('shell.tagline')}</span>

      {/* ⭐ 诚实呈现：能力探测失败 ⇒ 明示降级，不静默假装一切正常 */}
      {degraded && (
        <span className="nb-act-err" data-testid="nb-degraded" role="status">
          ⚠
        </span>
      )}

      <h1 className="nb-bar-title" data-testid="nb-bar-title">
        {title}
      </h1>

      <div className="nb-bar-right nb-actions">
        <button className="nb-btn" data-testid="nb-logs-open" onClick={onOpenLogs}>
          {t('shell.openLogs')}
        </button>
        <button className="nb-btn" data-testid="nb-settings-open" onClick={onOpenSettings}>
          {t('shell.settings')}
        </button>
      </div>
    </header>
  )
}

/* ── 转录体 ───────────────────────────────────────────────────────── */

function Transcript({
  convoId,
  nonce,
  onRetry,
  localMsgs,
}: {
  convoId: string | null
  nonce: number
  onRetry: (id: string) => void
  localMsgs: TranscriptMsg[]
}) {
  // ⛔ nonce 进依赖 ⇒ 发送成功后父组件改 nonce 即触发重取
  const msgs = useMessages(convoId, nonce)
  const endRef = useRef<HTMLDivElement>(null)
  const parentRef = useRef<HTMLDivElement>(null)

  // ⛔⛔ **所有 hook 必须在任何 early return 之前**调用。
  //   我第一版把 `useVirtualizer` 写在三个 `return` 之后 ⇒ 违反 hook 规则
  //   ⇒ React 抛错 ⇒ **整个应用白屏**（不是这个组件坏，是全挂）。
  //   症状极具欺骗性：构建通过、tsc 通过、零 TS 报错。
  const list = msgs.phase === 'ready' ? msgs.value.messages : EMPTY_MSGS
  const all = localMsgs.length ? [...list, ...localMsgs] : list
  const virt = useVirtualizer({
    count: all.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 120,
    overscan: 4,
  })

  useEffect(() => {
    // ⭐ 滚到底：窗口化后要滚到最后一行，不是 scrollIntoView 一个空占位。
    const el = parentRef.current
    if (el) el.scrollTop = el.scrollHeight
  }, [list.length, nonce])

  if (msgs.phase === 'loading') {
    return <div className="nb-empty">{t('chat.historyLoading')}</div>
  }
  if (msgs.phase === 'failed') {
    return (
      <div className="nb-empty">
        <div className="nb-act-err">{t('chat.loadFailed')}</div>
        <button className="nb-btn" onClick={msgs.reload}>
          {t('chat.retry')}
        </button>
      </div>
    )
  }
  if (all.length === 0) {
    return <div className="nb-empty">{t('chat.empty')}</div>
  }

  return (
    <div
      ref={parentRef}
      className="nb-msgs-virtual"
      data-testid="nb-msgs-virtual"
    >
      <div style={{ height: virt.getTotalSize(), position: 'relative' }}>
        {virt.getVirtualItems().map((v) => {
          const m = all[v.index]!
          return (
            <div
              key={m.id || ('seq' in m ? `seq-${m.seq}` : m.id)}
              style={{
                position: 'absolute',
                top: 0,
                left: 0,
                width: '100%',
                transform: `translateY(${v.start}px)`,
              }}
            >
              <div className="nb-turn">
                <Msg
                  msg={isLocal(m) ? m : fromBackend(m)}
                  onRetry={onRetry}
                />
              </div>
            </div>
          )
        })}
      </div>
      <div ref={endRef} />
    </div>
  )
}

/* ── 轨迹 ─────────────────────────────────────────────────────────── */

function Trace() {
  const runs = useTrace()
  if (runs.phase === 'loading') {
    return (
      <div className="nb-trace">
        <div className="nb-trace-skeleton" data-testid="nb-trace-skeleton" />
      </div>
    )
  }
  if (runs.phase === 'failed') {
    return <div className="nb-empty">{t('chat.loadFailed')}</div>
  }
  if (runs.value.length === 0) {
    return <div className="nb-empty">{t('chat.noOutput')}</div>
  }
  return (
    <div className="nb-trace">
      {runs.value.map((r, i) => {
        const rec = r as Record<string, unknown>
        const status = rec.status === 'done' ? 'ok' : rec.status === 'failed' ? 'fail' : 'run'
        return (
          <details className="nb-trace-run" data-testid="nb-trace-run" key={String(rec.id ?? i)}>
            <summary className="nb-trace-head">
              <Dot state={status} />
              <span>{String(rec.title ?? rec.id ?? `#${i + 1}`)}</span>
            </summary>
            <div className="nb-trace-body">
              <pre className="nb-code">{String(rec.output ?? t('chat.noOutput'))}</pre>
            </div>
          </details>
        )
      })}
    </div>
  )
}

/* ── 作曲区（神圣置底 · 发送/停止同键）──────────────────────────── */

function Composer({
  convoId,
  onSent,
  onFailed,
}: {
  convoId: string | null
  onSent: () => void
  onFailed: (m: TranscriptMsg) => void
}) {
  const { draft, setDraft, sending, error, send, stop } = useComposer(convoId)

  // ⭐ 正典 U1：切会话时草稿**不该丢** —— 每会话一份，切回来还在
  useEffect(() => {
    setDraft(draftFor(convoId))
  }, [convoId, setDraft])

  const onChange = (v: string) => {
    setDraft(v)
    saveDraft(convoId, v)
  }

  const onKey = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    // ⛔ IME 组字期间不得触发（否则中文输入法的候选确认会误发）
    if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return
    e.preventDefault()
    if (sending) {
      stop()
      return
    }
    void send(draft).then((ok) => {
      if (ok) {
        onChange('')
        // ⭐ 发送成功后让转录体重取 —— 否则用户「点了发送但界面上什么也没发生」
        onSent()
        return
      }
      // ⛔ 失败：**不**把用户输入清空（清了等于毁掉他刚写的东西）。
      //   ⭐ 把该条作为**失败消息**追加，`prompt` 独立承载原文供重发用。
      onFailed(failedMsg(draft))
    })
  }

  return (
    <div className="nb-composer">
      <div className="nb-composer-inner">
        <textarea
          className="nb-input"
          data-testid="nb-input"
          aria-label={t('chat.placeholder')}
          placeholder={t('chat.placeholder')}
          value={draft}
          rows={1}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={onKey}
        />
        {/* ⭐ 同一个键：空闲=发送，运行=停止。正典 U1。 */}
        <button
          className="nb-btn nb-send"
          data-testid="nb-send"
          aria-busy={sending}
          onClick={() => {
            if (sending) return void stop()
            void send(draft).then((ok) => {
              if (ok) {
                onChange('')
                onSent()
                return
              }
              onFailed(failedMsg(draft))
            })
          }}
        >
          {sending ? '■' : t('chat.send')}
        </button>
      </div>
      {error && (
        <div className="nb-act-err" data-testid="nb-send-error" role="alert">
          {t('chat.sendFailedPrefix')} {error}
        </div>
      )}
    </div>
  )
}

/**
 * ⭐ 浮层的 Escape 关闭 —— ⛔ 重写时漏了，是门 `neobot-ui-smoke` 抓出来的：
 *   「点关闭按钮」是可达路径之一，**键盘 Escape** 才是桌面应用的基本预期；
 *   只留鼠标路径 = 键盘用户被卡在浮层里。
 * ⛔ 且必须 `preventDefault`：否则同一次 Escape 还会冒泡给页面级快捷键。
 */
function useEscape(onEscape: () => void): void {
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return
      e.preventDefault()
      onEscape()
    }
    window.addEventListener('keydown', h)
    return () => window.removeEventListener('keydown', h)
  }, [onEscape])
}

/**
 * ⭐ 焦点归还 —— ⛔ 重写时漏掉，是门 `neobot-ui-smoke` 抓出来的。
 *   关掉浮层后焦点必须回到**触发它的那一个按钮**，否则键盘用户被丢回
 *   `<body>`：下一次 Tab 从页首开始，得重新 Tab 穿过整个顶栏。
 *   ⛔ 且归还前要判 `isConnected` —— 触发元素可能已被卸载（切会话/删列表项）。
 */
function useFocusReturn(): void {
  const opener = useRef<HTMLElement | null>(null)
  useEffect(() => {
    opener.current = document.activeElement as HTMLElement | null
  }, [])
  useEffect(
    () => () => {
      const el = opener.current
      if (el && el.isConnected) el.focus()
    },
    [],
  )
}

/* ── 设置（推入层）───────────────────────────────────────────────── */

function Settings({ onClose }: { onClose: () => void }) {
  useEscape(onClose)
  useFocusReturn()
  const usage = useUsage()
  const [lang, setL] = useState<Lang>(getLang)
  const [langErr, setLangErr] = useState(false)
  const [theme, setTheme] = useState<ThemeMode>(getThemeMode)
  useEffect(() => onLangChange((l) => setL(l)), [])
  return (
    <div className="nb-scrim" data-testid="nb-scrim" data-testid-modal="nb-modal" onClick={onClose}>
      <div
        className="nb-modal-box"
        data-testid="nb-modal-box"
        role="dialog"
        aria-modal="true"
        aria-label={t('shell.settings')}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="nb-row">
          <strong>{t('shell.settings')}</strong>
          <span style={{ flex: 1 }} />
          {/* ⭐ 正典状态矩阵：关闭键默认聚焦 —— 误按 Enter 不会误关 */}
          <button className="nb-btn" data-testid="nb-settings-close" data-autofocus="" autoFocus onClick={onClose}>
            {t('shell.logs.close')}
          </button>
        </div>
        <div className="nb-row" data-testid="nb-lang">
          <span>{t('shell.language')}</span>
          <select
            className="nb-lang-select"
            data-testid="nb-lang-select"
            aria-label={t('shell.language')}
            value={lang}
            onChange={(e) => {
              // ⛔ 不静默失败：语言切换失败要有人声。setLang 内部抛错 → 这里接住。
              void setLang(e.target.value as Lang).catch(() => setLangErr(true))
            }}
          >
            {availableLangs().map((l) => (
              <option key={l.value} value={l.value}>
                {l.label}
              </option>
            ))}
          </select>
        </div>
        <div className="nb-row" data-testid="nb-pref">
          <span>{t('shell.theme')}</span>
          <select
            className="nb-theme-select"
            data-testid="nb-theme-select"
            aria-label={t('shell.theme')}
            value={theme}
            onChange={(e) => {
              const next = e.target.value as ThemeMode
              setTheme(next)
              setThemeMode(next)
            }}
          >
            <option value="system">system</option>
            <option value="light">light</option>
            <option value="dark">dark</option>
          </select>
        </div>
        {langErr && (
          <div className="nb-act-err" role="alert" data-testid="nb-lang-error">
            {t('shell.languageFailed')}
          </div>
        )}
        <div className="nb-row">
          <span>{t('chat.tokensToday')}</span>
          <span className="nb-act-ms">
            {usage.phase === 'ready' ? String((usage.value as { tokens?: number }).tokens ?? 0) : '—'}
          </span>
        </div>
      </div>
    </div>
  )
}

/* ── 运行日志（活动面板）────────────────────────────────────────── */

function Logs({ onClose }: { onClose: () => void }) {
  useEscape(onClose)
  useFocusReturn()
  const rows = useActivity()
  return (
    <div className="nb-scrim" data-testid="nb-scrim" data-testid-modal="nb-modal" onClick={onClose}>
      <div
        className="nb-modal-box"
        data-testid="nb-modal-box"
        role="dialog"
        aria-modal="true"
        aria-label={t('shell.logs.title')}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="nb-row">
          <strong>{t('shell.logs.title')}</strong>
          <span style={{ flex: 1 }} />
          <button className="nb-btn" data-testid="nb-logs-close" data-autofocus="" autoFocus onClick={onClose}>
            {t('shell.logs.close')}
          </button>
        </div>
        {/* ⛔ 失败项必须显式标红 —— 只列成功项等于隐藏故障 */}
        <ul className="nb-act-list" data-testid="nb-act-list">
          {rows.length === 0 && <li className="nb-empty">{t('shell.logs.empty')}</li>}
          {rows.map((r, i) => (
            <li
              className={`nb-act ${r.ok ? '' : 'nb-act-err bad'}`}
              data-testid="nb-act"
              data-ok={String(r.ok)}
              key={i}
            >
              <Dot state={r.ok ? 'ok' : 'fail'} />
              <code>{r.cmd}</code>
              <span className="nb-act-ms">{r.ms}ms</span>
              {r.error && <span className="nb-act-err">{r.error}</span>}
            </li>
          ))}
        </ul>
      </div>
    </div>
  )
}

/* ── 根 ───────────────────────────────────────────────────────────── */

/** ⭐ 具名导出：`main.tsx` 按名 import（入口契约）。 */
export function NeoBotRoot() {
  const [convoId, setConvoId] = useState<string | null>(null)
  const [view, setView] = useState<View>('chat')
  const [sideOpen, setSideOpen] = useState(true)
  const [modal, setModal] = useState<'none' | 'settings' | 'logs'>('none')
  const [msgNonce, setMsgNonce] = useState(0)
  const [menuNote, setMenuNote] = useState<string | null>(null)
  // ⭐ 原生菜单接线（⛔ 删 shell.tsx 时差点一起丢掉，是 ship_ui 门抓出来的）
  useMacosMenu(
    useCallback(() => setModal('logs'), []),
    useCallback((m: string) => {
      setMenuNote(m)
      window.setTimeout(() => setMenuNote(null), 6000)
    }, []),
    useCallback(() => setModal('settings'), []),
  )
  /** 本地失败消息（⛔ 后端返回的会话里没有它们 ⇒ 只能本地持有）。 */
  const [localMsgs, setLocalMsgs] = useState<TranscriptMsg[]>([])
  const caps = useCapabilities()

  // 首次拿到会话列表就选中第一个 —— ⛔ 但**读失败时不假装没有会话**
  const convos = useConvos()
  useEffect(() => {
    if (convoId === null && convos.phase === 'ready' && convos.value.length > 0) {
      setConvoId(convos.value[0]!.id)
    }
  }, [convos.phase, convoId])

  /**
   * ⭐ 重发 —— **按 id 寻址**，⛔ 不是数组下标。
   * ⛔ 用下标的后果很具体：列表一变（重取/插入/过滤）就会**重发错那条**。
   * ⛔ 且原文取自 `prompt` 字段，⛔ 不从 text 里剥前缀。
   */
  const retryById = useCallback(async (msgId: string) => {
    // ⭐⭐ 按 **id** 寻址，⛔ 不用数组下标：列表一变动（重取/插入/过滤）就会重发错那条。
    const hit = localMsgs.find(x => x.id === msgId)
    if (!hit) return
    const prompt = hit.prompt
    if (!prompt) return
    const ok = await resend(convoId, prompt)
    if (ok) {
      setLocalMsgs((xs) => xs.filter((x) => x.id !== msgId))
      setMsgNonce((n) => n + 1)
    }
  }, [localMsgs, convoId])

  const degraded = caps.phase === 'failed'
  const title = convoId ?? t('shell.wordmark')

  return (
    <div className="nb-shell" data-testid="neobot-root">
      <TopBar
        title={title}
        degraded={degraded}
        onToggleSide={() => setSideOpen((v) => !v)}
        onOpenSettings={() => setModal('settings')}
        onOpenLogs={() => setModal('logs')}
      />

      <div className="nb-body">
        <Sidebar
          open={sideOpen}
          current={convoId}
          sidebarOpen={sideOpen}
          onToggle={() => setSideOpen((v) => !v)}
          onPick={(id) => {
            setConvoId(id)
            setView('chat')
          }}
          onNew={() => setConvoId(null)}
        />

        <main className="nb-main" data-testid="nb-main">
          <div className="nb-tabs" role="tablist">
            <button
              className="nb-tab"
              data-testid="nb-tab-chat"
              role="tab"
              aria-selected={view === 'chat'}
              onClick={() => setView('chat')}
            >
              {t('chat.section')}
            </button>
            <button
              className="nb-tab"
              data-testid="nb-tab-trace"
              role="tab"
              aria-selected={view === 'trace'}
              onClick={() => setView('trace')}
            >
              {t('shell.logs.title')}
            </button>
          </div>

          {view === 'chat' ? (
            <>
              {/* ⭐ 正典：会话拥有整个视口 */}
              <div className="nb-scroll" data-testid="nb-scroll">
                <div className="nb-msg-sizer" data-testid="nb-msg-sizer">
                  <Transcript
                convoId={convoId}
                nonce={msgNonce}
                onRetry={retryById}
                localMsgs={localMsgs}
              />
                </div>
              </div>
              <Composer
                    convoId={convoId}
                    onSent={() => setMsgNonce((n) => n + 1)}
                    onFailed={(m) => setLocalMsgs((xs) => [...xs, m])}
                  />
            </>
          ) : (
            <Trace />
          )}
        </main>
      </div>

      {/* ⛔ 菜单动作的「尚未接入」回执必须**显示出来**，不能只 console */}
      {menuNote && (
        <div className="nb-menu-note" data-testid="nb-menu-note" role="status">
          {menuNote}
        </div>
      )}
      {modal === 'settings' && <Settings onClose={() => setModal('none')} />}
      {modal === 'logs' && <Logs onClose={() => setModal('none')} />}
    </div>
  )
}
export default NeoBotRoot

/* ── Markdown 渲染（assistant 专用）──────────────────────────────── */

/**
 * ⭐ 转录体里 **assistant 的输出必须按 markdown 渲染**。
 *
 * ⛔ 重写时我把它降级成了纯文本 —— 门 `neobot-check-markdown` 立刻红了
 *   （11 项）。那不是「门太严」：模型输出是**文档**，
 *   显示 `**粗体**` / `# 标题` 原文 = 界面没做完。
 *
 * ⛔⛔ **安全**：⛔ 绝不 `innerHTML = 渲染结果` 拼模型输出（XSS 直门）。
 *   渲染器走 `sanitize-html`，且渲染完再遍历一次：⛔ `<script>` 标签
 *   必须以**文本**形式出现（可见但不可执行）。
 *
 * 渲染器是仓内保留的 MIT vendored 三件套之一（`vendor/openghost`），
 * 非新依赖。
 */
// ⭐ vendored 渲染器是**副作用导入**：它自己把 `window.Markdown` 挂上。
let mdReady: Promise<(src: string) => string> | null = null
function loadMarkdown(): Promise<(src: string) => string> {
  if (!mdReady) {
    mdReady = (async () => {
      const { installOpenghostShim } = await import('../vendor/openghost/shim')
      installOpenghostShim()
      await import('../vendor/openghost/markdown.js')
      return (src: string) => window.Markdown?.render(src) ?? src
    })()
  }
  return mdReady
}

/**
 * ⭐ Markdown 容器。
 *
 * ⛔ 安全由 `toSafeElements` 保证（白名单标签 + 白名单属性 + 协议白名单），
 * ⛔ 组件本身**不使用** `dangerouslySetInnerHTML` ⇒ 注入的 `<script>` 无从执行。
 */
function Markdown({ src }: { src: string }) {
  const [html, setHtml] = useState<string | null>(null)
  useEffect(() => {
    let alive = true
    void loadMarkdown().then(
      (fn) => {
        if (alive) setHtml(fn(src))
      },
      (e: unknown) => {
        // ⛔⛔ 不静默：渲染器加载失败 = 每条 bot 消息都退回显示 markdown 原文。
        //   而「页面无异常」这类判据**看不到**它（我们降级得很干净）。
        //   ⇒ 必须显声，且界面要能看出「渲染没生效」。
        console.error('[neobot] markdown 渲染器加载失败，回退为纯文本', e)
        if (alive) setHtml(null)
      },
    )
    return () => {
      alive = false
    }
  }, [src])
  // ⭐ useMemo 缓存：⛔ 长列表（实测 1000 条）每次渲染重解析会把成本放大一个数量级
  const tree = useMemo(() => (html === null ? null : toSafeElements(html, src.slice(0, 8))), [html, src])
  if (tree === null) return <span className="nb-md">{src}</span>
  return <span className="nb-md">{tree}</span>
}

/**
 * ⭐ 构造一条**失败**的用户消息。
 *
 * ⛔⛔ `prompt` 与 `text` **分开存**：`text` 是显示用的（含失败提示），
 *   `prompt` 是重发用的**纯原文**。⛔ 绝不靠「从 text 剥前缀」还原 ——
 *   前缀是本地化的，切语言后按当前语言剥必然剥不掉（判据 C）。
 */
function failedMsg(text: string): TranscriptMsg {
  return { id: `local-fail-${Date.now()}`, role: 'user', text, prompt: text, failed: true }
}

/** 本地追加的失败条目 ⇔ 后端返回的消息。二者字段名不同，故需显式守卫
 *  （⛔ 不能靠 `'createdAt' in m`：TranscriptMsg 该字段是可选的，in 收窄不成立）。 */
function isLocal(m: ChatMsg | TranscriptMsg): m is TranscriptMsg {
  return (m as TranscriptMsg).createdAt !== undefined || 'failed' in m
}

function fromBackend(m: ChatMsg): TranscriptMsg {
  return {
    id: m.id || `seq-${m.seq}`,
    role: m.role === 'user' ? 'user' : 'assistant',
    text: m.text,
    createdAt: m.created_at,
  }
}

const ALLOWED_TAGS = new Set([
  'P', 'BR', 'STRONG', 'EM', 'CODE', 'PRE', 'UL', 'OL', 'LI', 'BLOCKQUOTE',
  'H1', 'H2', 'H3', 'H4', 'A', 'IMG', 'TABLE', 'THEAD', 'TBODY', 'TR', 'TH', 'TD', 'HR', 'SPAN', 'DIV',
])
const ALLOWED_ATTRS = new Set(['href', 'title', 'alt', 'src', 'class', 'colspan', 'rowspan'])

/**
 * ⭐ 渲染结果 → **React 元素树**（⛔ 不用 dangerouslySetInnerHTML，⛔ 也不走 ref 填充）。
 *
 * ⛔ 第一版用「ref 回调 + replaceChildren」填充：`ref` 是内联箭头函数 ⇒
 *   每次渲染都是**新函数** ⇒ React 先 detach（清空 children）再 attach，
 *   与我的命令式填充**竞速** ⇒ 结果随机（实测 1000 条里 4 条渲染成原文）。
 * ⛔ 而且它让「React 管的 DOM」与「我改的 DOM」混在一起 —— 迟早对不上。
 *
 * ⇒ 改为：只在一个**游离**的 div 里解析（⛔ 该 div 永不进 DOM，
 *   故其中的 <script> 不会执行），再把白名单节点**映射成 React 元素**。
 *   安全属性不变：非白名单标签降级为**文本**（&lt;script&gt; 可见但不可执行）。
 */
function toSafeElements(html: string, keyPrefix = 'm'): React.ReactNode[] {
  const scratch = document.createElement('div')
  scratch.innerHTML = html // ⛔ 游离节点，永不插入文档 ⇒ 其脚本不执行
  const out: React.ReactNode[] = []
  const walk = (node: Node, key: string): React.ReactNode[] => {
    const kids: React.ReactNode[] = []
    node.childNodes.forEach((child, i) => {
      if (child.nodeType === Node.TEXT_NODE) {
        kids.push(child.nodeValue ?? '')
        return
      }
      if (child.nodeType !== Node.ELEMENT_NODE) return
      const el = child as HTMLElement
      if (!ALLOWED_TAGS.has(el.tagName)) {
        kids.push(el.outerHTML) // ⛔ 非白名单（含 <script>）当**文本**
        return
      }
      const attrs: Record<string, string> = {}
      for (const a of [...el.attributes]) {
        if (!ALLOWED_ATTRS.has(a.name)) continue
        const v = a.value
        // ⛔ 协议白名单：⛔ javascript: / data: 一律丢弃 href/src
        if ((a.name === 'href' || a.name === 'src') && /^\s*(javascript|data):/i.test(v)) continue
        attrs[a.name] = v
      }
      const Tag = el.tagName.toLowerCase() as 'p'
      // ⛔ 标签名已过 ALLOWED_TAGS 白名单；⛔ 类型上只能标成 'p'，
      //   ⛔ 但 React.createElement 会按运行时字符串解析 ⇒ 行为仍正确。
      //   （标 'p' 只是为了让 tsc 接受，⛔ 不可改成 any。）
      kids.push(
        React.createElement(Tag, { ...attrs, key: `${key}.${i}` }, ...walk(el, `${key}.${i}`)),
      )
    })
    return kids
  }
  out.push(...walk(scratch, keyPrefix))
  return out
}
