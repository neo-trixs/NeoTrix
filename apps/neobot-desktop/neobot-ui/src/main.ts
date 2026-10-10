/**
 * NeoBot 独立前端 — 三栏布局（Rail / 会话栏 / Thread / 右 peek），浅色单主题。
 * 数据面仍是 neobot 本地 IPC（SQLite），无后端依赖。
 * store 键沿 ntos_*_v1 只增不改，parse 失败回默认绝不崩。
 */
import { convertFileSrc, Channel, invoke } from "@tauri-apps/api/core";

/**
 * ⭐ 平台标记（2026-10-09）：macOS Overlay 标题栏的交通灯压住左上角。
 * ⛔ 必须在**首次绘制前**写 —— 晚一帧就会看到搜索行压在红黄绿三灯上。
 * ⛔ Windows/Linux 无交通灯 ⇒ 不加让位（加了就是纯浪费的空白）。
 */
{
  const ua = navigator.userAgent;
  const mac = /Macintosh|Mac OS X/.test(ua);
  document.documentElement.dataset.platform = mac ? "macos" : "other";
}
import { emit, listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { icon, type IconName } from "./icons";
import { geomOf, mountLatestFloat, shouldFollow, syncFloat, type FloatEl } from "./follow";
import { ntInvoke, ntInvokeStream } from "./invoke";
import { openSheet } from "./sheet";
import { avatarBg } from "./theme";
import { setState, stateForPresence, initStatusPill } from "./agentstate";
import {
  K, DEFAULT_STARTERS, STATUS_CN, load, save, esc, numOr, toast, $, thread, hero, input,
  sendBtn, shell, cache, AttRow, threadScroll,
  type TaskItem, type AuditItem, type CostActorRow, type ModelItem, type RoutineItem,
  type SkillItem, type PresenceItem, type MemberItem, type ConvoItem, type ModelSel,
  type ChatMsg, type AttInfo, type AgentMsg, type AgentTraceItem,
  type TurnLabels, type ReplyMode,
} from "./core";
import {
  sayText, mdLite, dayLabel, renderAtts, renderThread, taskNodeHtml, pushTaskNode,
  attachTaskToLast, allThreads, saveThreads, currentConvo, migrateThreads, threadOf, pushMsg, pushSys,
  agentTraceHtml, pushAgentMsg, setThreadActions,
} from "./thread";
import { turnRanEngine, turnTaskToAttach } from "./turn_task";
import {
  autogrow, restoreDraft, persistDraft, updateSendState, setRunning, allDrafts,
  renderAttChips, getPendingAtts, clearPendingAtts, initComposer,
} from "./composer";
import { openPalette, closePalette, paletteOpen, setPaletteActions } from "./palette";
import "./palette.css";
import { diffLines, type DiffResult } from "./diff";

// ─── 类型 ───



// ─── 极简图标注入（data-icon 占位 → 线条 SVG；badge 保留） ───
function paintIcons(): void {
  document.querySelectorAll<HTMLElement>("[data-icon]").forEach((el) => {
    // 用 IconName 而不是 `as` 手写 union —— 原来那份 union 里没有 "search",
    // 于是新加的 data-icon="search" 被 cast 静默放过: 拼错名字要到运行时
    // `icon()` 返回空才看得见。IconName 从 registry 派生, 拼错直接 tsc 红。
    const name = el.dataset["icon"] as IconName;
    el.innerHTML = icon(name, 22);
  });

  sendBtn.innerHTML = icon("arrow-up", 18);
  sendBtn.setAttribute("aria-label", "发送");
}

/**
 * 从工具 output 里解出「改前/改后」，并算出 diff。
 *
 * 2026-09-29 接通。后端 `execute_edit` 现在按
 * `edited N occurrence\n<<<BEFORE\n…\n>>>AFTER\n…` 输出（见 `nt_agent.rs`）。
 * 解析失败一律返回 null，调用方回退到原始输出 —— **不让渲染层的解析失败
 * 吞掉工具结果**。
 */
function editToolDiff(tool: string, output: string): DiffResult | null {
  if (!/edit_file|write_file|create_file/.test(tool)) return null;
  const m = /^edited .*?\n<<<BEFORE\n([\s\S]*?)\n>>>AFTER\n([\s\S]*)$/.exec(output);
  if (!m) return null;
  try {
    return diffLines(m[1], m[2]);
  } catch {
    return null;
  }
}

/**
 * diff → HTML。
 *
 * 用 `DiffLine.spans`（行内字符级配对）而不是整行着色 —— 这是 `diff.ts` 特意
 * 算出来的东西，不用就白费：它把「这一行里哪几个字被改了」标出来，比整行染色
 * 信息量大得多（openmuse 的 `thread-artifacts.tsx` 也是这个思路）。
 *
 * 渲染顺序照 `highlight.ts` 头注的**头号不变式**：先转义，再切 token。
 * 反了就是 XSS —— 模型生成的 diff 里可能带 `<script>`。
 */
function diffHtml(d: DiffResult): string {
  if (d.hunks.length === 0) return `<span class="step-note">无文本改动</span>`;
  const rows = d.hunks
    .flatMap((h) => h.lines)
    .map((l) => {
      const cls = l.op === "add" ? "d-add" : l.op === "del" ? "d-del" : "d-ctx";
      const sig = l.op === "add" ? "+" : l.op === "del" ? "-" : " ";
      const no = l.op === "del" ? l.oldNo : l.newNo;
      let text: string;
      if (l.spans && l.spans.length) {
        // 行内配对: 改动的字符单独着色, 其余保持普通
        text = l.spans
          .map((sp) => `<span class="ds-${sp.kind}">${esc(sp.text)}</span>`)
          .join("");
      } else {
        text = esc(l.text);
      }
      return `<div class="dl ${cls}">`
        + `<span class="dl-no">${no ?? ""}</span>`
        + `<span class="dl-sig">${sig}</span>`
        + `<span class="dl-tx">${text}</span></div>`;
    })
    .join("");
  const stat = `<span class="d-stat">+${d.added} −${d.removed}</span>`;
  // 降级/截断必须如实显示（DiffResult.truncated 的注释就这么写的）
  const note = d.truncated ? `<span class="d-note" title="${esc(d.note)}">已降级</span>` : "";
  return `<div class="diffbox">`
    + `<div class="d-head">${stat}${note}</div>${rows}</div>`;
}

// ─── 新建：+ 空对话直发（发送时建归属）；群聊键进群组弹窗 ───
/* 2026-10-10 删顶栏三按钮（lorca 侧栏头只有搜索）：新群组/标已读走面板；新对话转面板动作 newCompose。 */
/**
 * ⭐ 全部标已读（douchat/lorca 范式）。
 * ⛔ 按钮只在**有未读时**出现 —— 没未读摆个 disabled 在那是占位，
 *    用户会点一下发现没反应，然后认为按钮坏了。
 * ⛔ 逐个调 mark_read（没有批量命令）—— 失败的行跳过继续，
 *   最后 toast 报"X 条已读，Y 条失败"（⛔ 不报就是静默丢）。
 */
async function markAllRead(): Promise<void> {
  const targets = cache.convos.filter((c) => !c.muted && c.unread > 0);
  if (targets.length === 0) return;
  let ok = 0, fail = 0;
  for (const c of targets) {
    try {
      await ntInvoke("neobot_convo_mark_read", { id: c.id });
      ok++;
    } catch { fail++; }
  }
  if (fail > 0) toast(`${ok} 条已读，${fail} 条失败`, "err");
  await refreshAll();
}
/** 新对话（空作曲；顶栏 + 退役后面板动作与 ⌘N 共用；⛔ 清选中必连带清 thread）。 */
export function newCompose(): void {
  save(K.selConvo, "");
  input.value = "";
  persistDraft(); autogrow(); updateSendState();
  renderThread();
  renderPanes();
  input.focus();
}
/* 2026-10-10 pendingAtts 搬 composer.ts（作曲单元所有；onSend 经 get/clearPendingAtts 用）。 */

// ─── 头像 / toast ───
// avatarBg 来自 theme.ts（主题单一源，此处无本地定义）。
function avatarHtml(name: string, size: number, presence?: string): string {
  const initial = (name.trim().charAt(0) || "?").toUpperCase();
  const dot = presence ? `<span class="dot" style="background:${presence === "active" ? "var(--avail)" : presence === "idle" ? "var(--working)" : "var(--resting)"}"></span>` : "";
  return `<div class="avatar" style="width:${size}px;height:${size}px;font-size:${Math.round(size * 0.38)}px;background:${avatarBg(name)}">${esc(initial)}${dot}</div>`;
}
/**
 * 会话/成员头像。**静态身份标记**，不是活球。
 *
 * 2026-09-29 替掉原来的「情绪球」：那玩意儿有眼、会眨、眼球跟随鼠标，却没
 * 承诺任何形态 —— 抽象色块 + 眼睛在长时间使用的工具里既诡异又持续抢注意力。
 * openmuse 的做法（`assets/demos/2026-09-16`）是一只**静态水豚插画**：身份感
 * 来自形象本身，状态感来自旁边一个小圆点，不来自脸。
 *
 * `state` 参数保留给调用方（现在由 CSS 类驱动交互态，不再驱动表情）。
 */
  /**
   * 列表头像：一枚**首字母**（原先这里盖着水母，水母撤下后自动显露）。
   *
   * 曾经还输出 `data-marksize` / `data-markname` / `data-ballst` 三个属性 ——
   * 它们只被 `hydrateBalls` → `renderMark` 读；形象撤下后**写了没人读**，是死标记。
   * 连 `size` 参数一起删：唯一用它的就是那个死属性。`data-presence` 要留 ——
   * `paintPresence` 靠它挂在线状态点。
   */
  function ballAvatar(name: string, presence?: string, state = ""): string {
    const initial = esc(name.trim().charAt(0) || "?");
    const st = presence ? stateForPresence(presence) : "idle";
    return `<div class="avatar ballmount${state ? " " + state : ""}" data-ballst="${st}" data-presence="${esc(presence ?? "")}">`
      + `<span class="avatar-fallback" aria-hidden="true">${initial}</span>`
      + `</div>`;
  }

/**
 * 给列表头像挂**在线状态点**。
 *
 * 原名 `hydrateBalls`，唯一职责是把水母画进 `.ballmount`；但它同时还挂状态点，
 * 而状态点**与水母无关**。所以撤下水母时不能整段删 —— 整段删会静默丢掉会话列表的
 * 在线指示（那是个看不出错、只是「不亮」的功能回退）。
 *
 * 头像底下的首字母由 `ballAvatar` 内联（`.avatar-fallback`），水母在时会被盖住，
 * 撤下后自动显露 —— 不需要额外兜底逻辑。
 */
function paintPresence(root: ParentNode = document): void {
  root.querySelectorAll<HTMLElement>(".ballmount").forEach((el) => {
    if (el.querySelector(".dot")) return;              // 已挂过，别叠
    const presence = el.dataset["presence"] ?? "";
    if (!presence) return;
    const dot = document.createElement("span");
    dot.className = "dot";
    dot.style.background = presence === "active" ? "var(--avail)"
      : presence === "idle" ? "var(--skype-deep)" : "var(--ink-500)";
    el.appendChild(dot);
  });
}
/** 轻 markdown（顺序：转义 → 代码块占位 → 行内码 → 粗体 → 换行）。 */
/** 线程任务节点卡（画板任务信息统一整合进对话流；数据取实时 cache）。 */
async function onTaskNodeAct(act: string, taskId: string): Promise<void> {
  const me = load<string>(K.me, "neo");
  const t = cache.tasks.find((t) => t.id === taskId);
  try {
    if (act === "claim") {
      if (!t) return;
      if (t.claimed_by) await ntInvoke("neobot_task_release", { taskId, actorId: me });
      else await ntInvoke("neobot_task_claim", { taskId, actorId: me });
      pushSys(t.claimed_by ? `${me} 释放了「${t.title}」` : `${me} 认领了「${t.title}」`);
    } else if (act === "cancel") {
      await ntInvoke("neobot_task_cancel", { taskId });
      pushSys(`取消了「${t?.title ?? ""}」`);
    } else if (act === "retry") {
      await ntInvoke("neobot_task_retry", { taskId });
      pushSys(`重跑「${t?.title ?? ""}」`);
    }
    toast("已更新");
  } catch (e) { toast(String(e).slice(0, 90), "err"); }
  /**
 * ⭐ 侧栏节对账（万物皆插件的第一步落地）。
 *
 * HTML 里是首屏骨架（四个 `data-plugin-section` 区），
 * 这里按 `SIDEBAR_SECTIONS` 清单对账：
 * - 清单里 `enabled:false` 的节 → 整个区 hidden
 * - HTML 里有、清单里没有的节 → console 告警（⛔ 野生的区，不许存在）
 * - 清单里有、HTML 里没有的节 → console 告警（⛔ 声明了没地方渲染）
 *
 * ⛔ 禁用是**整区**隐藏，不是把里面按钮逐个藏 —— 后者会漏。
 */
function reconcileSidebarSections(): void {
  import("./plugins.ts").then(({ SIDEBAR_SECTIONS }) => {
    const seen = new Set<string>();
    document.querySelectorAll<HTMLElement>("[data-plugin-section]").forEach((el) => {
      const key = el.dataset["pluginSection"] ?? "";
      seen.add(key);
      const decl = SIDEBAR_SECTIONS.find((d) => d.section === key);
      if (!decl) {
        console.warn(`[plugins] 野生侧栏节 "${key}"：HTML 有，清单无 —— 请补到 plugins.ts`);
        return;
      }
      el.toggleAttribute("hidden", !decl.enabled);
    });
    for (const d of SIDEBAR_SECTIONS) {
      if (!seen.has(d.section)) {
        console.warn(`[plugins] 侧栏节 "${d.section}" 清单有，HTML 无 —— 渲染无处可去`);
      }
    }
  }).catch(() => {});
}
void reconcileSidebarSections();
void refreshAll();
}
/** 消息悬停动作（仅改本地转录，不重跑任务）。 */
async function onMsgAct(convo: string, act: string, idx: number): Promise<void> {
  const msgs = threadOf(convo);
  const m = msgs[idx];
  if (!m || m.role === "sys") return;
  if (act === "copy") {
    // agent 消息正文与转录 text 同值，优先取结构化 output（证据行未抽取前的原文）。
    const body = m.agent?.output ?? m.text;
    try { await navigator.clipboard.writeText(body); toast("已复制"); }
    catch { toast("复制失败", "err"); }
  } else if (act === "quote") {
    // 引用：原文进作曲区（> 引用块），光标就绪。
    const src = (m.text || "").trim().split("\n").slice(0, 6).join("\n");
    input.value = (input.value ? input.value.replace(/\s+$/, "") + "\n" : "") + `> ${src.replace(/\n/g, "\n> ")}\n`;
    persistDraft(); autogrow(); updateSendState();
    input.focus();
    toast("已引用到输入框");
  } else if (act === "del") {
    askConfirm("删除这条本地消息？（任务不受影响）", () => {
      const all = allThreads();
      const cur = all[convo] ?? [];
      cur.splice(idx, 1);
      all[convo] = cur;
      saveThreads(all);
      renderThread();
      toast("已删除");
    });
  } else if (act === "rerun" && m.role === "assistant") {
    // 重跑语义：删掉本轮旧答，用其上一条用户原文再跑一轮，不双推用户消息。
    let qi = idx - 1;
    while (qi >= 0 && msgs[qi].role !== "user") qi--;
    const q = qi >= 0 ? msgs[qi].text : "";
    if (!q.trim()) { toast("找不到上一条用户消息", "err"); return; }
    if (shell.running) { toast("本轮还没跑完", "err"); return; }
    const all = allThreads();
    const cur = all[convo] ?? [];
    cur.splice(idx, 1);
    all[convo] = cur;
    saveThreads(all);
    renderThread();
    const me = load<string>(K.me, "neo");
    await runStreamTurn(convo, q.slice(0, 24), q, me, modelSel());
  } else if (act === "rerun" && m.role === "user") {
    // 用户消息重跑：复用同一 run 通道（`runStreamTurn` → `neobot_run_stream`），
    // 不双推用户消息（本行已在流内），直接以本条原文再跑一轮。
    const q = m.text;
    if (!q.trim()) { toast("空消息无法重跑", "err"); return; }
    if (shell.running) { toast("本轮还没跑完", "err"); return; }
    const me = load<string>(K.me, "neo");
    await runStreamTurn(convo, q.trim().slice(0, 24) || "重跑", q, me, modelSel());
  } else if (act === "edit" && m.role === "user") {    // ⭐ 2026-10-10 .bubble→.say（09-29 删泡后旧选择器永空，编辑是死的；修好顺带随菜单复活）。
    const row = thread.querySelector(`[data-mi="${idx}"] .say`);
    if (!row || row.querySelector("textarea")) return;
    const orig = m.text;
    row.innerHTML = `<textarea rows="3">${esc(orig)}</textarea><div style="display:flex;gap:6px;justify-content:flex-end;margin-top:6px"><button class="chip-btn" data-e="save">保存</button><button class="chip-btn" data-e="cancel">取消</button></div>`;
    const ta = row.querySelector("textarea");
    (ta as HTMLTextAreaElement | null)?.focus();
    row.querySelector('[data-e="save"]')?.addEventListener("click", () => {
      const v = ((ta as HTMLTextAreaElement | null)?.value ?? "").trim();
      if (!v) return;
      const all = allThreads();
      const cur = all[convo] ?? [];
      if (cur[idx]) { cur[idx].text = v; all[convo] = cur; saveThreads(all); }
      renderThread();
      toast("已修改（仅本地转录）");
    });
    row.querySelector('[data-e="cancel"]')?.addEventListener("click", () => renderThread());
  }
}
// ─── 按会话线程（IM 语义：一切转录按会话存；旧全局转录迁入 general） ───
/** 发送前确保会话：有选中即用；否则建一个新个人对话。
 *
 * ⭐ 2026-10-10 改：原来调 `neobot_convo_ensure_default`（取默认个人对话），
 *   ⛔ 但当前后端**没有这个命令** ⇒ 首条消息永远发不出去（只剩一个报错 toast）。
 *   ⇒ 改走 `neobot_convo_group`（存在 ✅）建空标题会话，发送成功后再由
 *   `neobot_convo_rename` 改名（若后端届时有；没有也不影响发送）。
 * ⛔ 不在前端维护「默认会话」概念 —— 那是后端的职责，前端只管「有个会话」。 */
async function ensureSendConvo(): Promise<string> {
  const cur = currentConvo();
  if (cur) return cur;
  const id = await ntInvoke<string>("neobot_convo_group", { title: "新对话", members: [] });
  save(K.selConvo, id);
  await refreshAll();
  return id;
}
/** 过程系统行（任务事件入流：认领/可见/取消/重跑/重命名/删除/接管）。 */

/* 2026-10-10 作曲输入单元搬 composer.ts（autogrow/drafts/persist；selectConvo 留 main）。 */
/** 切会话统一入口：存旧（input 事件已实时存）、标已读、取新草稿、渲染。 */
function selectConvo(id: string): void {
  save(K.selConvo, id);
  if (id) void ntInvoke("neobot_convo_mark_read", { id }).catch(() => {});
  // ⭐ 切会话重置暂态（douchat InspectorRail 启发式）：
  //   ⛔ 悬空的 sheet/confirm 绑定的是**旧会话**的上下文 ——
  //   留着它，用户在 B 会话点确认，改的是 A 会话。必须关。
  //   ⛔ 但搜索词**保留**（它是全局过滤器，不是会话暂态）。
  closeAllSheets();
  restoreDraft();
  renderThread();
  renderPanes();
  updateSendState(); // ⭐ 切会话刷新占位（动态占位依赖 currentConvo，不调就不换）。
}

/** 关掉所有悬空浮层（sheet/confirm/menu）。切会话时调。 */
function closeAllSheets(): void {
  for (const sel of [".sheet.open", ".confirm:not(.hidden)", ".ctxmenu:not(.hidden)"]) {
    document.querySelectorAll<HTMLElement>(sel).forEach((el) => {
      el.classList.add("hidden");
      el.classList.remove("open");
    });
  }
}
/* 2026-10-10 发送态/监听搬 composer.ts（updateSendState/setRunning/keys；initComposer 接线）。 */

/* 2026-10-10 附件搬 composer.ts（onAttach/renderAttChips）。 */

// ─── 模型切换器（池子聚合；无回显选项——回显仅后端保底，前端不暴露） ───
function modelSel(): ModelSel | null { return load<ModelSel | null>(K.model, null); }
function updateModelBtn(): void {
  // 默认模型：neotrix 晶体核心；从未选过或选过回显（存 null）一律跟晶体（回显不进切换器）。
  let sel = modelSel();
  if (!sel) {
    sel = { provider: "neotrix", model: "neotrix-crystal" };
    save(K.model, sel);
  }
  $("btn-model").textContent = sel.model;
  $("btn-model").title = `${sel.provider} / ${sel.model}（点击切换）`;
}
/** 晶体面板（配对且在线时只暴露一个晶体模型；返回 true 表示已处理）。 */
async function paintCrystalPanel(
  panel: HTMLElement,
  sel: ModelSel | null,
): Promise<boolean> {
  let core: { paired: boolean; online: boolean; model: string; detail: string };
  try {
    core = await ntInvoke("neobot_core_status") as { paired: boolean; online: boolean; model: string; detail: string };
  } catch {
    return false;
  }
  if (!core.paired || !core.online) return false;
  const model = core.model;
  const onCrystal = sel !== null && sel.provider === "neotrix" && sel.model === model;
  panel.innerHTML =
    '<button class="mrow' + (onCrystal ? " on" : "") + '" data-mpick="neotrix" data-mid="' + esc(model) + '">'
    + '<span class="mid">' + esc(model) + "</span>"
    + '<span class="mown">neotrix crystal</span></button>';
  // 第三方池子模型（配对后也不隐藏；现拉一次，不依赖 cache 时机）。
  try {
    const pool = await ntInvoke<ModelItem[]>("neobot_models") as ModelItem[];
    const seen = new Set<string>();
    let phtml = "";
    for (const m of pool) {
      const key = m.source + "/" + m.id;
      if (seen.has(key)) continue;
      seen.add(key);
      const on = sel?.provider === m.source && sel?.model === m.id;
      phtml += `<button class="mrow${on ? " on" : ""}" data-mpick="${esc(m.source)}" data-mid="${esc(m.id)}"><span class="mid">${esc(m.id)}</span><span class="mown">${esc(m.source)} · ${esc(m.owner)}</span></button>`;
    }
    if (phtml) panel.innerHTML += `<div class="mp-group">第三方池子</div>` + phtml;
  } catch { /* 池子拉失败不挡晶体行 */ }
  panel.classList.remove("hidden");
  panel.querySelectorAll<HTMLButtonElement>("[data-mpick]").forEach((b) => {
    b.onclick = () => {
      const p = b.dataset["mpick"] ?? "";
      if (p === "neotrix") save(K.model, { provider: "neotrix", model });
      else save(K.model, { provider: p, model: b.dataset["mid"] ?? "" });
      panel.classList.add("hidden");
      updateModelBtn();
      toast(p === "neotrix" ? "crystal" : `已切 ${p}/${b.dataset["mid"]}`);
    };
  });
  return true;
}
$("btn-model").addEventListener("click", async () => {
  const panel = $("modelpanel");
  if (!panel.classList.contains("hidden")) { panel.classList.add("hidden"); return; }
  const sel = modelSel();
  // 晶体模式：只暴露一个 neotrix 晶体模型（池选型下沉到 neotrix 内部自主）。
  // 未配对时回落旧面板（池子 + 免费发现 + 配对入口）。
  if (await paintCrystalPanel(panel, sel)) return;
  const byProv = new Map<string, ModelItem[]>();
  for (const m of cache.models) {
    const list = byProv.get(m.source) ?? [];
    list.push(m);
    byProv.set(m.source, list);
  }
  let html = "";
  for (const [prov, models] of byProv) {
    html += `<div class="mp-group">${esc(prov)}</div>`;
    for (const m of models.slice(0, 12)) {
      const on = sel?.provider === prov && sel?.model === m.id;
      html += `<button class="mrow${on ? " on" : ""}" data-mpick="${esc(prov)}" data-mid="${esc(m.id)}"><span class="mid">${esc(m.id)}</span><span class="mown">${esc(m.owner)}</span></button>`;
    }
  }
  if (cache.models.length === 0) html += `<div class="empty-note">池子为空 — 下方免费发现可一键嵌入灵魂</div>`;
  panel.innerHTML = html;
  panel.classList.remove("hidden");
  panel.querySelectorAll<HTMLButtonElement>("[data-mpick]").forEach((b) => {
    b.onclick = () => {
      const p = b.dataset["mpick"] ?? "";
      save(K.model, { provider: p, model: b.dataset["mid"] ?? "" });
      panel.classList.add("hidden");
      updateModelBtn();
      toast(`已切 ${p}/${b.dataset["mid"]}`);
    };
  });
  // 免费发现（异步追加；缺 key 只展示、点则指路，配对成功即选中灵魂模型）。
  void (async () => {
    try {
      const free = await ntInvoke<Array<{ model_id: string; display: string; provider: string; key_env: string; key_ok: boolean; via: string }>>("neobot_core_free");
      if (panel.classList.contains("hidden") || free.length === 0) return;
      let fhtml = `<div class="mp-group">免费发现（配对即嵌入灵魂）</div>`;
      for (const f of free.slice(0, 15)) {
        const tag = f.via === "cli" ? "免key" : f.key_ok ? "key✓" : "缺 " + f.key_env;
        fhtml += `<button class="mrow" data-fpair="${esc(f.model_id)}"><span class="mid">${esc(f.model_id)}</span><span class="mown">${esc(f.provider)} · ${esc(tag)}</span></button>`;
      }
      panel.insertAdjacentHTML("beforeend", fhtml);
      panel.querySelectorAll<HTMLButtonElement>("[data-fpair]").forEach((b) => {
        b.onclick = () => {
          const mid = b.dataset["fpair"] ?? "";
          void (async () => {
            try {
              const msg = await ntInvoke<string>("neobot_core_pair_free", { modelId: mid });
              save(K.model, { provider: "neotrix", model: mid });
              panel.classList.add("hidden");
              updateModelBtn();
              toast(msg);
              void refreshAll();
            } catch (e) { toast(`配对失败：${String(e).slice(0, 90)}`, "err"); }
          })();
        };
      });
    } catch { /* 发现失败不挡面板 */ }
  })();
});
document.addEventListener("click", (e) => {
  const panel = $("modelpanel");
  if (!panel.classList.contains("hidden") && !(e.target as HTMLElement).closest?.("#modelpanel,#btn-model")) {
    panel.classList.add("hidden");
  }
});

// ─── Agent 运行最小 UI（⚡ 键在模型切换旁；当前输入为 goal，context 传空；不动发送流程） ───
// 2026-09-29 随 `onAgentRun` 一起删 `AgentRunResult` 接口 + `labelsFromAgent()`：
// 两者都只服务于那条死路径。**活的口径是 `RunResult` + `asRunResult()`**
// （由 `runStream` 消费）—— 两套结构并存时，改标签逻辑很容易改错那套死的。
/** 跑轮返回归一（对象新口径 / 字符串旧口径；失败回状态文本无标签）。 */
interface RunResult { status: string; labels?: TurnLabels; task_id?: string; cancelled?: boolean; }
/** 跑轮返回归一（对象新口径 / 字符串旧口径；失败回状态文本无标签）。 */
function asRunResult(v: unknown, fb: string): RunResult {
  if (typeof v === "string") return { status: v };
  if (v && typeof v === "object") {
    const o = v as { status?: unknown; labels?: unknown; task_id?: unknown; cancelled?: unknown };
    const status = typeof o.status === "string" && o.status ? o.status : fb;
    const labels = isLabels(o.labels) ? o.labels : undefined;
    // task_id 只有「非空串」才算数（空串 = 后端没认出本轮任务，如实当缺失）。
    const taskId = typeof o.task_id === "string" && o.task_id.trim() ? o.task_id.trim() : undefined;
    const cancelled = o.cancelled === true;
    return { status, labels, task_id: taskId, cancelled };
  }
  return { status: fb };
}
function isLabels(v: unknown): v is TurnLabels {
  if (!v || typeof v !== "object") return false;
  const o = v as Record<string, unknown>;
  return typeof o["model"] === "string" && typeof o["mode"] === "string" && Array.isArray(o["tools"]) && !!o["usage"];
}
// 2026-09-29 随 `onAgentRun` 一起删：它只被那个死函数读写。
// 真正发消息的并发控制在 `runStream` 里（`shell.running`）。
// ─── 已删：`onAgentRun`（2026-09-29）────────────────────────────────
//
// 这是**第二条** agent 直跑路径，与 `onSend` → `runStream` 并存。判它死的依据：
//   ① `onAgentRun` 全文只出现 1 次（仅定义），无任何调用方；
//   ② 它操作的 `btn-agent` 按钮在 HTML 里已不存在（`getElementById` 恒 null，
//      那两处 `btn?.` 守卫让这件事一直静默）；
//   ③ 它是 `pushAgentMsg` 的**唯一**调用方 —— 删掉它，该函数在 main.ts 里
//      归零（thread.ts 里的定义另有使用者，不是死代码）。
//
// 真正的发送路径是 `onSend` → `runStream`（流式，带步数/耗时/取消）。
// 留着这条死路径的代价：它让人以为「agent 有两种跑法」，改流式逻辑时会去
// 改一个永远不执行的分支。

// ─── 对话 URL 闭环已移除（2026-09-29）───────────────────────────────
// 原先聊天里发 URL 会"上板"并走登录验证（boardLoginUrl → onDialogUrl →
// onDialogUrlVerify → 写看板）。本源看板随工作台一并删除后，这条链没有落点，
// 故整条移除：URL 退回普通消息，由 agent 按普通文本处理。
async function onSend(): Promise<void> {
  // 停止键：真的去翻那一轮的 `StopToken`（此前只置 `shell.stopRequested` 让渲染
  // 跳过增量 —— 那一轮其实照跑照烧，见 `requestStop` 的注释）。
  if (shell.running) { void requestStop(); return; }
  const text = input.value.trim();
  const atts = getPendingAtts();
  if (!text && atts.length === 0) return;
  // ── runLock（精确对齐 openmuse chat.tsx:352 的 runLock 条件）────────
  // 这条不是照抄：NeoBot 有一个**真实**的双发洞。onSend 是 async，而
  // `setRunning(true)` 在第 ~680 行，**第一个 await 在它之前几十行**
  // （`ensureSendConvo()`）。于是「点两下」的第二下会在这段 await 间隙里
  // 通过 `if (shell.running)` 判据（此时还是 false）→ 跑出两个 turn。
  //
  // openmuse 靠 runLock 挡住，NeoBot 原来没挡。锁必须**同步**取，
  // 放在任何 await 之前 —— 放晚了等于没放。
  if (sending) return;
  sending = true;
  try {
    await doSend(text, atts);
  } finally {
    sending = false;
  }
}

async function doSend(text: string, atts: AttInfo[]): Promise<void> {
  // 空对话直接发，发送时建归属（默认个人对话）。
  let convo: string;
  try {
    convo = await ensureSendConvo();
  } catch (e) { toast(`建会话失败：${String(e).slice(0, 60)}`, "err"); return; }
  const title = (text || atts[0]?.name || "附件").slice(0, 24);
  const me = load<string>(K.me, "neo");
  const sel = modelSel();
  const engineText = atts.length > 0 && text
    ? `${text}\n[附件：${atts.map((a) => a.name).join("、")}]`
    : text || `[附件：${atts.map((a) => a.name).join("、")}]`;
  pushMsg(convo, "user", text || `(附件 ${atts.length} 个)`, atts);
  input.value = ""; clearPendingAtts(); renderAttChips(); persistDraft();
  { const all = allDrafts(); delete all[""]; save(K.drafts, all); }
  autogrow();
  // 对话 URL 闭环（网页任务最优解）：帖 URL 即上板 + 后端自动解析。
  // 有意图/裸 URL → 转 agent 流（免双跑）；纯提及 → 静默上板后走正常发送。
  // (原 onDialogUrl 分流已随本源看板删除: URL 退回普通消息)
  await runStreamTurn(convo, title, engineText, me, sel);
}

/** 队内会话（group）才展示过程件（任务卡/耗时行）；个人 DM 只留最终答案 + 引用下标。 */
function isTeamConvo(convo: string): boolean {
  return cache.convos.some((c) => c.id === convo && c.kind === "group");
}

/**
 * 跑轮**起点**的任务 id 快照（一次便宜读）。
 *
 * 存在的理由：`neobot_tasks` 只给全局最近 50 条、且载荷里**没有** `created_at`
 * （`nt_cmd_tasks.rs:10` / `neobotTaskItem` 字段表），后端也没把本轮任务的
 * id 回给前端（`NeobotRunResult` 只有 status + labels，`nt_commands.rs:221`）。
 * 故「本轮新建了谁」只能靠**跑轮前后 id 集合之差**来认 —— 认不出就不挂卡。
 * 读失败记 null（fail-closed），绝不把「读不到」当成「没有任务」。
 */
async function snapshotTaskIds(): Promise<Set<string> | null> {
  try {
    return new Set((await ntInvoke<TaskItem[]>("neobot_tasks")).map((t) => t.id));
  } catch {
    return null;
  }
}

/**
 * 停止请求的状态机。
 *
 * `none` → `requested`（已乐观收起流式，cancel 在飞）→ 落到**两个终态之一**：
 * `accepted`（后端说令牌已翻）或 `failed`（后端说「没有可停的轮次」）。
 *
 * 为什么必须有两个终态而不能只有一个「已停」：**「以为停了其实没停」就是
 * 假回执**。用户会以为模型不听话了，而它还在烧 token —— 这比明说「停不了」
 * 坏得多。所以取消失败必须**可见**（进对话流，见 `requestStop`）。
 */
type StopState = "none" | "requested" | "accepted" | "failed";

/** 正在跑的那一轮（前端侧的账，与后端那张令牌登记表对同一件事）。 */
interface ActiveRun {
  /** 本轮所属会话 —— 取消请求的键（后端登记表按 `convo_id` 索引）。 */
  readonly convo: string;
  stop: StopState;
  /**
   * 那次 cancel 的 promise。**收尾前必须 await 它**：停止请求完全可能**晚于**
   * 跑轮返回（IPC 各自独立），不等就收尾等于「在一个还没到的取消结果之前
   * 先宣布结局」—— 那正是本文件要根除的假回执。
   */
  stopPromise: Promise<void> | null;
  /** 跑轮还在飞吗？取消失败时据此决定要不要把运行态还回去。 */
  inFlight: boolean;
  /** 回滚用：把流式气泡重新画出来（取消失败 ⇒ 「收起」是错的）。 */
  resume: (() => void) | null;
}

let activeRun: ActiveRun | null = null;

/**
 * 读这一轮的停止状态。
 *
 * 为什么要绕一道函数：TS 会把 `run.stop = "none"` 之后的 `run.stop` 窄化成
 * 字面量 `"none"`，于是「在途的 cancel 回调有没有已经把它改成 accepted」这条
 * 真问题被编译器判成不可能（TS2367）。它**确实**可能 —— 那次赋值发生在另一
 * 个执行流（await 之后的 IPC 回调）里。走函数读一次就拿回了联合类型。
 */
function stopOf(run: ActiveRun): StopState {
  return run.stop;
}

/**
 * 调停止键的后端命令。
 *
 * 曾为绕过文件所有权在这里就地声明一份参数形状（裸 `invoke`）——那是**临时的旁路**，
 * 现已并入 `invoke.ts` 的类型表，键名由**类型表 + `nt_ipc_keys.py` 两道**守。
 * 留一份旁路等于给类型安全开一个只属于这个命令的口子，所以并掉了。
 */
async function invokeRunCancel(convoId: string): Promise<unknown> {
  return ntInvoke("neobot_run_cancel", { convoId });
}

/** 停止键：**真的**去停那一轮。 */
async function requestStop(): Promise<void> {
  const run = activeRun;
  if (!run) {
    // 不可达（`shell.running` 与 `activeRun` 同生共死），但真发生了也不能
    // 留一个「以为停了」的界面给用户。
    setRunning(false);
    persistDraft();
    toast("没有正在跑的轮次可停", "err");
    return;
  }
  if (run.stop !== "none") return;
  // ① 乐观收起流式（保持即时手感）。**这是猜测，不是事实** —— 所以结果必须
  //    如实回填：② 失败就撤销它，③ 收尾时以跑轮的真实终态为准。
  shell.stopRequested = true;
  run.stop = "requested";
  setRunning(false);
  persistDraft();
  const convo = run.convo;
  run.stopPromise = (async () => {
    try {
      await invokeRunCancel(convo);
      run.stop = "accepted";
      setState("idle");
      // ⭐ P1-1：停止回执必须写「可能还在跑」。
      //   ⛔ 后端 `signal_run_cancel` 只是**递了取消令牌**，不是"停住了" ——
      //   写"已停止"就是撒谎。用户要的是诚实，不是安心。
      pushSys("停止信号已发出，这一轮可能已部分执行且可能还在跑。", run.convo);
    } catch (e) {
      run.stop = "failed";
      const why = String(e).replace(/^Error:\s*/, "").trim().slice(0, 160) || "后端没有给出原因";
      // ② 取消失败 = 「停掉了」不是事实 ⇒ 撤销乐观状态。
      //    这一轮要么还在跑、要么已经跑完（结果正在路上），两种都不该继续
      //    装作「已经停了」：还在跑就把运行态与流式气泡**还回去**。
      if (run.inFlight) {
        shell.stopRequested = false;
        setRunning(true);
        run.resume?.();
      }
      // ③ 可见反馈：进对话流（`toast` 会消失，而这一行会留在记录里）。
      // 显式带 convo：失败提示属于**那一轮所在的会话**，而用户此刻可能已经
      // 切到别的会话去了（`pushSys` 不带参数就落到当前会话）。
      pushSys(`停止失败，这一轮没有停住：${why}`, run.convo);
      toast("停止失败", "err");
    }
  })();
}

/** 流式跑轮（onSend 与消息重跑共用；调用方负责已 push 用户消息，免双推）。 */
async function runStreamTurn(convo: string, title: string, engineText: string, me: string, sel: ModelSel | null): Promise<void> {
  setRunning(true); shell.stopRequested = false;
  setState("think");
  // 流式气泡：增量文本 + 工具步骤实时入流（工作流进对话流）。
  type StreamEv =
    | { kind: "delta"; text: string }
    | { kind: "step"; tool: string; ok: boolean; output: string }
    | { kind: "done"; status: string };
  let streamRaw = "";
  // 工具步骤序号: 折叠开关的 key。同名工具会连着出现多次, 用工具名当 key 会撞。
  let stepSeq = 0;
  const live = document.createElement("div");
  live.className = "msg bot streaming-live";
  live.innerHTML = `<div class="say"><span class="stream-text"></span><div class="stream-steps"></div><div class="stream-meta muted"></div></div>`;
  thread.appendChild(live);
  followTail();
  // Codex 式时间线：耗时 + 步数 + 当前工具（一眼知卡在哪）。
  const t0 = Date.now();
  let stepCount = 0;
  let lastTool = "思考";
  const elapsed = () => ((Date.now() - t0) / 1000).toFixed(0) + "s";
  const paintMeta = () => {
    const el = live.querySelector(".stream-meta");
    if (el) el.textContent = `工作中 · ${elapsed()} · ${stepCount}步 · ${lastTool}`;
  };
  const paintStream = () => {
    const el = live.querySelector(".stream-text");
    if (el) el.innerHTML = `${esc(streamRaw)}<span class="caret">▍</span>`;
    paintMeta();
    followTail();
  };
  const channel = new Channel<StreamEv>();
  channel.onmessage = (ev) => {
    // 停止请求在飞：**画**停掉，但**收**不停。
    // 为什么还收：取消可能失败（那一轮其实还在跑或已经跑完），那时要把界面
    // 还原成「还在跑」。若这期间把增量丢了，还原出来的就是一份**缺页**的
    // 回复 —— 那比不还原更糟（用户看到的是模型没说完，而不是「我按了停」）。
    // 这期间**不做**的：画 step 行、跳转侧边栏（用户已经喊停了，别再替他做动作）。
    if (shell.stopRequested) {
      if (ev.kind === "delta") streamRaw += ev.text;
      else if (ev.kind === "step") { stepCount++; lastTool = ev.tool; }
      return;
    }
    if (ev.kind === "delta") {
      // ⭐ 首 token 计时落点（起点在 runStreamTurn 头的 t0）。
      //   ⛔ 只记**第一次**（firstTokenAt 为空才写）—— 后续 delta 是流速不是延迟。
      if ((run as { firstTokenAt?: number }).firstTokenAt === undefined) {
        (run as { firstTokenAt?: number }).firstTokenAt = performance.now();
        const ms = Math.round(performance.now() - t0run);
        try {
          if (!sessionStorage.getItem("nb_lat_warned") && ms > 10000) {
            sessionStorage.setItem("nb_lat_warned", "1");
            toast(`首轮响应 ${Math.round(ms / 1000)}s（本地模型预热中，之后会快）`);
          }
        } catch { /* sessionStorage 被禁不影响主流程 */ }
      }
      streamRaw += ev.text;
      paintStream();
    } else if (ev.kind === "step") {
      stepCount++;
      lastTool = ev.tool;
      const box = live.querySelector(".stream-steps");
      if (box) {
        const row = document.createElement("div");
        row.className = "step-line";
        // 回执形态照 openmuse `CommandReceipt` 的设计（apps/mobile/src/
        // computer-workspace.tsx:276）落地, 但只用**本仓实有**的字段:
        // 那边有 startedAt/exitCode/truncated, 我们这一步事件只有
        // {tool, ok, output} —— 不伪造没有的数据, 缺的就不显示。
        // 采用的三点: ① 状态色语义化(成功/失败/运行) ② 工具名+结果自包含一行
        // ③ output 可折叠(有输出才给开关), 折叠态默认收起以免长输出淹没对话流。
        // 改文件类工具走 **diff 渲染**（2026-09-29 接通 `diff.ts`）。
        //
        // 此前 `diff.ts`(387 行) / `highlight.ts`(360 行) / `selftest.ts`(467 行)
        // 共 1214 行只互相引用、产品零触达 —— 一套写好的 diff 引擎白白放着,
        // 而回执只能显示一句 "edited 1 occurrence"，用户看不到改了什么。
        //
        // 数据这一侧也是刚补通的：后端 `execute_edit` 的 output 以前只有那句话,
        // 现在带 `<<<BEFORE/>>>AFTER` 全文。两侧都通了这套引擎才有意义。
        const editDiff = editToolDiff(ev.tool, ev.output);
        const body = editDiff
          ? diffHtml(editDiff)
          : (ev.output
              ? `<button class="step-toggle" data-step-toggle="${stepSeq++}" aria-expanded="false">`
                + `显示输出</button><pre class="step-out" hidden>${esc(ev.output)}</pre>`
              : "");
        row.innerHTML = `<span class="step-dot ${ev.ok ? "ok" : "bad"}" aria-hidden="true"></span>` +
        `<span class="step-tool">${esc(ev.tool)}</span>` +
          `<span class="step-note">${esc(ev.ok ? "完成" : "失败")}</span>` + body;
        // 折叠开关就地绑定: 这些行活在一轮跑轮的流式气泡里, 轮次结束整块被移除,
        // 走全局委托反而要为"下一轮又来一遍"操办索引映射。
        row.querySelector<HTMLElement>("[data-step-toggle]")?.addEventListener("click", (e) => {
          const btn = e.currentTarget as HTMLElement;
          const pre = row.querySelector<HTMLElement>(".step-out");
          if (!pre) return;
          const open = pre.hasAttribute("hidden");
          pre.toggleAttribute("hidden", !open);
          btn.setAttribute("aria-expanded", String(open));
          btn.textContent = open ? "隐藏输出" : "显示输出";
        });
        box.appendChild(row);
        paintMeta();
        followTail();
      }
    }
  };
  // ⭐ 跑完原生通知（DSH notification 对标；⛔ 只在窗口隐藏时推 ——
  //   看着屏幕的用户不需要再被 ping 一次。失败/成功都报结果，不报过程。
  const notifyDone = (failed: boolean) => {
    if (!document.hidden) return;
    void ntInvoke("show_native_notification", {
      title: failed ? "NeoBot 运行失败" : "NeoBot 回复完成",
      body: failed ? undefined : streamRaw.trim().slice(0, 120) || undefined,
    }).catch(() => {});
  };
  const finishStream = (failed: boolean) => {
    live.remove();
    if (failed) renderThread();
    notifyDone(failed);
  };
  // 起点快照：必须在跑轮**之前**取（跑轮会新建本轮任务）。收尾靠它认本轮任务。
  // （有了后端给的 `task_id` 之后它降级成**回落**判据，但快照仍要留着：后端
  //  认不出时（并发的别的跑轮让「恰好一个」不成立）只有它能救。）
  // ⭐ 首轮延迟探针（heretic「启动 benchmark 定档」启发式的最小子集）。
  //   ⛔ 只量**首 token 时间**（用户感知的延迟），⛔ 不量全程（取决于回答长度）。
  //   ⛔ 只记 sessionStorage（硬件会变：换机器/插电状态，落盘旧结论会误导）。
  //   ⛔ >10s 只 toast 一次（每轮都提示等于刷屏）。
  //   ⛔ 变量叫 t0run（paintMeta 里已有 t0，重名会影子覆盖）。
  const t0run = performance.now();
  const taskIdsBefore = await snapshotTaskIds();
  const run: ActiveRun = { convo, stop: "none", stopPromise: null, inFlight: true, resume: null };
  activeRun = run;
  run.resume = () => paintStream();
  try {
    const raw = await ntInvokeStream<RunResult | string>("neobot_run_stream", {
      title, text: engineText, actorName: me, convoId: convo,
      modelProvider: sel?.provider ?? null, modelName: sel?.model ?? null,
      onEvent: channel,
    });
    // 停止请求可能**晚于**跑轮返回（两次 IPC 各自独立）。先等它一个准话，
    // 否则会在「还没到的取消结果」之前先宣布结局 —— 那是假回执的另一种形态。
    if (run.stopPromise) await run.stopPromise;
    const { status, labels, task_id, cancelled } = asRunResult(raw, "done");
    if (stopOf(run) !== "accepted") {
      finishStream(false);
      // 流式正文 + 任务节点卡（画板任务信息统一到对话流；标签 chips 随正文入库）。
      if (streamRaw.trim()) pushMsg(convo, "assistant", streamRaw.trim(), undefined, undefined, labels);
      // 个人对话：只留最终答案（过程件不上屏）；队内才并任务卡 + 耗时/消耗行。
      const team = isTeamConvo(convo);
      if (team) pushSys(`${status} · ${elapsed()} · ${stepCount}步`);
      // 本轮消耗（账本前后差值；有花费才入流，echo 零耗不打扰）。
      try {
        const after = await ntInvoke<CostActorRow[]>("neobot_cost_ledger_by_actor");
        const sum = (rows: CostActorRow[]) => rows.reduce((a, r) => a + r.in_tokens + r.out_tokens, 0);
        if (team && sum(after) - sum(cache.costs) > 0) {
          pushSys(`本轮消耗 ${sum(after) - sum(cache.costs)} tokens`);
        }
        cache.costs = after;
      } catch { /* 消耗统计失败不挡主流程 */ }
      try {
        // 任务卡只挂**真跑过轮**的那一条消息。桌面斜杠指令（`/help` `/stop` 等）
        // 在 Rust 侧跑轮之前就被本地回执掉了（`nt_cmd_run.rs` 的
        // `intercept_local_command`），一个任务都不建；此时若去取库里最新那条
        // 任务，挂上去的就是**上一轮真实对话**的任务卡。故先问语义
        // （`turnRanEngine`：status 是不是 TurnStatus），再问身份
        // （`turnTaskToAttach`：**优先**用后端给的 `task_id`，缺失时才回落到
        // 窗口内新建 + 归属本会话）。判据全不过就不挂 —— 不退回 `tasks[0]`。
        const ran = turnRanEngine(status);
        const after = ran ? await ntInvoke<TaskItem[]>("neobot_tasks") : null;
        const t = turnTaskToAttach(status, convo, taskIdsBefore, after, task_id);
        // 任务卡并入本轮回答（标准化输出块），个人对话不上卡。
        if (t && team) attachTaskToLast(convo, t.id);
        else if (!streamRaw.trim()) pushMsg(convo, "assistant", `本轮 ${status}。`, undefined, undefined, labels);
      } catch {
        pushMsg(convo, "assistant", `本轮 ${status}。`, undefined, undefined, labels);
      }
      setState("done");
      if (convo) void ntInvoke("neobot_convo_mark_read", { id: convo }).catch(() => {});
      toast("本轮完成");
    } else if (cancelled) {
      // 停止信号递到了，而且这一轮**真的**以 `TaskStatus::Cancelled` 结束
      // （`cancelled` 是后端回库核对过的，不是「令牌被翻过」）。这才是「已停」。
      finishStream(true);
      pushSys(`已停（这一轮被叫停了，没有跑完 · ${elapsed()} · ${stepCount}步）`, convo);
      setState("idle");
    } else {
      // 停止信号递到了，但这一轮**没被停掉** —— 它在信号到达前就跑完了。
      // 如实给回真实结果（不撤回正文、不假装已停）：那才是用户该看到的。
      finishStream(false);
      if (streamRaw.trim()) pushMsg(convo, "assistant", streamRaw.trim(), undefined, undefined, labels);
      pushSys("停止请求发出时这一轮已经跑完了（没停住）—— 上面是它真实的结果", convo);
      setState("done");
      if (convo) void ntInvoke("neobot_convo_mark_read", { id: convo }).catch(() => {});
    }
  } catch (e) {
    const msg = String(e);
    // 池子不可达 → 自动回落本地回显再跑一次（默认模型不挡路）。
    if (sel && /transport|connection|refused|timed out|timedout|ECONN/i.test(msg)) {
      try {
        setState("think");
        streamRaw = "";
        // 重试是**另一次**跑轮（`neobot_run`，它自己也登记一枚令牌 ⇒ 仍可被停）。
        // 之前那次 stop 的结论属于**第一次**跑轮，如实清掉，不拿它冒充这次的回执。
        run.stop = "none";
        run.stopPromise = null;
        const raw2 = await ntInvoke<RunResult | string>("neobot_run", {
          title, text: engineText, actorName: me, convoId: convo,
          modelProvider: null, modelName: null,
        });
        const { status: status2, labels: labels2 } = asRunResult(raw2, "done");
        if (stopOf(run) !== "accepted") {
          finishStream(false);
          pushMsg(convo, "assistant", `模型不可达，已用本地回显跑完（status=${status2}）。去设置·模型管理检查端点。`, undefined, undefined, labels2);
          setState("done");
          if (convo) void ntInvoke("neobot_convo_mark_read", { id: convo }).catch(() => {});
          toast("已回落本地回显");
        } else { finishStream(true); setState("idle"); }
      } catch (e2) {
        finishStream(true);
        pushMsg(convo, "assistant", `运行失败：${String(e2)}`);
        setState("error");
        toast("运行失败", "err");
      }
    } else {
      finishStream(true);
      pushMsg(convo, "assistant", `运行失败：${msg}`);
      setState("error");
      toast("运行失败", "err");
    }
  }
  finally {
    // 先把这一轮从「正在跑」里摘掉，再复位运行态 —— 顺序反了的话，
    // 在途的 cancel 失败回调会以为跑轮还活着而把界面**又**点亮。
    run.inFlight = false;
    if (activeRun === run) activeRun = null;
    setRunning(false);
    void refreshAll();
  }
}

// ─── 视图（当前只保留对话） ───
/**
 * 疑似卡死的 running 任务 id 集（badge 计数据此剔除；只读展示，后端见 `nt_stale_guard`）。
 *
 * 2026-09-29 重写。此前它在 `board_render.ts` 里，状态由 `renderInfoHero()` 填，
 * 而那个函数**从未被调用** —— 于是这个集合恒为空，卡死任务一次都没被剔除过。
 * 「函数存在、也被调用、返回空集」比没有这个函数更坏：它让人以为卡死防护在生效。
 *
 * 现在就地实现，判据与后端 `nt_stale_guard` / `STALE_RUNNING_SECS` 同值（600s）：
 * 本地流正在跑不算 stale（那是合法态），只有「别处认领后长时间没回音」才算。
 */
const STALE_RUNNING_MS = 600_000;
const runningSeen = new Map<string, number>();
function staleSet(): Set<string> {
  const runningIds = new Set(
    cache.tasks.filter((t) => t.status === "running").map((t) => t.id));
  // 剪枝：已不在 running 的 id 清掉（任务结束/取消即忘，不泄漏）。
  for (const id of [...runningSeen.keys()]) {
    if (!runningIds.has(id)) runningSeen.delete(id);
  }
  const now = Date.now();
  const stale = new Set<string>();
  for (const id of runningIds) {
    if (!runningSeen.has(id)) runningSeen.set(id, now);
    if (!shell.running && now - (runningSeen.get(id) ?? now) > STALE_RUNNING_MS) {
      stale.add(id);
    }
  }
  return stale;
}
/** 对话列表“显示全部”开关（默认隐藏空/重名；只影响展示，不删数据）。 */
let showAllConvos = false;

// ─── 全域搜索 ───
//
// 搜索在清理工作台时被整段删过，删除只留下 `const searched = cache.convos`
// 这个去掉 .filter 的死别名 —— 类型照过、门照过、行为已经没了。
// 现在接回：标题 / 成员 / 转录正文，三路都命中才算命中。
/* 2026-10-10 删 convoQuery：写者（行内搜索框）已退役，q 永空 ——
   filter 全直通 + "没有匹配"分支永不可达。搜索唯一入口是 ⌘K 面板。 */



// ⭐ 搜索标签 → 开面板（lorca SidebarSearchBar.onActivate：框永不吃键盘，点它开 palette）。
//   行内过滤盒（openSearch/closeSearch + #search-box）同步退役 —— 两个搜索入口必打架。
//   convoQuery 保留空串（renderPanes 过滤直通，⛔ 不删变量防别处引用）。
$("btn-search").onclick = () => openPalette();
// ⌘K / Ctrl+K：搜索是**键盘第一入口**，不该是鼠标用户才找得到的角落功能
window.addEventListener("keydown", (e) => {
''// ─── ⌘1–9 切会话 + 按住⌘显序号（2026-10-10，lorca Sidebar 快捷范式）────────
//   ⛔ 序号显示延迟 0.25s —— 快按 ⌘C 之类不能闪一下序号（lorca 同款等待）。
//   ⛔ 只取可见行（.row），顺序即 DOM 顺序（= 列表显示顺序，不过滤隐藏）。
let cmdHintTimer: ReturnType<typeof setTimeout> | undefined;
let cmdHintsOn = false;
function setCmdHints(on: boolean): void {
  document.querySelectorAll<HTMLElement>("#convs-scroll .row").forEach((row, i) => {
    const stamp = row.querySelector<HTMLElement>(".row-time");
    if (!stamp) return;
    if (on && i < 9) {
      if (!stamp.dataset["real"]) stamp.dataset["real"] = stamp.textContent ?? "";
      stamp.textContent = `⌘${i + 1}`;
    } else if (stamp.dataset["real"] !== undefined) {
      stamp.textContent = stamp.dataset["real"];
      delete stamp.dataset["real"];
    }
  });
}
window.addEventListener("keydown", (e) => {
  // 纯 ⌘ 按下（无其他键）：启动 0.25s 显序号计时
  if (e.key === "Meta" && cmdHintTimer === undefined) {
    cmdHintTimer = setTimeout(() => { cmdHintTimer = undefined; cmdHintsOn = true; setCmdHints(true); }, 250);
    return;
  }
  // ⌘+数字：跳行（⛔ 0.25s 内按出也照跳 —— 显序号只是提示，不门控功能）
  if ((e.metaKey || e.ctrlKey) && /^[1-9]$/.test(e.key)) {
    const rows = document.querySelectorAll<HTMLButtonElement>("#convs-scroll .row");
    const target = rows[Number(e.key) - 1];
    if (target) { e.preventDefault(); target.click(); }
    return;
  }
  // 别的键下来 = 不是纯按⌘：取消计时 + 藏序号（⛔ 没显示时不扫 DOM）。
  if (cmdHintTimer !== undefined) { clearTimeout(cmdHintTimer); cmdHintTimer = undefined; }
  if (cmdHintsOn) { cmdHintsOn = false; setCmdHints(false); }
});
window.addEventListener("keyup", (e) => {
  if (e.key === "Meta") {
    if (cmdHintTimer !== undefined) { clearTimeout(cmdHintTimer); cmdHintTimer = undefined; }
    if (cmdHintsOn) { cmdHintsOn = false; setCmdHints(false); }
  }
});
  // ⭐ ⌘K → 命令面板（lorca palette 范式，2026-10-10）。
  //   2026-10-10 搜索标签也改道面板（lorca：框永不吃键盘）——行内过滤已退役，无并存。
  //   ⛔ 面板开着时 Esc 关面板（面板自己吃），这里只管"没开时别误触"。
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    if (paletteOpen()) closePalette(); else openPalette();
  }
});
  /**
   * 侧栏头尾。2026-09-29 第三次瘦身：`renderRail` → `renderSidebar` → 只剩计数。
   *
   * 这一版**又砍掉三样**（用户要求）：
   *   ① 侧栏头部的「我 / neo / local-first」—— 名字已在会话行里，标语是**世界观**
   *      不是**功能**，占了黄金位却不指向任何可点的东西。原地换成极简搜索标签。
   *   ② 聊天头的 head-title（会话名）③ head-sub（`群组对话 · neo · 2轮` 那条标签）
   *      —— 同一屏里信息出现两遍：标签在头，会话行在侧栏。
   *
   * ⛔ 这段以前会写三个**已删除**的 id（me-name / head-title / head-sub）。
   *    而 `$()` 是 `as HTMLElement` 断言、不做 null 检查 ⇒ `null.textContent=`
   *    抛 TypeError 会**中断整个模块**（nt_commands.rs 里记着一次真事故）。
   *    所以「删元素」必须和「删写它的代码」同一次提交，不能分两次。
   *
   * 那条标签没丢：它改成流里的**会话分界标记**（见 thread.ts 的 sessionMark），
   * 也就是用户说的「融合到流式对话」。
   */
  function renderSidebar(): void {
    const stale = staleSet();
    const active = cache.tasks.filter(
      (t) => (t.status === "pending" || t.status === "running") && !stale.has(t.id),
    ).length;
    $("side-badge-row").classList.toggle("hidden", active === 0);
    $("badge-convos").textContent = String(active);
  }


