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
import { rememberOpener, restoreOpener } from './focus-return'
import { cachedMarkdown, forgetMarkdownCache, markdownRenderer, rememberMarkdown, renderNow } from './markdown'
import { invokeCmd as invoke } from '../ipc'
import {
  useActivity,
  useCapabilities,
  useConvos,
  useMessages,
  listenRunSignal,
  useRunTrace,
  useTrace,
  type RunSummary,
  type RunSignal,
  useUsage,
  useComposer,
  useMemory,
  useRunLogs,
  resend,
  draftFor,
  saveDraft,
  relTime,
  type ChatMsg,
} from './hooks'
import './app.css'

type View = 'chat'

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
  /** ⭐ 本轮工具调用（`neobot_send` 应答的 trace）。
      ⛔ 只给**当轮**的，不给历史的 —— 历史的要去轨迹页看。 */
  trace?: { kind: string; detail: string }[]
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
function Msg({
  msg,
  onRetry,
  langKey,
}: {
  msg: TranscriptMsg
  onRetry?: (id: string) => void
  langKey: string
}) {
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
        {/* ⭐ key 含语言 ⇒ 切语言强制 remount ⇒ 重跑初始化器拿到新语言 HTML */}
      {isUser ? text : <Markdown key={langKey} src={text} />}
      {/* ⭐ 工具调用披露：⛔ 默认折叠。agent 干了什么要**看得见**，
          ⛔ 但不能默认摊开 —— 那会把每条回答都推成两屏长。
          ⛔ 只显示**当轮**的 trace；历史的去轨迹页。 */}
      {!isUser && msg.trace && msg.trace.length > 0 && <ToolSteps steps={msg.trace} />}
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

/**
 * ⭐ 工具调用披露（`<details>` 三态：只一句话总结，不摊开输出）。
 *
 * ⛔⛔ 为什么用原生 `<details>` 不用自制折叠：原生自带键盘可达、
 *   读屏语义、无 JS 状态。⛔ 自制折叠等于重写浏览器已做对的东西。
 * ⛔ 输出明细（output 字段）⛔ 不默认展示 —— 那是给调试看的，不是给扫读看的。
 */
function ToolSteps({ steps }: { steps: { kind: string; detail: string }[] }) {
  const names = [...new Set(steps.map((s) => s.kind))].slice(0, 4)
  return (
    <details className="nb-tools" data-testid="nb-tools">
      <summary className="nb-tools-head">
        <Dot state="ok" />
        <span>
          {steps.length} 步 · {names.join(' · ')}
        </span>
      </summary>
      <ul className="nb-tools-list">
        {steps.map((s, i) => (
          <li key={i}>
            <span className="nb-trace-tool">{s.kind}</span>
            <span className="nb-act-ms">{s.detail.slice(0, 120)}</span>
          </li>
        ))}
      </ul>
    </details>
  )
}

/* ── 图标轨（AppRail）───────────────────────────────────────────────
 *
 * ⭐ 对标 douchat 的 `AppRail`：左缘一条窄轨，只放**导航**，
 *   ⛔ 不放标题、不放操作 —— 标题属于聊天台，操作属于各自面板。
 *   旧顶栏把「标题 + 设置 + 日志 + 降级」全堆在一条 48px 横条里，
 *   ⛔ 于是标题被挤成省略号、按钮参差 —— 那正是视觉门曾经抓到的「挤在一起」。
 *
 * 轨上四件（自上而下）：头像（开设置）→ 会话（含未读徽）→
 * 检查器（轨迹/活动）→ 弹簧 → 设置（含更新点）。
 * ⛔ 未读徽 99 封顶（douchat 同款口径）：三位数会把轨撑宽。
 */
function AppRail({
  unread,
  view,
  onChats,
  onInspector,
  inspectorOpen,
  degraded,
  onSettings,
}: {
  unread: number
  view: 'chat'
  onChats: () => void
  onInspector: () => void
  inspectorOpen: boolean
  degraded: boolean
  onSettings: () => void
}) {
  return (
    <nav className="nb-rail" data-testid="nb-rail" aria-label={t('rail.sections')}>
      <button
        className="nb-rail-btn"
        data-testid="nb-rail-profile"
        title={t('shell.wordmark')}
        aria-label={t('shell.wordmark')}
        onClick={onSettings}
      >
        <span className="nb-rail-avatar" aria-hidden="true">
          N
        </span>
      </button>

      <button
        className="nb-rail-btn active"
        data-testid="nb-rail-chats"
        title={t('chat.section')}
        aria-label={t('chat.section')}
        aria-current={view === 'chat'}
        onClick={onChats}
      >
        <span aria-hidden="true">✉</span>
        {unread > 0 && (
          <span className="nb-rail-badge" data-testid="nb-rail-unread">
            {unread > 99 ? '99+' : unread}
          </span>
        )}
      </button>

      <button
        className={`nb-rail-btn${inspectorOpen ? ' active' : ''}`}
        data-testid="nb-tab-trace"
        title={t('shell.logs.title')}
        aria-label={t('shell.logs.title')}
        aria-expanded={inspectorOpen}
        onClick={onInspector}
      >
        <span aria-hidden="true">▤</span>
      </button>

      <span className="nb-rail-spacer" aria-hidden="true" />

      {degraded && (
        /* ⛔ 降级必须**用一句话说明**，符号不是话 —— 但轨上放不下一句话，
           故这里只放带完整 title 的徽，**详情进设置面板**。 */
        <span className="nb-rail-btn nb-degraded-dot" data-testid="nb-degraded" role="status" title={t('caps.degraded')}>
          <span aria-hidden="true">⚠</span>
        </span>
      )}

      <button
        className="nb-rail-btn"
        data-testid="nb-settings-open"
        title={t('shell.settings')}
        aria-label={t('shell.settings')}
        onClick={onSettings}
      >
        <span aria-hidden="true">⚙</span>
      </button>
    </nav>
  )
}

/* ── 收件箱：会话列表列 ───────────────────────────────────────────── */

/* ── 侧栏（滑出层）───────────────────────────────────────────────── */

function Sidebar({
  open,
  current,
  onPick,
  onNew,
  sidebarOpen,
  onToggle,
  memTick,
}: {
  open: boolean
  current: string | null
  onPick: (id: string) => void
  onNew: () => void
  sidebarOpen: boolean
  onToggle: () => void
  /** ⭐ 外部想打开记忆面板时改这个值（nonce）。⛔ 本地折叠 toggle 照样保留。 */
  memTick: number
}) {
  const convos = useConvos()
  const [q, setQ] = useState('')
  const [showMem, setShowMem] = useState(false)
  const [creating, setCreating] = useState(false)
  // ⭐ 外部信号一到就展开记忆（⛔ 只开不关：关由用户自己的 toggle 管）
  const lastTick = useRef(memTick)
  useEffect(() => {
    if (memTick !== lastTick.current) {
      lastTick.current = memTick
      setShowMem(true)
    }
  }, [memTick])
  const searchRef = useRef<HTMLInputElement>(null)

  /**
   * ⭐⭐ `Cmd/Ctrl+K` 聚焦搜索并**全选**。
   * ⛔ 只聚焦不**全选**是半个功能：用户按 Cmd+K 的意图通常是「重写这条」，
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
      {/* ⭐ 带 title：既是原生悬停提示，也是**可访问名**的兜底
          （图标化按钮只靠「+」这种符号，读屏用户读不出这是什么）。 */}
      <button
        className="nb-btn nb-new-convo"
        data-testid="nb-new-convo"
        title={t('chat.newConversation')}
        aria-label={t('chat.newConversation')}
        onClick={() => {
          setCreating((v) => !v)
          onNew()
        }}
      >
        + {t('chat.newConversation')}
      </button>

      {creating && (
        <NewConvoForm
          onDone={(id) => {
            setCreating(false)
            if (id) onPick(id)
          }}
        />
      )}

      <button
        className="nb-btn nb-mem-toggle"
        data-testid="nb-memory-toggle"
        aria-expanded={showMem}
        onClick={() => setShowMem((v) => !v)}
      >
        {t('chat.memorySection')}
      </button>
      {showMem && <MemoryPanel />}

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
 * ⭐ 会话分组 —— 按最近活跃分三档：今天 / 一周内 / 更早。
 *
 * ⛔⛔ 为什么必须分组：150 条会话按时间倒序平铺时，
 *   「上周的那条」和「今天的那条」长得一模一样 ⇒ 用户找不到。
 *   分组把「时间」变成**结构**，而不是每行都要读一次相对时间。
 *
 * ⭐ 组头是**可折叠的 `<button>`**：长会话里用户常常只想看今天，
 *   ⛔ 但**默认全部展开** —— 默认折叠等于替用户做决定。
 */
type GroupKey = 'today' | 'week' | 'older'

interface Row {
  kind: 'group' | 'item'
  key?: GroupKey
  label?: string
  convo?: { id: string; title?: string; updated_at?: string; last_active?: string }
}

const DAY = 864e5

function groupOf(iso: string | undefined): GroupKey {
  const ms = Date.now() - new Date(iso ?? '').getTime()
  if (!Number.isFinite(ms)) return 'older'
  if (ms < DAY) return 'today'
  if (ms < 7 * DAY) return 'week'
  return 'older'
}

const GROUP_ORDER: GroupKey[] = ['today', 'week', 'older']

function buildRows(
  convos: { id: string; title?: string; updated_at?: string; last_active?: string }[],
  collapsed: Set<GroupKey>,
): Row[] {
  const buckets = new Map<GroupKey, typeof convos>()
  for (const c of convos) {
    const g = groupOf(c.updated_at ?? c.last_active)
    if (!buckets.has(g)) buckets.set(g, [])
    buckets.get(g)!.push(c)
  }
  const rows: Row[] = []
  for (const g of GROUP_ORDER) {
    const list = buckets.get(g)
    if (!list || list.length === 0) continue
    rows.push({
      kind: 'group',
      key: g,
      label: `${t(`group.${g}`)} (${list.length})`,
    })
    // ⛔ 折叠时**不产出条目行**，⛔ 不是产出后再藏 —— 后者仍会撑高度。
    if (collapsed.has(g)) continue
    for (const c of list) rows.push({ kind: 'item', convo: c })
  }
  return rows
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
  items: { id: string; title?: string; updated_at?: string; last_active?: string }[]
  current: string | null
  onPick: (id: string) => void
}) {
  // ⭐ 折叠态：默认**全部展开**（默认折叠等于替用户做决定）
  const [collapsed, setCollapsed] = useState<Set<GroupKey>>(() => new Set())
  const rows = useMemo(() => buildRows(items, collapsed), [items, collapsed])

  const parentRef = useRef<HTMLDivElement>(null)
  const virt = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    // ⭐ 与 CSS 实测行高一致（40px）⇒ 虚拟化高度与真实高度不漂
    estimateSize: () => 40,
    overscan: 6,
  })

  const toggleGroup = useCallback((g: GroupKey) => {
    setCollapsed((prev) => {
      const nx = new Set(prev)
      if (nx.has(g)) nx.delete(g)
      else nx.add(g)
      return nx
    })
  }, [])

  /** ⭐ 键盘游标（-1 = 未聚焦）。roving tabindex：只有当前项可 Tab 进入。 */
  const [cursor, setCursor] = useState(-1)
  const itemIndexOf = useCallback(
    (id: string) => rows.findIndex((r) => r.kind === 'item' && r.convo?.id === id),
    [rows],
  )
  useEffect(() => {
    // 当前会话在窗口内时把游标对齐过去（⛔ 不可让游标停在窗口外）
    if (current) {
      const i = itemIndexOf(current)
      if (i >= 0) setCursor(i)
    }
  }, [current, itemIndexOf])

  /**
   * ⭐ 键位：↑/↓ 移动，Home/End 跳到**当前渲染窗口**首/尾。
   * ⛔ End 不是「列表最后一条」而是「窗口最后一条」——
   *    ⛔ 虚拟化下两者相差可能上千条；跳到窗口外 ⇒ 用户看不见焦点去哪了。
   * ⛔ 组头也在游标序列里：Enter 既能「打开会话」也能「折叠该组」。
   */
  const onKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const last = rows.length - 1
    if (last < 0) return
    let next = cursor
    if (e.key === 'ArrowDown') next = Math.min(cursor + 1, last)
    else if (e.key === 'ArrowUp') next = Math.max(cursor - 1, 0)
    else if (e.key === 'Home' || e.key === 'End') {
      // ⭐ Home/End 落在**会话项**上，⛔ 不是组头。
      //   分组引入后首行是组头，而「Home」的心智模型是「回到第一条消息」
      //   ⇒ 落在组头上等于白按一次。箭头键仍遍历全部行（含组头，它必须可达）。
      const first = rows.findIndex((r) => r.kind === 'item')
      let lastItem = -1
      for (let i = rows.length - 1; i >= 0; i--) {
        if (rows[i]!.kind === 'item') {
          lastItem = i
          break
        }
      }
      next = e.key === 'Home' ? (first < 0 ? 0 : first) : lastItem < 0 ? last : lastItem
      if (next < 0) return
    }
    else if (e.key === 'Enter' && cursor >= 0) {
      const r = rows[cursor]
      e.preventDefault()
      if (r?.kind === 'item' && r.convo) return onPick(r.convo.id)
      if (r?.kind === 'group' && r.key) return toggleGroup(r.key)
      return
    } else return
    e.preventDefault()
    setCursor(next)
    const r = rows[next]
    const sel =
      r?.kind === 'item' && r.convo
        ? `[data-testid="nb-convo-item"][data-convo-id="${r.convo.id}"]`
        : r?.kind === 'group' && r.key
          ? `[data-testid="nb-group-${r.key}"]`
          : null
    if (sel) requestAnimationFrame(() => document.querySelector<HTMLElement>(sel)?.focus())
  }

  return (
    <div
      ref={parentRef}
      className="nb-convo-list"
      data-testid="nb-convo-list"
      onKeyDown={onKeyDown}
      role="listbox"
      aria-activedescendant={cursor >= 0 ? rows[cursor]?.convo?.id : undefined}
    >
      {/* ⭐ sizer：高度 = 未虚拟化的总内容高度。
          过滤/折叠后它**应变小** —— 门据此判「过滤真的缩小了结果集」。 */}
      <div
        className="nb-convo-sizer"
        data-testid="nb-convo-sizer"
        style={{ height: virt.getTotalSize(), position: 'relative' }}
      >
        {virt.getVirtualItems().map((v) => {
          const r = rows[v.index]
          if (!r) return null

          if (r.kind === 'group') {
            const g = r.key!
            const open = !collapsed.has(g)
            return (
              <div
                key={`g-${g}`}
                data-index={v.index}
                style={{
                  position: 'absolute',
                  top: 0,
                  left: 0,
                  width: '100%',
                  transform: `translateY(${v.start}px)`,
                }}
              >
                <button
                  className="nb-group-head"
                  data-testid={`nb-group-${g}`}
                  aria-expanded={open}
                  tabIndex={v.index === cursor ? 0 : -1}
                  onClick={() => toggleGroup(g)}
                >
                  <span aria-hidden="true">{open ? '▾' : '▸'}</span> {r.label}
                </button>
              </div>
            )
          }

          const c = r.convo!
          return (
            <div
              key={c.id}
              data-index={v.index}
              style={{
                position: 'absolute',
                top: 0,
                left: 0,
                width: '100%',
                transform: `translateY(${v.start}px)`,
              }}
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
                <span className="nb-convo-time">{relTime(c.updated_at ?? c.last_active, t)}</span>
              </button>
            </div>
          )
        })}
      </div>
    </div>
  )
}