// ─── 左栏渲染 ───
function rowShell(sel: boolean): HTMLButtonElement {
  const b = document.createElement("button");
  b.className = "row" + (sel ? " selected" : "");
  return b;
}
/**
 * ⭐ 检查器（lorca Inspector 复刻 v1）。
 * 内容：当前会话详情（成员/任务数）+ 本会话任务列表。
 * ⛔ 只用已有 cache 数据（convos/members/tasks），⛔ 不调新后端命令 ——
 *   后端重构中，加命令等合并后。空态诚实显示"暂无"。
 * Esc 关闭（⛔ 焦点在输入框时不抢 —— 输入框的 Esc 另有用途）。
 */
function renderInspector(): void {
  const box = $("inspector-body");
  const c = cache.convos.find((x) => x.id === currentConvo());
  if (!c) {
    box.innerHTML = `<div class="empty-note">先选一个会话</div>`;
    return;
  }
  const tasks = cache.tasks.filter((t) => t.conversation_id === c.id);
  box.innerHTML =
    `<div class="nb-inspector-sec"><h3>会话</h3>` +
    `<div class="sline"><span class="k">标题</span><span class="v">${esc(c.title)}</span></div>` +
    `<div class="sline"><span class="k">成员</span><span class="v">${c.members.length} 人</span></div>` +
    `<div class="sline"><span class="k">轮数</span><span class="v">${c.task_count}</span></div></div>` +
    `<div class="nb-inspector-sec"><h3>任务（${tasks.length}）</h3>` +
    (tasks.length === 0
      ? `<div class="empty-note">暂无任务</div>`
      : tasks.slice(0, 10).map((t) =>
          `<div class="sline"><span class="k">${esc(t.status)}</span><span class="v">${esc(t.title.slice(0, 24))}</span></div>`
        ).join("")) +
    `</div>` +
    // ⭐ 机器人（Go Bots in this chat：名册行 + 管理；⛔ 我方名册是人类成员，无 bot DM，行只展示+进管理页）
    `<div class="nb-inspector-sec"><h3>机器人（${c.members.length}）</h3>` +
    (c.members.length === 0
      ? `<div class="empty-note">暂无成员</div>`
      : c.members.slice(0, 8).map((m) =>
          `<div class="sline"><span class="avatar" style="width:22px;height:22px;font-size:9px;background:${avatarBg(m)}">${esc(m.slice(0, 1).toUpperCase())}</span><span class="k">${esc(m)}</span><span class="v"></span></div>`
        ).join("")) +
    `<div class="btnrow"><button class="btn" data-inspect="members">成员管理</button></div></div>` +
    // ⭐ 记忆（Go Memory：Notes 行 + 预算；⛔ 我方全局 MEMORY.md，无 per-bot，行标全局；异步另填）
    `<div class="nb-inspector-sec"><h3>记忆</h3><div id="inspector-memory"><div class="empty-note">读取中…</div></div></div>`;
  void refreshInspectorMemory();
}
// ⭐ 记忆异步填（renderInspector 同步骨架先出，记忆另起；⛔ 失败留字不炸骨架）。
async function refreshInspectorMemory(): Promise<void> {
  const box = document.querySelector<HTMLElement>("#inspector-memory");
  if (!box) return;
  try {
    const v = await ntInvoke<{ lines: string[]; bytes: number; cap: number; revisions: number }>("neobot_memory_list", {});
    const used = v.cap > 0 ? Math.min(100, Math.round((v.bytes / v.cap) * 100)) : 0;
    box.innerHTML =
      `<div class="sline"><span class="k">笔记</span><span class="v">${v.lines.length} 条 · ${used}%</span></div>` +
      (v.lines.length === 0
        ? `<div class="empty-note">暂无记忆（全局，每轮注入）</div>`
        : v.lines.slice(-5).map((ln) => `<div class="sline"><span class="v" style="text-align:left">${esc(ln.slice(0, 60))}</span></div>`).join("")) +
      `<div class="btnrow"><button class="btn" data-inspect="mem-add">记一条</button><button class="btn" data-inspect="mem-undo">撤销</button></div>`;
  } catch (e) {
    box.innerHTML = `<div class="empty-note">记忆不可读：${esc(String(e).slice(0, 40))}</div>`;
  }
  box.querySelectorAll<HTMLButtonElement>("[data-inspect]").forEach((b) => {
    b.onclick = () => {
      const k = b.dataset["inspect"] ?? "";
      if (k === "mem-add") {
        askInput("记一条（进全局 MEMORY.md）", "", async (v) => {
          if (!v.trim()) return;
          try { await ntInvoke("neobot_memory_add", { text: v.trim() }); toast("已记住"); }
          catch (e) { toast(String(e).slice(0, 60), "err"); }
          void refreshInspectorMemory();
        });
      } else if (k === "mem-undo") {
        askConfirm("撤销上一版记忆？", async () => {
          try {
            const ok = await ntInvoke<boolean>("neobot_memory_undo", {});
            toast(ok ? "已撤销" : "无可撤销");
          } catch (e) { toast(String(e).slice(0, 60), "err"); }
          void refreshInspectorMemory();
        });
      } else if (k === "members") {
        openConvoMembers(currentConvo());
      }
    };
  });
}
function setInspector(open: boolean): void {
  $("inspector").classList.toggle("hidden", !open);
  if (open) renderInspector();
}
$("btn-inspector").addEventListener("click", () => {
  const ins = $("inspector");
  setInspector(ins.classList.contains("hidden"));
});
document.querySelector("#inspector-close")?.addEventListener("click", () => setInspector(false));
document.addEventListener("keydown", (e) => {
  // ⭐ Esc 关检查器（⛔ 输入框里另有用途 —— 那里 Esc 清空搜索/弃草稿，不到这里）。
  if (e.key !== "Escape") return;
  const tag = (e.target as HTMLElement | null)?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA") return;
  const ins = $("inspector");
  if (!ins.classList.contains("hidden")) {
    ins.classList.add("hidden");
  }
});

function renderPanes(): void {
  // ⭐ 检查器开着就同步刷新（⛔ 关着不刷隐藏 DOM，那是浪费）。
  if (!$("inspector").classList.contains("hidden")) renderInspector();
  /* 2026-10-10 删 read-all 显隐（按钮退役；标已读走面板/⌘，markAllRead 保留）。 */
  // 标记是静态 DOM, 整 pane 重建后统一重绘一次即可（无 rAF, 无需防泄漏）
  // ⭐ 槽位恢复（DSH Recovery 对标：会话列/检查器任一渲染抛错，只崩本槽——
  //   行内恢复注 + console，不白屏整个侧栏。⛔ catch 吞错后必须留字，不静默。
  try {
    const box = $("convs-scroll"); box.innerHTML = "";
    renderConvosPane(box);
  } catch (e) {
    console.error("[slot-convos]", e);
    $("convs-scroll").innerHTML = `<div class="empty-note">会话列加载失败（已记录，重进恢复）</div>`;
  }
  try {
    renderSidebar();
  } catch (e) {
    console.error("[slot-sidebar]", e);
  }
}

function section(box: HTMLElement, title: string, count: number): void {
  const d = document.createElement("div");
  d.className = "sec-title";
  d.innerHTML = `<span>${esc(title)}</span><span class="count">${count}</span>`;
  box.appendChild(d);
}