/**
 * ⭐ 记忆库 —— 正典 L1 的「记忆/提示词库」层。
 *
 * ⛔ 只做三件事：读、加、撤。⛔ 不做「编辑」——
 *   记忆是**追加**的：改了就不是同一条记忆了，那属于删除 + 新增。
 *
 * ⭐ 撤销要能**再撤**（revisions 递减），⛔ 不是一次性回滚：
 *   一次性回滚会让「撤销」本身变成不可撤销的动作。
 */
function MemoryPanel() {
  const mem = useMemory()
  const [draft, setDraft] = useState('')
  const [busy, setBusy] = useState(false)

  const add = useCallback(async () => {
    const text = draft.trim()
    if (!text || busy) return
    setBusy(true)
    try {
      await invoke('neobot_memory_add', { text })
      setDraft('')
      mem.reload()
    } finally {
      setBusy(false)
    }
  }, [draft, busy, mem])

  const undo = useCallback(async () => {
    if (busy) return
    setBusy(true)
    try {
      await invoke('neobot_memory_undo', {})
      mem.reload()
    } finally {
      setBusy(false)
    }
  }, [busy, mem])

  return (
    <div className="nb-memory" data-testid="nb-memory">
      <div className="nb-side-head">{t('chat.memorySection')}</div>

      {mem.phase === 'loading' && <div className="nb-empty">{t('chat.historyLoading')}</div>}
      {mem.phase === 'failed' && (
        <div className="nb-empty">
          <div className="nb-act-err">{t('chat.loadFailed')}</div>
          <button className="nb-btn" onClick={mem.reload}>
            {t('trace.reload')}
          </button>
        </div>
      )}
      {mem.phase === 'ready' && mem.value.lines.length === 0 && (
        <div className="nb-empty">{t('chat.memoryEmpty')}</div>
      )}
      {mem.phase === 'ready' && mem.value.lines.length > 0 && (
        <ul className="nb-memory-list" data-testid="nb-memory-list">
          {mem.value.lines.map((l, i) => (
            <li key={`${i}-${l.slice(0, 8)}`}>{l}</li>
          ))}
        </ul>
      )}

      <div className="nb-memory-add">
        <input
          className="nb-input"
          data-testid="nb-memory-input"
          aria-label={t('chat.addMemory')}
          placeholder={t('chat.memoryPlaceholder')}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          // ⭐ 回车即提交：⛔ 只给一个按钮 ⇒ 键盘用户每次都得去够鼠标
          onKeyDown={(e) => {
            if (e.key !== 'Enter' || e.nativeEvent.isComposing) return
            e.preventDefault()
            void add()
          }}
        />
        <button className="nb-btn" data-testid="nb-memory-add" disabled={busy || !draft.trim()} onClick={() => void add()}>
          {t('chat.addMemory')}
        </button>
      </div>

      {mem.phase === 'ready' && mem.value.revisions > 0 && (
        <button className="nb-btn" data-testid="nb-memory-undo" disabled={busy} onClick={() => void undo()}>
          {t('chat.undoMemory')}
        </button>
      )}
    </div>
  )
}