// ─── 对话列表：个人 DM / 群组（IM 语义；任务只活在画板） ───
function pinnedIds(): string[] { return load<string[]>(K.pinned, []); }
function peerOf(c: ConvoItem, me: string): string {
  return c.members.find((m) => m !== me) ?? c.title;
}
function renderConvosPane(box: HTMLElement): void {
  const me = load<string>(K.me, "neo");
  const sel = currentConvo();
  const pinned = new Set(pinnedIds());
  // 全局搜索：标题/成员/转录文本（无分组标签，正常对话流）。
  const paintConvo = (c: ConvoItem) => {
    const b = rowShell(sel === c.id);
    // 置顶 = 一枚图形标记（它影响排序, 需要余光可见）。**不带文字** —— 原来的
    // `◆` 后面还跟着行内按钮的「已顶」两个字, 同一行出现两次「顶」字。
    const pin = pinned.has(c.id) ? `<span class="row-pin" title="已置顶">◆</span>` : "";
    // 免打扰**不占行内位置**: 它是可开关的设置而不是状态标识, 且行宽本来就紧。
    // 需要知道当前状态时看行样式（降饱和）或右键菜单。
    // 未读角标 = 已读水位差；免打扰不亮。
    const badge = (!c.muted && c.unread > 0) ? c.unread : 0;
    // 果球交互态：未读泛珊瑚光、跑任务轻跳、免打扰降饱和、选中品牌光（CSS 消费）。
    // stale running 不计忙（展示层复位，后端见 `nt_stale_guard`）。
    const busy = cache.tasks.some((t) => t.conversation_id === c.id && (t.status === "pending" || t.status === "running") && !staleSet().has(t.id));
    // ⭐ 工作点（lorca: 头像上的 breathing green dot）。
    //   ⛔ 判据是 `activeRun`（本轮在飞），⛔ 不是 tasks 表 ——
    //   tasks 是"有待办"，activeRun 是"正在跑"，后者才值得一个呼吸点。
    //   ⛔ 跑完必须摘掉（activeRun 置空时重渲染）—— 摘不掉等于永远"在忙"。
    const working = activeRun !== null && activeRun.convo === c.id && activeRun.inFlight;
    const state = [
      badge > 0 ? "unread" : "",
      busy ? "busy" : "",
      working ? "working" : "",
      c.muted ? "muted" : "",
      sel === c.id ? "sel" : "",
    ].filter(Boolean).join(" ");
    // 未读/免打扰行级 CSS 钩（纯展示：badge 计算逻辑不动）。
    if (badge > 0) b.classList.add("unread");
    if (c.muted) b.classList.add("muted");
    const peerPresence = c.kind === "dm"
      ? cache.presence.find((p) => p.id === peerOf(c, me))?.presence
      : undefined;
    // ⭐ 头像簇（lorca AvatarClusterView：slot 38，≤4 交叠；DM 保持单头像）。
    //   ⛔ 用 c.members 真数据（会话级已知）—— 转录内 per-msg 头像仍无 sender，做不到。
    const av = c.kind === "dm"
      ? ballAvatar(peerOf(c, me), peerPresence, state)
      : (c.members.length > 1
        ? `<div class="avatar-cluster">${c.members.slice(0, 4).map((m) => avatarHtml(m, 26)).join("")}</div>`
        : avatarHtml(c.title, 38));
    // snippet 优先：草稿 ＞ 正在输入 ＞ 最近一条本地消息 ＞ 回落（IM 习惯）。
    // 草稿读本地 `ntos_drafts_v1`（只读不写）；typing 仅当 presence 真有该值才用，无则不动。
    const lastLocal = threadOf(c.id).filter((m) => m.role !== "sys").slice(-1)[0];
    const draftTxt = (allDrafts()[c.id] ?? "").trim();
    const typingActive = peerPresence === "typing";
    const subCls = draftTxt ? "pv is-draft" : typingActive ? "pv is-typing" : "pv";
    // 副行。**新建会话的第一条不能在这里再显示一遍**（用户报「名称、时间重复
    // 显示」的真因之一）：`onSend` 用消息首 24 字做会话标题（main.ts:484），
    // 而副行显示的恰好是同一条消息的前 32 字 —— 两者内容几乎相同, 看起来就是重复。
    //
    // 判据：副行预览与标题高度重合时**不显示预览**, 改显事实信息（人数/轮数）。
    // 「说了什么」交给标题表达, 副行只说标题说不出的东西。
    const snippet = lastLocal ? lastLocal.text.slice(0, 32).trim() : "";
    const titleText = (c.kind === "dm" ? peerOf(c, me) : c.title).trim();
    const dupesTitle = snippet.length > 6
      && (titleText.startsWith(snippet.slice(0, 8)) || snippet.startsWith(titleText.slice(0, 8)));
    const facts = c.kind === "dm"
      ? (peerPresence ? `${esc(peerPresence)} · ${c.task_count}轮` : `${c.task_count}轮`)
      : `${c.members.length}人 · ${c.task_count}轮`;
    const sub = draftTxt
      ? `草稿：${esc(draftTxt.slice(0, 32))}`
      : typingActive
        ? `正在输入…`
        : lastLocal && !dupesTitle
          ? esc(snippet)
          : facts;
    const localTs = lastLocal?.ts ?? 0;
    const remoteTs = new Date(c.last_active).getTime();
    const stamp = shortTime(new Date(Math.max(Number.isNaN(remoteTs) ? 0 : remoteTs, localTs)).toISOString());
    // 2026-09-29 精简（用户报「名称、时间重复显示」）。原来这一行是三重重复：
    //   ① `${stamp}` 出现**两次** —— `.row-time` 里一次，后面 `.tm` 里又一次；
    //   ② 置顶/免打扰有**三套**入口 —— 内联 `${pin}` `${muteTag}` + 行内
    //      `.row-quick` 的「顶/免」两个悬停按钮 + 右键菜单里的置顶/免打扰。
    //      三个入口做同一件事，用户却要判断哪个是"那个"。
    // 现在：时间只在 `.row-time` 出现一次；置顶/免打扰只走**右键菜单**。
    // 置顶状态仍要能一眼看见（它影响排序），所以保留一枚**纯图形**标记，不带文字。
    b.innerHTML = `${av}<div class="row-txt"><div class="row-top">`
      + `<div class="nm">${esc(c.kind === "dm" ? peerOf(c, me) : c.title)}${pin}</div>`
      + `<span class="row-time">${esc(stamp)}</span></div>`
      + `<div class="${subCls}">${sub}</div></div>`
      + `<div class="row-end">${badge > 0 ? `<span class="unread">${badge > 99 ? "99+" : badge}</span>` : ""}</div>`;
    b.onclick = () => { selectConvo(c.id); };
    // ⭐ 双击重命名群（lorca onDoubleClick：仅 group，DM 无操作；复用右键重命名流）。
    b.ondblclick = () => {
      if (c.kind !== "dm") openConvoMenuAtRename(c.id);
    };
    b.querySelectorAll<HTMLElement>("[data-q]").forEach((q) => {
      q.onclick = (e) => { e.stopPropagation(); void onConvoAct(q.dataset["q"] ?? "", c.id); };
    });
    b.oncontextmenu = (e) => { e.preventDefault(); openConvoMenu(e.clientX, e.clientY, c.id); };
    box.appendChild(b);
  };
  // 对话列表清理（只影响展示，不删数据；软隐藏优先）：
  // ① 空对话隐藏（任务数为 0 且本地无有效转录）；② 同名去重（DM 按对方名，群组按标题，
  // 置顶优先保留，否则留最新）；③ 按有效时间倒序（远端 last_active 与本地末条取大）。
  const effTs = (c: ConvoItem): number => {
    const remote = new Date(c.last_active).getTime();
    const local = threadOf(c.id).filter((m) => m.role !== "sys").slice(-1)[0]?.ts ?? 0;
    return Math.max(Number.isNaN(remote) ? 0 : remote, local);
  };
  const dispName = (c: ConvoItem): string =>
    (c.kind === "dm" ? peerOf(c, me) : c.title).trim().toLowerCase();
  // 2026-10-10 删全域过滤：写者已死（见 convoQuery 注）。排序保留。
  const sorted = cache.convos
    .sort((a, b) => Number(pinned.has(b.id)) - Number(pinned.has(a.id)) || effTs(b) - effTs(a));
  const seenNames = new Set<string>();
  let hiddenConvos = 0;
  const list = sorted.filter((c) => {
    if (showAllConvos) return true;
    if (seenNames.has(dispName(c))) { hiddenConvos++; return false; }
    seenNames.add(dispName(c));
    const hasLocal = threadOf(c.id).some((m) => m.role !== "sys" && m.text.trim().length > 0);
    if (c.task_count === 0 && !hasLocal) { hiddenConvos++; return false; }
    return true;
  });
  if (list.length === 0) {
    box.insertAdjacentHTML("beforeend", `<div class="empty-note">还没有对话</div>`);
  }
  /* 2026-10-10 删行内计数：#search-count 随行内盒退役（DOM 已删，此行再跑必抛 null，
     正是本次启动卡死的真因）。计数能力由命令面板承担，不另建。 */
  // 置顶分组线（纯展示分隔：排序/过滤逻辑不动，60 条上限内按原序切两段）。
  const visible = list.slice(0, 60);
  const pinnedVis = visible.filter((c) => pinned.has(c.id));
  const restVis = visible.filter((c) => !pinned.has(c.id));
  if (pinnedVis.length > 0 && restVis.length > 0) {
    section(box, "📌 置顶", pinnedVis.length);
    pinnedVis.forEach(paintConvo);
    section(box, "对话", restVis.length);
    restVis.forEach(paintConvo);
  } else {
    visible.forEach(paintConvo);
  }
  if (hiddenConvos > 0 && !showAllConvos) {
    const note = document.createElement("div");
    note.className = "empty-note";
    note.innerHTML = `已隐藏 ${hiddenConvos} 个空/重名对话 `;
    const btn = document.createElement("button");
    btn.className = "chip-btn";
    btn.textContent = "显示全部";
    btn.onclick = () => { showAllConvos = true; renderPanes(); };
    note.appendChild(btn);
    box.appendChild(note);
  } else if (showAllConvos) {
    const note = document.createElement("div");
    note.className = "empty-note";
    note.innerHTML = `已显示全部（含空/重名） `;
    const btn = document.createElement("button");
    btn.className = "chip-btn";
    btn.textContent = "仅看有效";
    btn.onclick = () => { showAllConvos = false; renderPanes(); };
    note.appendChild(btn);
    box.appendChild(note);
  }
  // 队友（点即开/进 DM，会话习惯；搜索同样命中名字）
  const pres = new Map(cache.presence.map((p) => [p.id, p]));
  const names = new Set<string>([...cache.members.map((m) => m.id), ...cache.presence.map((p) => p.id)]);
  // 原先按搜索词过滤成员（matchQ），搜索框删除后不过滤。
  const mates = [...names].filter((n) => n !== me).slice(0, 20);
  for (const n of mates) {
    const p = pres.get(n);
    const kind = cache.members.find((m) => m.id === n)?.kind ?? p?.kind ?? "human";
    const b = rowShell(false);
    b.innerHTML = `${ballAvatar(n, p?.presence)}<div class="row-txt"><div class="row-top"><div class="nm">${esc(n)}${cache.members.find((m) => m.id === n && m.owner) ? " ·主" : ""}</div><div class="pv">${esc(kind)}${p?.presence ? ` · ${esc(p.presence)}` : ""}</div></div><div></div>`;
    b.onclick = () => void openDm(n);
    box.appendChild(b);
  }
}
/** 短时间（今天 HH:MM / 昨天 / M-d），对话行右上。 */
function shortTime(rfc: string): string {
  const d = new Date(rfc);
  if (Number.isNaN(d.getTime())) return rfc.slice(5, 16).replace("T", " ");
  const now = new Date();
  const day = (x: Date) => `${x.getFullYear()}-${x.getMonth()}-${x.getDate()}`;
  const hm = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  if (day(d) === day(now)) return hm;
  const y = new Date(now.getTime() - 86400000);
  if (day(d) === day(y)) return `昨天 ${hm}`;
  return `${d.getMonth() + 1}-${d.getDate()} ${hm}`;
}