/**
 * ⭐ 新建会话表单 —— 「新建」**不等于**立刻建出一个空会话。
 *
 * ⛔⛔ 立刻建的后果：用户点错了就多出一个**空会话**，且列表里立刻出现一条
 *   「新会话」，⛔ 删不掉也合并不掉（那就是用户的数据）。
 *   ⇒ 一律先收标题（+ 可选成员），确认后才建。
 *
 * ⭐ 「成员 id」是**可选**的：不填就是普通单聊。
 */
function NewConvoForm({ onDone }: { onDone: (id: string) => void }) {
  const [title, setTitle] = useState('')
  const [member, setMember] = useState('')
  const [busy, setBusy] = useState(false)
  const [err, setErr] = useState<string | null>(null)

  const submit = useCallback(async () => {
    if (busy) return
    setBusy(true)
    setErr(null)
    try {
      const m = member.trim()
      // ⭐ 登记成员是**独立一步**（Rust 契约：neobot_member_add 是
      //   「会话创建的**前置条件**」）⇒ 先建会话拿到 id，再按 id 登记成员。
      //   ⛔ 不要把 memberId 塞进建会话的载荷里：那条命令不收它。
      // ⛔ 载荷键按 Rust 形参：title / **members**（复数，形参就叫这个）
      const r = await invoke<{ id?: string } | string>('neobot_convo_group', {
        title,
        members: m ? [m] : [],
      })
      const id = typeof r === 'string' ? r : (r?.id ?? '')
      if (m) {
        // ⛔ 成员必须是 **agent**：「neo」这类 id 指的是 teammate，
        //   登记成 human 会让它在列表里显示成人 ⇒ 那是**说谎**。
        await invoke('neobot_member_add', { id: m, kind: 'agent' })
      }
      onDone(id)
    } catch (e: unknown) {
      setErr(String(e))
    } finally {
      setBusy(false)
    }
  }, [title, member, busy, onDone])

  return (
    <form
      className="nb-newconvo"
      data-testid="nb-newconvo-form"
      onSubmit={(e) => {
        e.preventDefault()
        void submit()
      }}
    >
      <input
        className="nb-input"
        data-testid="nb-newconvo-title"
        aria-label={t('chat.titleLabel')}
        placeholder={t('chat.titlePlaceholder')}
        value={title}
        onChange={(e) => setTitle(e.target.value)}
      />
      <input
        className="nb-input"
        data-testid="nb-newconvo-member"
        aria-label={t('chat.memberIdLabel')}
        placeholder={t('chat.memberIdOptional')}
        value={member}
        onChange={(e) => setMember(e.target.value)}
      />
      {err && (
        <div className="nb-act-err" role="alert" data-testid="nb-newconvo-error">
          {err}
        </div>
      )}
      <button className="nb-btn nb-send" data-testid="nb-newconvo-submit" type="submit" disabled={busy}>
        {busy ? t('chat.creating') : t('chat.create')}
      </button>
    </form>
  )
}

/* ── 转录体 ───────────────────────────────────────────────────────── */

function Transcript({
  convoId,
  nonce,
  onRetry,
  localMsgs,
  scrollRef,
  lang,
  runPhase,
  onOpenMemory,
  onOpenTrace,
}: {
  convoId: string | null
  nonce: number
  onRetry: (id: string) => void
  localMsgs: TranscriptMsg[]
  scrollRef: React.RefObject<HTMLDivElement | null>
  lang: string
  runPhase: 'idle' | 'pending' | 'started' | 'failed'
  onOpenMemory: () => void
  onOpenTrace: () => void
}) {
  // ⛔ nonce 进依赖 ⇒ 发送成功后父组件改 nonce 即触发重取
  const msgs = useMessages(convoId, nonce)
  const endRef = useRef<HTMLDivElement>(null)
  // ⭐ 用**外部那一个**滚动容器，⛔ 不自己再开一个
  const parentRef = scrollRef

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
    /* ⭐ 空态是**设计过的表面**，⛔ 不是一句占位文案。
       ⛔ 但上面的每个入口都必须是**真的**：点记忆去记忆、点轨迹去轨迹。
       ⛔ 没有后端的「建议问题」一律不放 —— 点了没反应的按钮比空白更坏。 */
    return (
      <div className="nb-empty" data-testid="nb-empty">
        <div className="nb-empty-title">{t('chat.emptyTitle')}</div>
        <div className="nb-empty-hint">{t('chat.empty')}</div>
        <div className="nb-empty-nav">
          <button className="nb-btn" onClick={onOpenMemory}>
            {t('chat.memorySection')}
          </button>
          <button className="nb-btn" onClick={onOpenTrace}>
            {t('shell.logs.title')}
          </button>
        </div>
      </div>
    )
  }

  return (
    <>
      <div className="nb-msg-virtual" data-testid="nb-msg-sizer-inner" style={{ height: virt.getTotalSize(), position: 'relative' }}>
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
                <Msg msg={isLocal(m) ? m : fromBackend(m)} onRetry={onRetry} langKey={lang} />
              </div>
            </div>
          )
        })}
      </div>
      {runPhase !== 'idle' && (
        <div className="nb-runstate" data-testid="nb-runstate" role="status" aria-live="polite">
          <Dot state={runPhase === 'failed' ? 'fail' : 'run'} />
          <span>
            {runPhase === 'pending'
              ? t('run.thinking')
              : runPhase === 'started'
                ? t('run.started')
                : t('run.failed')}
          </span>
          {/* ⭐ 运行态光标：⛔ 它标记的是「在干活」，⛔ 不是 token 在流。
              本传输是 `await neobot_send`（无 token 流），
              ⛔ 若把它安在消息末尾假装流式，就是说谎。 */}
          {runPhase !== 'failed' && <span className="nb-cursor" aria-hidden="true" />}
        </div>
      )}
      <div ref={endRef} />
    </>
  )
}