// ═══ 能力入口：convo_group（2026-09-30 接）
// 后端 nt_cmd_convo.rs:20 有 `neobot_convo_group(title, members)`，注册了、
// 类型表里有，界面却没有入口 —— 用户能私聊却建不了群。用 openSheet 补上。
function newGroupConvo(): void {
  const me = load<string>(K.me, "neo");
  const names = [...new Set([...cache.members.map((m) => m.id), ...cache.presence.map((p) => p.id)])]
    .filter((n) => n !== me);
  // ⭐ 2026-10-09 撤掉「没成员就不开窗」的守卫：
  //   ⛔ 它跟副标题「成员之后还能加」**自相矛盾** —— 用户看到的是「点了没反应」，
  //   只剩一个一闪而过的 toast。空成员建空群完全合法（之后加人就行）。
  void openSheet({
    title: "新建群组",
    subtitle: "多人共用一个会话上下文。成员之后还能加。",
    submit: "创建",
    fields: [
      { kind: "text", id: "title", label: "群名", hint: "留空则用成员名拼", placeholder: "例如：发布值班" },
      {
        kind: "pick", id: "members", label: "成员", multiple: true,
        hint: "至少选一个。不选则只建空群。",
        options: names.map((n) => ({ id: n, label: n })),
      },
    ],
    onSubmit: async (v) => {
      const title = String(v["title"] ?? "").trim();
      const members = (v["members"] as string[] | undefined) ?? [];
      const name = title || members.slice(0, 3).join("、") || "新群";
      const id = await ntInvoke<string>("neobot_convo_group", { title: name, members });
      selectConvo(id);
      await refreshAll();
      input.focus();
    },
  });
}

/** 与某人私聊（取或建 DM 并切过去）。 */
async function openDm(peer: string): Promise<void> {
  const me = load<string>(K.me, "neo");
  try {
    const id = await ntInvoke<string>("neobot_convo_dm", { me, peer });
    selectConvo(id);
    await refreshAll();
    input.focus();
  } catch (e) { toast(String(e).slice(0, 90), "err"); }
}

// ─── 会话右键菜单：重命名 / 成员 / 删除 ───
/** 重命名会话（右键菜单与双击共用；⛔ 逻辑只此一处）。 */
function renameConvo(convoId: string, title: string): void {
  askInput("重命名会话", title, async (v) => {
    await ntInvoke("neobot_convo_rename", { id: convoId, title: v });
    toast("已重命名");
    void refreshAll();
  });
}
function openConvoMenuAtRename(convoId: string): void {
  const c = cache.convos.find((c) => c.id === convoId);
  if (c) renameConvo(convoId, c.title);
}
/** 消息右键菜单（lorca MessageCell.menu：气泡右键出菜单；⛔ 行内按钮已删，此菜单是唯一入口）。
 *  user：复制/重跑/引用/编辑/删除；bot：复制/引用/重跑/删除。全部调 onMsgAct（零逻辑复制）。 */
function openMsgMenu(x: number, y: number, convo: string, idx: number): void {
  const m = threadOf(convo)[idx];
  if (!m || m.role === "sys") return;
  const user = m.role === "user";
  const items: Array<[string, string]> = user
    ? [["copy", "复制"], ["rerun", "重跑"], ["quote", "引用"], ["edit", "编辑"], ["delete", "删除"]]
    : [["copy", "复制"], ["quote", "引用"], ["rerun", "重跑"], ["delete", "删除"]];
  const menu = $("ctxmenu");
  menu.innerHTML = items.map(([act, label]) =>
    `<button data-mctx="${act}" class="${act === "delete" ? "danger" : ""}">${esc(label)}</button>`,
  ).join("");
  menu.classList.remove("hidden");
  const mw = 196, mh = items.length * 33 + 12;
  menu.style.left = Math.min(x, window.innerWidth - mw - 8) + "px";
  menu.style.top = Math.min(y, window.innerHeight - mh - 8) + "px";
  menu.querySelectorAll<HTMLButtonElement>("[data-mctx]").forEach((b) => {
    b.onclick = () => { menu.classList.add("hidden"); void onMsgAct(convo, b.dataset["mctx"] ?? "", idx); };
  });
}
function openConvoMenu(x: number, y: number, convoId: string): void {
  const c = cache.convos.find((c) => c.id === convoId);
  if (!c) return;
  const pinned = pinnedIds().includes(convoId);
  // 2026-09-29：置顶/免打扰从「行内两个悬停按钮 + 标题内联文字」全部收进这里。
  // 行内那套有三个问题：① 悬停才出现，等于隐形；② 同一行出现两次「顶/免」字；
  // ③ 手机/触控板没有 hover，等于不可达。
  //
  // 文案带上**当前状态**（`置顶 ✓` / `免打扰 开`）—— 右键菜单是一次性弹层，
  // 关掉就没了，不标注状态的话用户得先关掉菜单去看行才能确认现在是什么状态。
  const items: Array<[string, string, boolean?]> = [
    ["rename", "重命名…"],
    ["pin", pinned ? "取消置顶  ✓" : "置顶"],
    ["mute", c.muted ? "免打扰  开" : "免打扰  关"],
    ["members", c.kind === "dm" ? "查看成员" : "成员管理"],
    ["mark-read", c.unread > 0 ? "标记已读" : "已全部读完", c.unread === 0],
    ["divider", "—"],
    ["clear", "清空记录（仅本地转录）"],
    ["delete", "删除会话", false],
  ];
  const menu = $("ctxmenu");
  menu.innerHTML = items.map(([act, label, dis]) => {
    if (act === "divider") return `<div class="ctx-sep" role="separator"></div>`;
    return `<button data-ctx="${act}" ${dis ? "disabled" : ""}`
      + ` class="${act === "delete" ? "danger" : ""}">${esc(label)}</button>`;
  }).join("");
  menu.classList.remove("hidden");
  const mw = 196, mh = items.filter(([a]) => a !== "divider").length * 33 + 12;
  menu.style.left = Math.min(x, window.innerWidth - mw - 8) + "px";
  menu.style.top = Math.min(y, window.innerHeight - mh - 8) + "px";
  menu.querySelectorAll<HTMLButtonElement>("[data-ctx]").forEach((b) => {
    b.onclick = () => { closeCtxMenu(); void onConvoAct(b.dataset["ctx"] ?? "", convoId); };
  });
}
async function onConvoAct(act: string, convoId: string): Promise<void> {
  const c = cache.convos.find((c) => c.id === convoId);
  try {
    if (act === "rename") {
      renameConvo(convoId, c?.title ?? "");
    } else if (act === "pin") {
      const pins = pinnedIds();
      save(K.pinned, pins.includes(convoId) ? pins.filter((p) => p !== convoId) : [convoId, ...pins]);
      renderPanes();
    } else if (act === "mark-read") {
      // 未清零就报成功是撒谎 —— 这里如实按调用前的状态给反馈。
      const had = c?.unread ?? 0;
      await ntInvoke("neobot_convo_mark_read", { id: convoId });
      toast(had > 0 ? `已标记已读（${had} 条）` : "没有未读");
      void refreshAll();
    } else if (act === "mute") {
      await ntInvoke("neobot_convo_mute", { id: convoId, muted: !(c?.muted ?? false) });
      toast(c?.muted ? "已取消免打扰" : "已设免打扰");
      void refreshAll();
    } else if (act === "clear") {
      askConfirm("清空该会话的本地转录？（任务与账本保留）", async () => {
        const all = allThreads();
        delete all[convoId];
        saveThreads(all);
        if (currentConvo() === convoId) renderThread();
        toast("记录已清空");
      });
    } else if (act === "members") {
      openConvoMembers(convoId);
    } else if (act === "delete") {
      askConfirm("删除该会话？（含其中任务与附件，不可恢复）", async () => {
        await ntInvoke("neobot_convo_delete", { id: convoId });
        if (load<string>(K.selConvo, "") === convoId) selectConvo("general");
        toast("已删除");
        void refreshAll();
      });
    }
  } catch (e) { toast(String(e).slice(0, 90), "err"); }
}