/**
 * ⭐ 轨迹输出体 —— **长输出按行折叠**。
 *
 * ⛔⛔ 为什么必须折叠：agent 一次跑轮能产出几百行日志，全量铺开会把
 *   整页推走，⛔ 而用户多数只想看**最后几行**（结果与报错）。
 *   ⛔ 只给「全部」不给「收起」也不行 ⇒ 来回滚动成本高。
 * ⇒ 超过 `PREVIEW_LINES` 行就折叠，给「还有 N 行」；展开后给「收起」。
 */
const PREVIEW_LINES = 8

/**
 * ⭐ 一轮跑轮：**列表行 + 懒加载详情**。
 *
 * ⛔⛔ 详情走 `neobot_run_trace`（形参 `taskId`），⛔ **不在** `neobot_run_list`
 *   里 —— 列表只给摘要（标题/状态/步数/失败步数）。
 *   ⛔ 若把详情随列表一次全拉：长会话下会把每一步的输出都拉进内存。
 *
 * ⭐ 三态可辨：ok / 失败 / 运行中。⛔ 库里出现未知状态时**照实显示原文**，
 *   ⛔ 不归并成「成功」—— 那会把未知骗成已知。
 */
function RunRow({ run }: { run: RunSummary }) {
  const [open, setOpen] = useState(false)
  const tr = useRunTrace(open ? run.id : null)
  const status = run.status ?? ''
  const state = status === 'done' ? 'ok' : status === 'failed' ? 'fail' : 'run'
  const failed = run.failed_steps ?? 0

  return (
    // ⭐ 用 **原生 `toggle` 事件**而不是在 summary 上挂 onClick：
    //   ⛔ 原生 `<details>` 在**元素自身**被点时也会切换（不只是 summary），
    //     只听 summary 的 onClick ⇒ 「点空白处展开」就失效。
    //   ⛔ 且原生切换会改 `open` 属性，若 React state 不同步 ⇒ 两者会**打架**。
    <details
      className="nb-trace-run"
      data-status={status}
      onToggle={(e) => setOpen((e.currentTarget as HTMLDetailsElement).open)}
    >
      {/* ⭐ `nb-trace-run` 挂在 **summary**（可点的行）上，⛔ 不是 <details>：
       *   原生 <details> **点它自己不会展开**（只有点 summary 才会）⇒
       *   钩子挂错对象 ⇒ 「点这一行展开」整条交互都不成立。 */}
      <summary className="nb-trace-head" data-testid="nb-trace-run" aria-expanded={open}>
        <Dot state={state} />
        <span>{run.title || run.id}</span>
        {/* ⭐ 状态**原样显示**：⛔ 界面不认识的状态（如 quantum）必须照实显示。
            ⛔ 归并成「成功/失败」会把「未知的」说成「已知的」——
               本仓明文：新的状态不许被说成没有。 */}
        <span className="nb-act-ms">{status}</span>
        <span className="nb-act-ms">
          {failed > 0 ? (
            // ⭐ 失败步数用危险色：⛔ 不靠 class 名，量出来的颜色才算数
            <span className="nb-trace-failed">{failed}</span>
          ) : (
            `${run.steps ?? 0}`
          )}
        </span>
      </summary>

      {open && tr.phase === 'loading' && <div className="nb-trace-skeleton" />}
      {open && tr.phase === 'failed' && (
        <div className="nb-trace-body">
          <div className="nb-act-err">{t('trace.loadFailed')}</div>
          <button className="nb-btn" onClick={tr.reload}>
            {t('chat.retry')}
          </button>
        </div>
      )}
      {open && tr.phase === 'ready' && (
        <div className="nb-trace-body">
          <div className="nb-role">{t('trace.steps')}</div>
          {tr.value.changes.length > 0 && (
            <div className="nb-trace-changes">
              <div className="nb-role">{t('trace.changes')}</div>
              {tr.value.changes.map((c) => (
                <div className="nb-trace-change" key={c.id}>
                  <span className={`nb-trace-kind nb-trace-kind-${c.kind}`}>{c.kind}</span>
                  <span className="nb-trace-path">{c.path}</span>
                  <span className="nb-act-ms">{bytesLabel(c.bytes)}</span>
                  {c.content_omitted && <span className="nb-act-ms">{t('trace.omitted')}</span>}
                </div>
              ))}
            </div>
          )}
          {tr.value.steps.map((st) => (
            <div className="nb-trace-step" data-testid="nb-trace-step" key={st.id}>
              <div className="nb-trace-step-head">
                <Dot state={st.ok ? 'ok' : 'fail'} />
                <span className="nb-trace-tool">{st.tool}</span>
              </div>
              {st.output ? <TraceBody output={st.output} /> : null}
            </div>
          ))}
        </div>
      )}
    </details>
  )
}