// ─── 群组成员弹窗 ───
let ciConvo = "";
function openConvoMembers(convoId: string): void {
  const c = cache.convos.find((c) => c.id === convoId);
  if (!c) return;
  ciConvo = convoId;
  ($("ci-title") as HTMLElement).textContent = `${c.kind === "dm" ? "私聊" : "群组"} · ${c.title}`;
  renderConvoMembers();
  $("convoinfo").classList.remove("hidden");
}
function renderConvoMembers(): void {
  const c = cache.convos.find((c) => c.id === ciConvo);
  const box = $("ci-members");
  const pres = new Map(cache.presence.map((p) => [p.id, p]));
  box.innerHTML = "";
  for (const m of c?.members ?? []) {
    const li = document.createElement("li");
    li.innerHTML = `<b>${esc(m)}</b> <span class="muted">${esc(pres.get(m)?.presence ?? "off")}</span>${c?.kind === "group" ? ` <button class="chip-btn" data-rmm="${esc(m)}">移除</button>` : ""}`;
    box.appendChild(li);
  }
  box.querySelectorAll<HTMLButtonElement>("[data-rmm]").forEach((b) => {
    b.onclick = async () => {
      // `?? ""` 是纯类型收窄：`[data-rmm]` 选择器已保证该属性存在，运行时不改。
      // 少了它 `dataset[...]` 的 `string | undefined` 过不了 `member: String` 这道编译门。
      try { await ntInvoke("neobot_convo_rm_member", { id: ciConvo, member: b.dataset["rmm"] ?? "" }); }
      catch (e) { toast(String(e).slice(0, 80), "err"); }
      void refreshAll().then(renderConvoMembers);
    };
  });
}
$("ci-close").addEventListener("click", () => $("convoinfo").classList.add("hidden"));
$("ci-addbtn").addEventListener("click", async () => {
  const name = (($("ci-add") as HTMLInputElement).value || "").trim().slice(0, 8);
  if (!name || !ciConvo) return;
  try {
    await ntInvoke("neobot_convo_add_member", { id: ciConvo, member: name });
    ($("ci-add") as HTMLInputElement).value = "";
    toast("已添加");
  } catch (e) { toast(String(e).slice(0, 80), "err"); }
  void refreshAll().then(renderConvoMembers);
});

// ─── 已删：新建会话弹窗（`#newconvo`）─── 2026-09-29 ──────────────
//
// 判死的依据是硬的：`newconvo` 在本文件里出现 3 次，**全部是 `add("hidden")`**
// （关闭），**没有一次 `remove("hidden")`**（打开）—— 这个弹窗在运行期永远打不开。
// 连带两处失效：
//   · `renderNcMembers()` 只被定义、无人调用 ⇒ `#nc-members` 的 checkbox 从不渲染
//     ⇒ 即便打开，`nc-yes` 读到的 `picked` 也是空 ⇒ 只会建出空群组；
//   · `#nc-seg`（新对话 / 发起群聊 标签）零 JS 引用。
//
// 后果不是「少个功能」而是**一个骗人的功能**：界面上有「创建群组」，点了没反应。
// `+` 现在的行为（开空对话、发送时建归属）是通的，群组创建若要回来应当作为
// 独立特性重做（连同成员选择的加载态与空态），而不是把这段半成品留着。

// ─── 右键对话管理菜单 ───
function closeCtxMenu(): void { $("ctxmenu").classList.add("hidden"); }
document.addEventListener("click", (e) => {
  if (!(e.target as HTMLElement).closest?.("#ctxmenu")) closeCtxMenu();
});
document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeCtxMenu(); });

// ─── 数据拉取 ───
async function safe<T>(fn: () => Promise<T>, fallback: T): Promise<T> {
  try { return await fn(); } catch { return fallback; }
}

/**
 * ⭐ 带计数的 safe（仅 refreshAll 的 9 路用）。
 * ⛔ 不改 `safe` 本体 —— 30+ 调用点都依赖"失败吞掉"语义，
 *   改它等于改 30 处行为。用包装函数显式表达"这里要计数"。
 */
async function safeCounted<T>(fn: () => Promise<T>, fallback: T): Promise<T> {
  try {
    const v = await fn();
    lastBackendHealth = { ok: lastBackendHealth.ok + 1, total: lastBackendHealth.total + 1 };
    return v;
  } catch {
    lastBackendHealth = { ok: lastBackendHealth.ok, total: lastBackendHealth.total + 1 };
    return fallback;
  }
}
async function refreshAll(): Promise<void> {
  // 正看着的会话先标已读（IM 习惯：眼前的不算未读），再拉列表。
  const cur = currentConvo();
  if (cur) await safe(() => ntInvoke("neobot_convo_mark_read", { id: cur }), undefined);

  // ⭐⭐ 9 路并行（原来是 9 个串行 await）。
  //   ⛔ 这 9 路互相独立：串行时总耗时 = 9 次 RTT 之和，并行后 ≈ 1 次最慢的。
  //   这是「快速加载」最直接的一刀 —— 后端重构完 crystal 核心就位后，
  //   这里不用再动（并行结构不变，只换命令名）。
  // 每轮先清零（⛔ 不清零就是累计值，越跑越大，永远绿）。
  lastBackendHealth = { ok: 0, total: 0 };
  // ⭐ 命令映射（2026-10-10 后端补齐：9 个列表全直调，无映射无空数组兜底。
  //   兜底只剩 safeCounted 的 []（真失败才空，不再是"没实现所以空"）。
  const [tasks, audits, costs, models, routines, skills, presence, members, convos] =
    await Promise.all([
      safeCounted(() => ntInvoke<TaskItem[]>("neobot_tasks"), []),
      safeCounted(() => ntInvoke<AuditItem[]>("neobot_audit"), []),
      safeCounted(() => ntInvoke<CostActorRow[]>("neobot_cost_ledger_by_actor"), []),
      // 2026-10-10 neobot_models 直调（get_cores 绕行删；owner 后端实给）。
      safeCounted(() => ntInvoke<ModelItem[]>("neobot_models"), []),
      safeCounted(() => ntInvoke<RoutineItem[]>("neobot_routine_list"), []),
      // ⭐ neobot_skills → neobot_skill_list：包一层 {skills, skipped}，取 .skills。
      safe(async () => {
        const r = await ntInvoke<{ skills?: SkillItem[] }>("neobot_skill_list");
        const list = r && Array.isArray(r.skills) ? r.skills : [];
        return list;
      }, []),
      safeCounted(() => ntInvoke<PresenceItem[]>("neobot_roster_list"), []),
      // 2026-10-10 neobot_member_list 直调（owner 后端实给；display 旧字段已删）。
      safeCounted(() => ntInvoke<MemberItem[]>("neobot_member_list"), []),
      // ⭐ neobot_convos → neobot_convo_list：**逐字段同形**，直接透传。
      safeCounted(() => ntInvoke<ConvoItem[]>("neobot_convo_list"), []),
    ]);
  cache.tasks = tasks;
  cache.audits = audits;
  cache.costs = costs;
  cache.models = models;
  cache.routines = routines;
  cache.skills = skills;
  cache.presence = presence;
  cache.members = members;
  cache.convos = convos;
  migrateThreads();
  updateModelBtn();
  renderPanes();
  // ⭐ 设备点：9 路并行里失败数（⛔ 不是单点 ping —— 单点通不代表能干活）。
  paintBackendDot();
}

/**
 * ⭐ 后端健康点（lorca footer 设备图标范式）。
 * 判据：refreshAll 9 路里失败几路。全败=红，部分=橙，全通=绿。
 * ⛔ 状态存在内存里（`lastBackendHealth`），⛔ 不另发一次探测 IPC ——
 *   为个小点多一次往返是浪费，且探测本身也可能失败（无穷回归）。
 */
let lastBackendHealth: { ok: number; total: number } = { ok: 9, total: 9 };
function paintBackendDot(): void {
  const el = document.querySelector<HTMLElement>("#backend-dot");
  if (!el) return;
  const { ok, total } = lastBackendHealth;
  const cls = ok === 0 ? "bad" : ok < total ? "warn" : "ok";
  el.dataset["state"] = cls;
  el.title = ok === total ? "后端连接正常" : ok === 0 ? "后端无响应" : `后端部分可用（${ok}/${total}）`;
}
async function heartbeat(): Promise<void> {
  const me = load<string>(K.me, "neo");
  try { await ntInvoke("neobot_roster_heartbeat", { memberId: me, kind: "human" }); } catch { /* 忽略 */ }
  cache.presence = await safe(() => ntInvoke<PresenceItem[]>("neobot_roster_list"), []);
  renderPanes();
}

// ─── 输入框（重命名用；确认框共用） ───
let inputFn: ((v: string) => void) | null = null;
function askInput(text: string, initial: string, fn: (v: string) => void): void {
  ($("confirm-text") as HTMLElement).textContent = text;
  const box = $("confirm-input") as HTMLInputElement;
  box.classList.remove("hidden");
  box.value = initial;
  confirmFn = null;
  inputFn = fn;
  $("confirm").classList.remove("hidden");
  box.focus();
  box.select();
}
($("confirm-input") as HTMLInputElement).addEventListener("keydown", (e) => {
  if (e.key === "Enter") ($("confirm-yes") as HTMLButtonElement).click();
});

// ─── 设置主窗内页（2026-10-10，lorca settingsPage：侧栏换导航 + 内容换页；独立窗已删）───
function isSettingsMode(): boolean {
  return !$("settings-view").classList.contains("hidden");
}
function paintSettingsFoot(): void {
  const btn = $("btn-settings");
  const label = btn.querySelector("span:last-child");
  const on = isSettingsMode();
  if (label) label.textContent = on ? "返回" : "设置";
  btn.title = on ? "返回对话（Esc）" : "设置";
}
export function enterSettings(tab?: string): void {
  $("convs-scroll").classList.add("hidden");
  $("search-slot").classList.add("hidden");
  $("setnav").classList.remove("hidden");
  $("thread-scroll").classList.add("hidden");
  ($("hero") as HTMLElement).classList.add("hidden");
  document.querySelector(".composer")?.classList.add("hidden");
  $("settings-view").classList.remove("hidden");
  paintSettingsFoot();
  if (tab) {
    document.querySelector<HTMLButtonElement>(`#setnav button[data-tab="${tab}"]`)?.click();
  }
}
export function exitSettings(): void {
  $("settings-view").classList.add("hidden");
  $("convs-scroll").classList.remove("hidden");
  $("search-slot").classList.remove("hidden");
  $("setnav").classList.add("hidden");
  $("thread-scroll").classList.remove("hidden");
  document.querySelector(".composer")?.classList.remove("hidden");
  paintSettingsFoot();
  renderThread();
}
$("btn-settings").addEventListener("click", () => {
  if (isSettingsMode()) exitSettings(); else enterSettings();
});
// 设置页内 Esc 返回（lorca SettingsSidebar Back 同款键盘位；⛔ 输入框内 Esc 不抢——那是清除输入）。
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && isSettingsMode()
    && !((e.target as HTMLElement).tagName === "INPUT" || (e.target as HTMLElement).tagName === "TEXTAREA")) {
    e.stopPropagation();
    exitSettings();
  }
});

// ─── 确认框（破坏性操作二次确认，对齐主 App ConfirmModal） ───
let confirmFn: (() => void) | null = null;
function hideConfirm(): void {
  confirmFn = null; inputFn = null;
  ($("confirm-input") as HTMLInputElement).classList.add("hidden");
  $("confirm").classList.add("hidden");
}
function askConfirm(text: string, fn: () => void): void {
  ($("confirm-text") as HTMLElement).textContent = text;
  ($("confirm-input") as HTMLInputElement).classList.add("hidden");
  confirmFn = fn;
  $("confirm").classList.remove("hidden");
}
$("confirm-no").addEventListener("click", hideConfirm);
$("confirm-yes").addEventListener("click", () => {
  const fn = confirmFn;
  const iv = inputFn;
  const v = (($("confirm-input") as HTMLInputElement).value || "").trim();
  hideConfirm();
  if (iv) { if (v) iv(v); return; }
  fn?.();
});

// ─── 外观偏好（localStorage + documentElement.dataset；设置窗口经事件同步） ───
const PREF_DENSITY = "ntos_pref_density";
const PREF_FONT = "ntos_pref_font";
const PREF_MOTION = "ntos_pref_motion";
const PREF_MSGWIDTH = "ntos_pref_msgwidth";
const PREF_FACE = "ntos_pref_face";
const PREF_DARK = "ntos_pref_dark";
const PREF_ENTER = "ntos_pref_enter";
const PREF_NBANNER = "ntos_pref_nbanner";
const PREF_NVIEW = "ntos_pref_nview";
const PREF_NSOUND = "ntos_pref_nsound";
const PREF_READS = "ntos_pref_reads";
const PREF_AUTODL = "ntos_pref_autodl";
const PREF_WALL = "ntos_pref_wall";
function applyPrefs(): void {
  const root = document.documentElement;
  root.dataset["density"] = load<string>(PREF_DENSITY, "comfortable");
  root.dataset["fontsize"] = load<string>(PREF_FONT, "md");
  root.dataset["motion"] = load<string>(PREF_MOTION, "full");
  root.dataset["msgwidth"] = load<string>(PREF_MSGWIDTH, "normal");
  root.dataset["fontface"] = load<string>(PREF_FACE, "system");
  root.dataset["reads"] = load<string>(PREF_READS, "on");
  root.dataset["wall"] = load<string>(PREF_WALL, "snow");
  applyDark();
}
function applyDark(): void {
  const root = document.documentElement;
  /* 浅色默认（用户 2026-10-10 明确指令；深色仍在设置里可切）。
     ⛔ 只改 fallback —— 已存偏好的用户不受影响。 */
  const mode = load<string>(PREF_DARK, "light");
  const dark = mode === "dark" || (mode === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  root.dataset["dark"] = dark ? "dark" : "light";
}

// ─── 对话列表列宽（拖拽 + 持久化） ───
// 原先这里还有右栏（工作台）的宽度与开合态（--w-info / INFO_OPEN / no-right /
// expandRight / collapseRight），随工作台删除一并移除。
const W_CONVS = "ntos_w_convs";
  function applyWidths(): void {
    const body = $("body");
    // ⭐ 默认 260（Go mainwindow.sidebarWidth；clamp 232-340 见拖拽 handler；⛔ 已存值不动）。
    body.style.setProperty("--w-convs", load<number>(W_CONVS, 260) + "px");
  }
/** 把手 id → CSS 变量（新增把手时只改这张表）。 */
const WIDTH_VAR: Record<string, string> = {
  "grip-convs": "--w-convs",
};
/**
 * ⭐ 拖拽把手（DSH-better-sidebar 启发式）。
 *
 * ⛔⛔ 三条缺一不可（旧版三条全犯）：
 *   ① 写 DOM 不写 store：每 move 一次就 `save()` 写 localStorage +
 *      触发重渲染 ⇒ 拖起来一卡一卡。⛔ 改为 move 只写 DOM，
 *      store **只在松手时提交一次**。
 *   ② rAF 节流：pointermove 比屏幕刷新快几倍，每次都写就是白白 reflow。
 *      ⛔ 一帧最多写一次。
 *   ③ 中断必须收尾：pointercancel / 丢捕获后若无处理，`drag` 类摘不掉、
 *      监听器也泄漏 —— 下次拖行为异常。⛔ 采用「最后已知值」提交，
 *      **永不回滚**到拖前值（回滚会让一次成功的拖拽视觉跳变）。
 */
function initGrip(id: string, key: string, min: number, max: number): void {
  const grip = $(id);
  const clamp = (v: number): number => Math.round(Math.min(max, Math.max(min, v)));
  const measure = (clientX: number): number => {
    const r = $("body").getBoundingClientRect();
    const v = id === "grip-convs" ? clientX - r.left : r.right - clientX;
    return clamp(v);
  };
  const apply = (w: number): void => {
    $("body").style.setProperty(WIDTH_VAR[id] ?? "--w-convs", w + "px");
  };
  grip.addEventListener("mousedown", (e) => {
    e.preventDefault();
    grip.classList.add("drag");
    // ⭐ pointerId 只在 PointerEvent 上有 —— mousedown 的 TS 类型是 MouseEvent，
    //   ⛔ 直接写 e.pointerId 会 tsc 红（上一版就是这么把构建卡死的）。
    //   用 as 转一下；拿不到也照拖（捕获只是优化，不是必需）。
    try { grip.setPointerCapture((e as PointerEvent).pointerId ?? 0); } catch { /* 旧 WebView 无捕获也照拖 */ }
    let frame: number | null = null;
    let pending: number | null = null;
    let done = false;
    const finish = (w: number | null): void => {
      if (done) return;
      done = true;
      if (frame !== null) cancelAnimationFrame(frame);
      grip.classList.remove("drag");
      // ⭐ 松手才提交 store —— 这是唯一一次写。
      if (w !== null) save(key, w);
    };
    const onMove = (ev: MouseEvent): void => {
      pending = measure(ev.clientX);
      if (frame !== null) return;
      frame = requestAnimationFrame(() => {
        frame = null;
        if (pending !== null) {
          const w = pending;
          pending = null;
          apply(w);
        }
      });
    };
    const onUp = (ev: MouseEvent): void => {
      const w = pending ?? measure(ev.clientX);
      cleanup();
      finish(w);
    };
    const onCancel = (): void => {
      cleanup();
      // ⭐ 中断用「最后已知值」，⛔ 永不回滚（见上）。
      finish(pending);
    };
    const cleanup = (): void => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("pointercancel", onCancel);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("pointercancel", onCancel);
  });
}
// ─── 主题（品牌色模板；设置窗口导入/选择后经事件同步，持久化） ───
interface ThemeState { name: string; tokens: Record<string, string>; }
function applyTheme(tokens: Record<string, string>): void {
  const root = document.documentElement;
  for (const [k, v] of Object.entries(tokens)) {
    root.style.setProperty(`--${k}`, v);
  }
  // 果球跟随品牌色（skype token 即球体色；启动时先于挂球执行）。
}
function currentTheme(): ThemeState {
  return load<ThemeState>(K.theme, { name: "默认", tokens: {} });
}
void listen<{ name: string; tokens: Record<string, string> }>("neobot:theme", (e) => {
  save(K.theme, { name: e.payload.name, tokens: e.payload.tokens });
  applyTheme(e.payload.tokens);
  toast(`主题：${e.payload.name}`);
});
void listen("neobot:theme-query", () => {
  void emit("neobot:theme-state", currentTheme());
});

// ─── 设置窗口事件委托（偏好/备份/清屏/改名，主窗口执行） ───
void listen<{ density?: string; fontsize?: string; motion?: string; msgwidth?: string; fontface?: string; bubble?: string; dark?: string; enterkey?: string; nbanner?: string; nview?: string; nsound?: string; reads?: string; autodl?: string; wall?: string; stamps?: string }>("neobot:prefs", (e) => {
  if (e.payload.density) save(PREF_DENSITY, e.payload.density);
  if (e.payload.fontsize) save(PREF_FONT, e.payload.fontsize);
  if (e.payload.motion) save(PREF_MOTION, e.payload.motion);
  if (e.payload.msgwidth) save(PREF_MSGWIDTH, e.payload.msgwidth);
  if (e.payload.fontface) save(PREF_FACE, e.payload.fontface);
  if (e.payload.dark) save(PREF_DARK, e.payload.dark);
  if (e.payload.enterkey) save(PREF_ENTER, e.payload.enterkey);
  if (e.payload.nbanner) save(PREF_NBANNER, e.payload.nbanner);
  if (e.payload.nview) save(PREF_NVIEW, e.payload.nview);
  if (e.payload.nsound) save(PREF_NSOUND, e.payload.nsound);
  if (e.payload.reads) save(PREF_READS, e.payload.reads);
  if (e.payload.autodl) save(PREF_AUTODL, e.payload.autodl);
  if (e.payload.wall) save(PREF_WALL, e.payload.wall);
  applyPrefs();
  // ⭐ 时间戳开关要即时重渲转录（stampHtml 在渲染时求值）。⛔ 只有 stamps 键才重渲 ——
  //   别处 pref（字号/密度）走 applyPrefs 的 dataset 切换，重渲整流是杀鸡用牛刀。
  if (e.payload.stamps !== undefined) renderThread();
});
void listen("neobot:prefs-query", () => {
  void emit("neobot:prefs-state", {
    density: load<string>(PREF_DENSITY, "comfortable"),
    fontsize: load<string>(PREF_FONT, "md"),
    motion: load<string>(PREF_MOTION, "full"),
    msgwidth: load<string>(PREF_MSGWIDTH, "normal"),
    fontface: load<string>(PREF_FACE, "system"),
    dark: load<string>(PREF_DARK, "light"),
    enterkey: load<string>(PREF_ENTER, "enter"),
    nbanner: load<string>(PREF_NBANNER, "on"),
    nview: load<string>(PREF_NVIEW, "full"),
    nsound: load<string>(PREF_NSOUND, "on"),
    reads: load<string>(PREF_READS, "on"),
    autodl: load<string>(PREF_AUTODL, "lazy"),
    wall: load<string>(PREF_WALL, "snow"),
  });
});
void listen("neobot:backup-export", () => {
  const data = JSON.stringify({ version: 3, app: "neobot", exportedAt: new Date().toISOString(), payload: { threads: allThreads(), mates: load(K.mates, []), starters: load(K.starters, DEFAULT_STARTERS), me: load(K.me, "neo") } });
  void emit("neobot:backup-data", data);
});
void listen<{ text: string }>("neobot:backup-import", (e) => {
  try {
    const j = JSON.parse(e.payload.text) as { app?: string; payload?: Record<string, unknown> };
    if (j.app !== "neobot" || !j.payload) { void emit("neobot:backup-done", "导入失败：非 neobot 备份"); return; }
    const d = j.payload;
    if (d["threads"]) save(K.threads, d["threads"]);
    else if (d["msgs"]) saveThreads({ [currentConvo()]: d["msgs"] as ChatMsg[] });
    if (d["mates"]) save(K.mates, d["mates"]);
    if (d["starters"]) save(K.starters, d["starters"]);
    renderThread();
    void emit("neobot:backup-done", "导入成功");
    toast("备份已导入");
    void refreshAll();
  } catch (err) { void emit("neobot:backup-done", `导入失败：${String(err).slice(0, 80)}`); }
});
void listen("neobot:msgs-clear", () => {
  const all = allThreads();
  all[currentConvo()] = [];
  saveThreads(all);
  renderThread();
  void emit("neobot:backup-done", "当前会话已清空");
  toast("会话已清空");
});
void listen<{ name: string }>("neobot:set-me", (e) => {
  const name = (e.payload.name || "").trim().slice(0, 8);
  if (!name) return;
  save(K.me, name);
  const mates = load<string[]>(K.mates, []);
  if (!mates.includes(name)) { mates.push(name); save(K.mates, mates); }
  renderSidebar(); void heartbeat();
});

// ─── 启动 ───
// 启动护栏（fail-visible）：同步启动任一步抛错都不留空白屏——顶栏报错条显错，elConvo），
// 不动转录 threads 与业务库。
function showBootError(stage: string, e: unknown): void {
  try {
    let bar = document.getElementById("errorbar");
    if (!bar) {
      bar = document.createElement("div");
      bar.id = "errorbar";
      document.body.prepend(bar);
    }
    bar.innerHTML = `<b>启动卡住（${esc(stage)}）</b><span>${esc(String(e).slice(0, 220))}</span>`
      + `<button id="eb-retry">重试</button><button id="eb-reset">清空视图缓存</button>`;
    (document.getElementById("eb-retry") as HTMLButtonElement | null)?.addEventListener("click", () => location.reload());
    (document.getElementById("eb-reset") as HTMLButtonElement | null)?.addEventListener("click", () => {
      try {
        // boardFilter/boardView/boardPos 已随工作台删除（2026-09-29）：
        // 那些 localStorage 键再也不会被读写, 清它们是空转。
        for (const k of [K.theme, K.selConvo]) {
          try { localStorage.removeItem(k); } catch { /* 忽略 */ }
        }
      } finally { location.reload(); }
    });
  } catch { /* 护栏自身永不抛 */ }
}
window.addEventListener("error", (ev) => {
  showBootError("window.onerror", (ev as ErrorEvent).message || (ev as ErrorEvent).error);
});
paintIcons();
// ⭐ 作曲区接线（composer.ts 单元；⛔ onSend 编排留 main，peerOf/enterkey 经注入防循环）。
initComposer({
  onSend: () => void onSend(),
  isCmdEnter: () => load<string>(PREF_ENTER, "enter") === "cmdenter",
  peerOf,
});
setPaletteActions({
  // ⛔ 注入点与 setThreadActions 并列 —— 面板要调的全是 main.ts 局部函数，
  //   只能注不能 import（循环依赖见 palette.ts 头注）。
  newGroup: () => newGroupConvo(),
  newCompose: () => newCompose(),
  openSettings: () => enterSettings(),
  openSettingsPane: (tab) => enterSettings(tab),
  markAllRead: () => markAllRead(),
  focusInput: () => { input.focus(); },
  selectConvo: (id) => selectConvo(id),
});
setThreadActions({
  onSuggest: (idx) => {
    const s = load(K.starters, DEFAULT_STARTERS)[idx];
    if (!s) return;
    input.value = s.prompt;
    input.focus();
    persistDraft();
    autogrow();
  },
  onMsg: (convo, act, idx) => void onMsgAct(convo, act, idx),
  onTask: (act, taskId) => void onTaskNodeAct(act, taskId),
  onCite: (url) => {
    // F8 白名单：引用原文外开，非 http(s) 一律拒。
    if (!/^https?:\/\//i.test(url.trim())) { toast("仅支持打开 http(s) 链接", "err"); return; }
    void (async () => {
      try {
        const { open } = await import("@tauri-apps/plugin-shell");
        await open(url);
      } catch { window.open(url, "_blank"); }
    })();
  },
});
applyPrefs();
applyTheme(currentTheme().tokens);
applyWidths();
initGrip("grip-convs", W_CONVS, 240, 520);
  // 工作台已移除（2026-09-29）
initStatusPill();
// 作曲区保持干净：⚡/🌐 不挂载（Agent 走后端自动流，登录走看板微内核）。

try {
  renderThread(); restoreDraft(); renderSidebar(); updateSendState();
} catch (e) { showBootError("boot-render", e); }
void refreshAll();
void heartbeat();
setInterval(heartbeat, 30_000);
setInterval(() => void refreshAll(), 15_000);
// 变动 / 任务 / 侧聊三页跟着主心跳刷新（否则数据停在打开那一刻）。

// ── 滚动跟随（精确对齐 openmuse chat.tsx:344-358, 560-573）────────────
// 此前是**无条件** `scrollTop = scrollHeight`：用户往上翻历史会被强行拽回底部。
// 现在：距底 < FOLLOW_THRESHOLD（下面的 JS 常量）才跟随，否则浮出「Latest messages」。
// ⛔ 曾经这里写的是 CSS token `--follow-threshold` —— 那个 token 从未生效，
//    阈值一直是这个 JS 常量。注释指向一个不驱动任何东西的 token，读的人会
//    以为改 CSS 就能调阈值。该 token 已随死 token 一并删除。
const FOLLOW_THRESHOLD = 100;

let latestFloat: (HTMLButtonElement & FloatEl) | null = null;

/** runLock：发送途中的重入锁，见 onSend 注释。 */
let sending = false;

function followTail(): void {
  if (shouldFollow(geomOf(threadScroll, FOLLOW_THRESHOLD))) scrollTail();
  syncLatestFloat();
}

function scrollTail(): void {
  threadScroll.scrollTop = threadScroll.scrollHeight;
  syncLatestFloat();
}

// 浮层的挂载与显隐全部委托给 follow.ts —— 那里有 `testLatestFloat` 覆盖接线
// （贴底隐藏 / 翻历史显示 / 点回底 / 幂等 / 不溢出不显示）。**启动即建**：
// 懒建的话用户没滚过就 DOM 里没有这个按钮，要显示时凭空冒出来。
function syncLatestFloat(): void {
  if (latestFloat) syncFloat(latestFloat, threadScroll, FOLLOW_THRESHOLD);
}

// 用户自己滚了就交还控制权；回到底部则浮层消失。
threadScroll.addEventListener("scroll", syncLatestFloat, { passive: true });
threadScroll.addEventListener("contextmenu", (e) => {
  const row = (e.target as HTMLElement).closest?.("[data-mi]");
  if (!row) return; // 非消息区：保留系统文本菜单
  e.preventDefault();
  openMsgMenu(e.clientX, e.clientY, currentConvo(), Number(row.getAttribute("data-mi")));
});
latestFloat = mountLatestFloat(
  threadScroll,
  FOLLOW_THRESHOLD,
  () => document.createElement("button") as unknown as HTMLButtonElement & FloatEl,
);