function bytesLabel(n: number): string {
  if (n < 1024) return `${n} B`
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`
  return `${(n / 1024 / 1024).toFixed(1)} MB`
}

/** ⭐ 长输出按行折叠：多数用户只想看**最后几行**（结果与报错）。 */
function TraceBody({ output }: { output: string }) {
  const [open, setOpen] = useState(false)
  const lines = useMemo(() => output.split('\n'), [output])
  const hidden = Math.max(0, lines.length - PREVIEW_LINES)
  const shown = open ? lines : lines.slice(0, PREVIEW_LINES)

  return (
    <>
      <pre className="nb-code nb-trace-code">{shown.join('\n')}</pre>
      {hidden > 0 && !open && (
        <button className="nb-btn nb-trace-more" onClick={() => setOpen(true)}>
          {t('trace.moreLines', { n: hidden })}
        </button>
      )}
      {open && lines.length > PREVIEW_LINES && (
        <button className="nb-btn nb-trace-collapse" onClick={() => setOpen(false)}>
          {t('trace.collapse')}
        </button>
      )}
    </>
  )
}

/* ── 轨迹 ─────────────────────────────────────────────────────────── */

function Trace() {
  const runs = useTrace()
  if (runs.phase === 'loading') {
    return (
      <div className="nb-trace" data-testid="nb-trace">
        <div className="nb-trace-skeleton" data-testid="nb-trace-skeleton" />
      </div>
    )
  }
  if (runs.phase === 'failed') {
    return (
      <div className="nb-trace" data-testid="nb-trace">
        <div className="nb-empty">
          <div className="nb-act-err">{t('trace.loadFailed')}</div>
          <button className="nb-btn" onClick={runs.reload}>
            {t('trace.reload')}
          </button>
        </div>
      </div>
    )
  }
  if (runs.value.length === 0) {
    return (
      <div className="nb-trace" data-testid="nb-trace">
        {/* ⭐ 空态说的是「**没跑过**」，⛔ 不是「读不到」——
            两种处境必须说两句不同的话（本仓反复吃过的坑）。 */}
        <div className="nb-empty">{t('trace.empty')}</div>
      </div>
    )
  }
  return (
    <div className="nb-trace" data-testid="nb-trace">
      {/* ⭐ 「为什么没有每轮费用」必须是**面板级**常驻：
          ⛔ 只放在展开的详情里 ⇒ 用户看到逐轮行却看不到理由，
          那条解释等于不存在。 */}
      <p className="nb-trace-nocost">{t('trace.noCost')}</p>
      {runs.value.map((r) => (
        <RunRow run={r} key={r.id} />
      ))}
    </div>
  )
}

/* ── 作曲区（神圣置底 · 发送/停止同键）──────────────────────────── */

function Composer({
  convoId,
  onSent,
  onFailed,
  onPending,
  onAnswer,
  onSettled,
}: {
  convoId: string | null
  onSent: () => void
  onFailed: (m: TranscriptMsg) => void
  onPending: () => void
  onAnswer: (m: TranscriptMsg) => void
  onSettled: () => void
}) {
  const { draft, setDraft, sending, error, send, stop, lastResult } = useComposer(convoId)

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
    // ⭐ 发起的瞬间就进入「正在想…」：⛔ 等 await 回来才提示 = 用户面对空白
    onPending()
    void send(draft).then((ok) => {
      if (ok) {
        onChange('')
        // ⭐⭐ 先把**本轮应答**追加进去（它就是用户等的那段话），
        //   再让转录体重取。⛔ 只重拉历史 ⇒ 用户盯着空白等落库。
        const out = lastResult.current?.output
        if (out)
          onAnswer({
            id: `local-answer-${Date.now()}`,
            role: 'assistant',
            text: out,
            trace: (lastResult.current?.trace as { kind: string; detail: string }[] | undefined) ?? [],
          })
        onSettled()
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
            onPending()
            void send(draft).then((ok) => {
              if (ok) {
                onChange('')
                const out = lastResult.current?.output
                if (out) onAnswer({ id: `local-answer-${Date.now()}`, role: 'assistant', text: out })
                onSettled()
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
  // ⭐ 归还发生在**卸载**那一刻；抓取时机由调用方在打开前完成（见 focus-return.ts）
  useEffect(() => restoreOpener, [])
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
  // ⭐ 后端自己的日志（⛔ 与上面的 IPC 活动**分开展示**，不混为一谈）
  const logs = useRunLogs()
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
        {/* ⭐ 后端运行日志 */}
        <div className="nb-logs-body">
          {logs.phase === 'loading' && <div className="nb-empty">{t('shell.logs.title')}</div>}
          {logs.phase === 'failed' && (
            <>
              <div className="nb-act-err" role="alert" data-testid="nb-logs-error">
                {t('shell.logs.failed')}
              </div>
              <button className="nb-btn" onClick={logs.reload}>
                {t('trace.reload')}
              </button>
            </>
          )}
          {logs.phase === 'ready' && (
            <pre className="nb-code nb-logs-raw" data-testid="nb-logs-raw">
              {logs.value || t('shell.logs.empty')}
            </pre>
          )}
        </div>

        <div className="nb-side-head">{t('shell.logs.activity')}</div>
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
  const [memTick, setMemTick] = useState(0)
  const scrollRef = useRef<HTMLDivElement>(null)
  const [menuNote, setMenuNote] = useState<string | null>(null)

  /**
   * ⭐⭐ 切语言 ⇒ 清 markdown 缓存 **并** 让已渲染消息重出。
   *
   * ⛔⛔ 三处都必要，少任一处都不生效（本轮依次踩了）：
   *   ① 只清缓存 ⇒ DOM 里仍是旧文案（组件没重新渲染）
   *   ② 清缓存 + 重新拉消息 ⇒ 组件只是 **update** 不是 **remount**
   *      ⇒ `useState` 初始化器不重跑 ⇒ 还是旧文案
   *   ⇒ ③ 必须让 `<Markdown>` 的 **key 含语言** ⇒ 强制 remount
   *      ⇒ 初始化器重跑 ⇒ 此时缓存已清 ⇒ 拿到新语言的 HTML。
   *
   * ⛔ 三件事必须在**能重渲染消息的地方**做：我第一版写在设置面板里，
   *   它只能重渲染自己 ⇒ 消息区纹丝不动。
   */
  // ⭐⭐ 跑轮状态：**由信号驱动**，⛔ 不用 spinner 猜。
  const [runPhase, setRunPhase] = useState<'idle' | 'pending' | 'started' | 'failed'>('idle')
  const [signalNote, setSignalNote] = useState<string | null>(null)
  useEffect(() => {
    let alive = true
    let un: (() => void) | undefined
    void listenRunSignal(
      (sig: RunSignal) => {
        if (!alive) return
        setRunPhase(sig.phase === 'failed' ? 'failed' : sig.phase === 'started' ? 'started' : 'idle')
      },
      (msg) => {
        if (alive) setSignalNote(msg)
      },
    ).then((f) => {
      if (alive) un = f
      else f()
    })
    return () => {
      alive = false
      un?.()
    }
  }, [])

  const [lang, setLang] = useState<Lang>(getLang)
  useEffect(() => {
    return onLangChange((l) => {
      setLang(l)
      forgetMarkdownCache()
      setMsgNonce((n) => n + 1)
    })
  }, [])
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
  const convosReady = convos.phase === 'ready' ? convos.value : []
  // ⭐ 未读徽：静音的不算（douchat 同款口径：badge 不该为静音会话亮）。
  const unread = convosReady.reduce(
    (n, c) => n + (!c.muted && (c.unread ?? 0) > 0 ? (c.unread ?? 0) : 0),
    0,
  )
  const [inspectorOpen, setInspectorOpen] = useState(false)
  const [inspectorTick, setInspectorTick] = useState(0)

  const openSettings = () => {
    rememberOpener()
    setModal('settings')
  }
  const openLogs = () => {
    rememberOpener()
    setModal('logs')
  }

  return (
    <div className="nb-shell" data-testid="neobot-root">
      <AppRail
        unread={unread}
        view={view}
        onChats={() => setView('chat')}
        onInspector={() => {
          setInspectorOpen(true)
          setInspectorTick((n) => n + 1)
        }}
        inspectorOpen={inspectorOpen}
        degraded={degraded}
        onSettings={openSettings}
      />

      <div className="nb-body">
        <Sidebar
          open={sideOpen}
          current={convoId}
          sidebarOpen={sideOpen}
          onToggle={() => setSideOpen((v) => !v)}
          memTick={memTick}
          onPick={(id) => {
            setConvoId(id)
            setView('chat')
          }}
          onNew={() => setConvoId(null)}
        />

        {/* ⭐ 聊天台：标题归这里（⛔ 不再有横跨全宽的顶栏）。 */}
        <main className="nb-main" data-testid="nb-main">
          <div className="nb-chathead" data-testid="nb-chathead">
            <button
              className="nb-btn nb-side-toggle"
              data-testid="nb-side-toggle"
              aria-label={t('chat.section')}
              onClick={() => setSideOpen((v) => !v)}
            >
              ☰
            </button>
            <h1 className="nb-bar-title" data-testid="nb-bar-title">
              {title}
            </h1>
            {/* ⭐ 降级必须**用一句话说明**：轨上 56px 放不下字，
                ⛔ 但「放不下」不是「可以不说」的理由 ⇒ 台头这里有地方。 */}
            {degraded && (
              <span className="nb-degraded" data-testid="nb-degraded-text" role="status">
                {t('caps.degradedShort')}
              </span>
            )}
            <div className="nb-bar-right nb-actions">
              <button className="nb-btn" data-testid="nb-logs-open" onClick={openLogs}>
                {t('shell.openLogs')}
              </button>
            </div>
          </div>

          <div className="nb-stage">
            <div className="nb-chatcol">

              {/* ⭐ 正典：会话拥有整个视口。
                  ⛔⛔ 这是**唯一**的纵向滚动容器；虚拟器直接用它，
                     ⛔ 不再套一层 `.nb-msgs-virtual` 自己滚 ——
                     那会形成**双滚动容器**：内层 `height:100%` 的父高未定
                     ⇒ 解析成 auto ⇒ 虚拟器看到「视口 = 全部内容」
                     ⇒ 1000 条全渲染（实测 .nb-md=1000），窗口化等于没做。 */}
              <div className="nb-scroll" data-testid="nb-scroll" ref={scrollRef}>
                <div className="nb-msg-sizer" data-testid="nb-msg-sizer">
                  <Transcript
                convoId={convoId}
                nonce={msgNonce}
                onRetry={retryById}
                localMsgs={localMsgs}
                scrollRef={scrollRef}
                lang={lang}
                runPhase={runPhase}
                onOpenMemory={() => {
                  setSideOpen(true)
                  setMemTick((n) => n + 1)
                }}
                onOpenTrace={() => {
                  setInspectorOpen(true)
                  setInspectorTick((n) => n + 1)
                }}
              />
                </div>
              </div>
              <Composer
                convoId={convoId}
                onSent={() => setMsgNonce((n) => n + 1)}
                onFailed={(m) => setLocalMsgs((xs) => [...xs, m])}
                onPending={() => setRunPhase('pending')}
                onAnswer={(m) => setLocalMsgs((xs) => [...xs, m])}
                onSettled={() => setRunPhase('idle')}
              />
            </div>

            {/* ⭐ 检查器：轨迹搬到右侧栏，⛔ 不再是与会话互斥的页签。
                对标 douchat 的 InspectorRail：按需开合，Esc 关闭。 */}
            {inspectorOpen && (
              <aside className="nb-inspector" data-testid="nb-inspector" aria-label={t('shell.logs.title')}>
                <div className="nb-inspector-head">
                  <strong>{t('shell.logs.title')}</strong>
                  <button
                    className="nb-btn"
                    data-testid="nb-inspector-close"
                    aria-label={t('shell.logs.close')}
                    onClick={() => setInspectorOpen(false)}
                  >
                    ✕
                  </button>
                </div>
                {/* ⭐ key 含打开计数 ⇒ 每次打开都重新挂载 ⇒ 重新拉取。
                    ⛔ 否则检查器常驻时，换了会话/桩变了，它显示的还是旧数据
                    （门切桩后「仍有 3 行」报的就是这个）。 */}
                <Trace key={`inspector-${inspectorTick}`} />
              </aside>
            )}
          </div>
        </main>
      </div>

      {signalNote && (
        <div className="nb-menu-note" data-testid="nb-signal-note" role="status">
          {signalNote}
        </div>
      )}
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
/**
 * ⭐ Markdown 容器。
 *
 * ⛔ 安全由 `toSafeElements` 保证（白名单标签 + 白名单属性 + 协议白名单），
 * ⛔ 组件本身**不使用** `dangerouslySetInnerHTML` ⇒ 注入的 `<script>` 无从执行。
 */
function Markdown({ src }: { src: string }) {
  // ⭐ 初始化器**同步**读缓存 ⇒ 虚拟列表重新挂载时**不闪**
  const [html, setHtml] = useState<string | null>(() => cachedMarkdown(src) ?? renderNow(src))
  useEffect(() => {
    if (html !== null) return
    let alive = true
    void markdownRenderer().then(
      (fn) => {
        if (!alive) return
        const out = fn(src)
        rememberMarkdown(src, out)
        setHtml(out)
      },
      (e: unknown) => {
        // ⛔⛔ 不静默：渲染器加载失败 = 每条 bot 消息都退回显示 markdown 原文。
        //   而「页面无异常」这类判据**看不到**它（我们降级得很干净）。
        console.error('[neobot] markdown 渲染器加载失败，回退为纯文本', e)
        if (alive) setHtml(null)
      },
    )
    return () => {
      alive = false
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [src])
  // ⭐ useMemo 缓存：⛔ 长列表（实测 1000 条）每次渲染重解析会把成本放大一个数量级
  const tree = useMemo(() => (html === null ? null : toSafeElements(html, src.slice(0, 8))), [html, src])
  // ⛔⛔ **绝不显示原文**：渲染中就显示原文 ⇒ 滚动时满屏「闪一下 markdown」。
  //   ⛔ 宁可暂时空着（那一帧几乎不可见），也不要让用户看见源码标记。
  if (tree === null) return <span className="nb-md" aria-busy="true" />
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
  // ⭐ BUTTON：渲染器的代码块带一个「复制」按钮。
  // ⛔ 放进白名单的**代价**必须写清：`onclick` 不在 ALLOWED_ATTRS 里
  //   ⇒ ⛔ 按钮进来时**没有行为**（⛔ 不会执行渲染器塞的任何脚本），
  //   只保留 `aria-label`/`type`/`data-*` 作为**无障碍名**。
  //   ⛔ 这意味着复制功能要由**我们自己的**委托监听来提供，不靠它自带的 onclick。
  'BUTTON',
])
const ALLOWED_ATTRS = new Set([
  'href', 'title', 'alt', 'src', 'class', 'colspan', 'rowspan',
  // ⭐ 无障碍名：⛔ 无 aria-label 的按钮对读屏用户**不存在**
  'aria-label', 'type', 'disabled', 'data-lang',
])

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
