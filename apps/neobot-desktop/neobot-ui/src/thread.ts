/**
 * NeoBot 对话流 thread（转录存取 + 渲染 + 任务/agent 节点卡）。
 * 只依赖 core（壳状态）与 tauri invoke；不依赖 main.ts（无循环）。
 */

import { convertFileSrc } from "@tauri-apps/api/core";
import { invoke } from "@tauri-apps/api/core";
import { icon } from "./icons";
import { avatarBg } from "./theme";
import {
  K, DEFAULT_STARTERS, STATUS_CN, cache, shell, thread, esc, numOr, toast, load, save,
  type AttInfo, type ChatMsg, type ConvoItem, type TaskItem, type AgentTraceItem,
  type ReplyMode, type TurnLabels, type AgentMsg,
} from "./core";

/** thread 内按钮的行为注入（main.ts 在启动时注册；保持依赖 main→thread 单向）。 */
export interface ThreadActions {
  /** 建议按钮：按序号填入作曲区。 */
  onSuggest(idx: number): void;
  /** 消息动作（convo, act, idx）。 */
  onMsg(convo: string, act: string, idx: number): void;
  /** 任务卡动作（act, taskId）。 */
  onTask(act: string, taskId: string): void;
  /** 引用原文（url；主窗口白名单外开）。 */
  onCite(url: string): void;
}
let actions: ThreadActions | null = null;
export function setThreadActions(a: ThreadActions): void {
  actions = a;
}
export function needActions(): ThreadActions | null {
  if (!actions) console.warn("[thread] actions not registered");
  return actions;
}

/** 证据种类。与 Rust 侧 `neotrix_neobot::nt_evidence::EvidenceKind` 一一对应。 */
export type EvidenceKind = "web" | "file" | "user";

/** 徽标中文名，与 Rust 侧 `EvidenceKind::label()` 保持一致。 */
const KIND_CN: Record<EvidenceKind, string> = { web: "联网", file: "文件", user: "用户" };

/**
 * 一条证据。**权威定义在 Rust**（`nt_evidence::Evidence`，经
 * `neobot_evidence_audit` 命令送达），这里的字段只是它的 TS 投影。
 *
 * 2026-09-29：判定从「前端一条正则」迁到 Rust。原先 `splitEvidence` 既是显示层
 * 切分器**又是**合规判定器，两个职责揉在一起，导致「无出处」永远判不出来 ——
 * 正则只找得到证据行，找不到就当没有，而没有违规状态可报。
 */
export interface EvidenceRef { n: string; kind: EvidenceKind; title: string; url: string; desc: string; }

/**
 * **显示层**证据切分器 —— 只负责把证据行从正文里摘出来好渲染卡片。
 *
 * ⚠ 它**不是**合规判定器。合规判定在 Rust（`nt_evidence::audit`，经
 * `neobot_evidence_audit` 命令），因为「这段答案的外部信息有没有出处」必须有
 * 可测的单一权威。两者分工：
 *
 * - 流式过程中：逐 token 调 IPC 不现实，用这个本地切分器维持显示连贯；
 * - 消息定稿后：`evidenceVerdict()` 拿 Rust 的判定覆盖结论。
 *
 * 保留这份正则的唯一理由是流式体验。**若两者不一致，以 Rust 判定为准**。
 */
export function splitEvidence(text: string): { body: string; evs: EvidenceRef[] } {
  const lines = text.split("\n");
  const out: string[] = [];
  const evs: EvidenceRef[] = [];
  const head = /^\s*\[(\d{1,3})\]\s+(?:\((web|file|user|联网|文件|用户|网页|本地|口述)\)\s*)?(.+?)\s+[—–-]\s+(\S+)\s*$/;
  for (let i = 0; i < lines.length; i++) {
    const m = head.exec(lines[i]);
    if (!m) { out.push(lines[i]); continue; }
    const ev: EvidenceRef = {
      n: m[1],
      kind: guessKind(m[2], m[4]),
      title: m[3].trim(),
      url: m[4].trim().replace(/[.,;!?]+$/, ""),
      desc: "",
    };
    const nxt = (lines[i + 1] ?? "").trim();
    if (nxt && !head.test(lines[i + 1])) { ev.desc = nxt.slice(0, 160); i++; }
    evs.push(ev);
  }
  return { body: out.join("\n"), evs };
}

/** 显示层的 kind 猜测，规则与 Rust `nt_evidence::guess_kind` 一致。 */
function guessKind(rawKind: string | undefined, locator: string): EvidenceKind {
  if (rawKind) {
    const k = rawKind.toLowerCase();
    if (k === "web" || k === "url" || k === "联网" || k === "网页" || k === "网络" || k === "来源") return "web";
    if (k === "file" || k === "文件" || k === "本地") return "file";
    if (k === "user" || k === "用户" || k === "口述" || k === "确认") return "user";
  }
  const l = locator.trim();
  if (l.startsWith("http://") || l.startsWith("https://")) return "web";
  if (l.startsWith("/") || l.includes("/")) return "file";
  return "user";
}

/** Rust 侧 `Audit` 的 TS 投影。 */
interface EvidenceVerdict {
  clean: boolean;
  hasTrustViolation: boolean;
  summary: string;
  violations: { rule: string; message: string }[];
}

/**
 * 向 Rust 要这段输出的**权威**合规判定。
 *
 * 这是「Evidence 硬约束」在前端的落点：判定只有一处实现（`nt_evidence`），
 * 前端不自己推断。失败时返回 `null` 而非抛错 —— 审计是**增强**，不能因为
 * 判定服务不可用就让消息渲染不出来。
 */
export async function evidenceVerdict(text: string): Promise<EvidenceVerdict | null> {
  try {
    const a = await invoke<{
      is_clean: boolean;
      has_trust_violation: boolean;
      summary: string;
      violations: { rule: string; message: string }[];
    }>("neobot_evidence_audit", { text });
    return {
      clean: a.is_clean,
      hasTrustViolation: a.has_trust_violation,
      summary: a.summary,
      violations: a.violations,
    };
  } catch {
    return null;
  }
}

/** 合规徽标。判定的呈现方 —— 结论一律来自 Rust。 */
export function verdictHtml(v: EvidenceVerdict | null): string {
  if (!v) return "";
  if (v.clean) return `<div class="ev-verdict ok" title="外部信息均有结构化出处">证据齐备</div>`;
  const cls = v.hasTrustViolation ? "bad" : "warn";
  const detail = v.violations
    .map((x) => `<li>${esc(x.message)}</li>`)
    .join("");
  return `<details class="ev-verdict ${cls}">`
    + `<summary>${esc(v.summary)}</summary>`
    + `<ul>${detail}</ul>`
    + `</details>`;
}

/**
 * 证据卡。形态取自 openmuse `apps/mobile/src/agent-ui.tsx` 的 `ArtifactCard`
 * （标题 + kind 徽标 + 摘要 + 键值行, 超 4 行折叠）。
 *
 * 原来是一条扁平行 `[n] 标题 原文按钮` + 描述换行, 十几条证据会把对话流
 * 拉得很长且看不出彼此的层级。改成卡: 序号与标题一行（序号是引用锚点, 必须
 * 显眼 —— 正文里的 `[n]` 要能对得上）, 描述缩进成摘要, 超 4 条折叠。
 *
 * 只用本仓实有字段（n/title/url/desc）—— 不伪造那边有的 `artifact.data`
 * 键值表, 因为本仓证据没有结构化 data。
 */
/**
 * 消息署名行。
 *
 * openmuse 的气泡**不带署名** —— 它假定你只跟一个 agent 说话。但本仓是多方
 * 会话（DM + 群组 + 队友），不署名就分不清哪句是 agent 说的、哪句是人说的，
 * 尤其在长会话里。
 *
 * ⚠ 这里**只按 role 署名**，不虚构群组发言人。2026-09-29 查过：
 * `ChatMsg`（core.ts）没有 `from`/`sender` 字段，后端 `nt_types.rs` 与
 * `nt_cmd_convo.rs` 也没有 —— 造一个永远填不上的「发言人色标」是自欺欺人。
 * 真要支持，得先让转录层记下每条消息是谁发的，那是数据模型的事，不是 UI 的事。
 */
/* ⭐ 2026-10-10 lorca 式：作者行只剩名字（气泡上，11 semibold），
   时间戳进气泡内右下（.stamp，10.5 tertiary）。whoLine 拆成两段返回：
   head 放气泡上，stamp 由调用方拼进 .say 末尾。
   ⛔ Preferences.showTimestamps 关时 stamp 为空串（lorca 同款开关，默认开）。 */
function showStamps(): boolean {
  try { return load<string>("ntos_pref_stamps", "on") !== "off"; } catch { return true; }
}
function whoHead(who: string, extra = ""): string {
  return `<div class="msg-head"><span class="who">${esc(who)}</span>`
    + (extra ? `<span class="model-tag">${esc(extra)}</span>` : "") + `</div>`;
}
function stampHtml(ts: number): string {
  return showStamps() ? `<span class="stamp">${esc(msgTime(ts))}</span>` : "";
}

/** 助手侧署名（模型名已由 replyTagsHtml 显示过一次, 这里不重复）。 */
function botWho(): string {
  return whoHead("NeoBot");
}

/** 用户侧署名（本地存储里的自称）。 */
function userWho(): string {
  // ⭐ user 无署名行（CSS 隐藏；lorca：user 只有泡）。函数保留防别处引用。
  return "";
}

export function evidenceHtml(evs: EvidenceRef[]): string {
  if (evs.length === 0) return "";
  const LIMIT = 4;
  const card = (e: EvidenceRef): string =>
    `<div class="ev-card">`
    + `<div class="ev-head">`
    + `<sup class="cite">${esc(e.n)}</sup>`
    + `<span class="ev-title">${esc(e.title)}</span>`
    + `<span class="ev-kind k-${e.kind}">${esc(KIND_CN[e.kind])}</span>`
    + (e.url
      ? `<button class="chip-btn ev-open" data-cite="${esc(e.url)}" `
        + `title="系统浏览器打开原文">原文</button>`
      : `<span class="ev-kind-note muted">用户口述，无地址</span>`)
    + `</div>`
    + (e.desc ? `<div class="ev-desc muted">${esc(e.desc)}</div>` : "")
    + `</div>`;
  const shown = evs.slice(0, LIMIT).map(card).join("");
  if (evs.length <= LIMIT) return `<div class="evlist">${shown}</div>`;
  const rest = evs.slice(LIMIT).map(card).join("");
  return `<div class="evlist">${shown}`
    + `<button class="ev-more" data-ev-more="1" aria-expanded="false">`
    + `其余 ${evs.length - LIMIT} 条证据</button>`
    + `<div class="ev-rest" hidden>${rest}</div>`
    + `</div>`;
}

/**
 * 正文渲染。名字从 `bubbleText` 改为 `sayText`: 气泡体系已删, 保留旧名会
 * 让人以为这里还在产气泡。它实际做的是"超长折叠"(>400 字折断 + 展开全文)。
 */
export function sayText(text: string): string {
  if (text.length <= 400) return mdLite(text);
  const head = text.slice(0, 400);
  const cut = head.lastIndexOf("\n");
  const preview = cut > 100 ? head.slice(0, cut) : head;
  return `<span class="preview-text">${mdLite(preview)}…</span><details><summary>展开全文（${text.length}字）</summary><span class="preview-text">${mdLite(text)}</span></details>`;
}

export function mdLite(raw: string): string {
  const text = esc(raw);
  const blocks: string[] = [];
  const noBlocks = text.replace(/```([\s\S]*?)```/g, (_m, code) => {
    blocks.push(`<pre class="codeblock">${code.replace(/^\n/, "")}</pre>`);
    return `\u0000${blocks.length - 1}\u0000`;
  });
  const inline = noBlocks
    .replace(/`([^`\n]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    // 人类对话风：# 标题不显示 # 号，转正文标题行（样式见 .htitle）。
    .replace(/^#{1,6}\s+(.+)$/gm, `<div class="htitle">$1</div>`)
    .replace(/\n/g, "<br>");
  const restored = inline.replace(/\u0000(\d+)\u0000/g, (_m, i) => blocks[Number(i)] ?? "");
  // 引用下标标签（[1][2] → 上标 chip；<pre> 代码块内不动，保持原文）。
  // 视频直嵌（mp4 直播卡；抖音链走 data-cite 系统打开）：同样跳过代码块。
  return restored
    .split(/(<pre class="codeblock">[\s\S]*?<\/pre>)/g)
    .map((seg, i) => i % 2 === 1 ? seg
      : seg
        .replace(/(https?:\/\/[^\s<>"']+\.mp4(?:\?[^\s<>"']*)?)/g,
          '<video class="attvid" src="$1" controls preload="metadata"></video>')
        .replace(/(https?:\/\/(?:www\.|v\.)?douyin\.com[^\s<>"']*)/g,
          '<button class="chip-btn vplay" data-cite="$1" title="系统浏览器打开">▶ 抖音视频 · 点击播放</button>')
        .replace(/\[(\d{1,3})\]/g, '<sup class="cite">[$1]</sup>'))
    .join("");
}

/** HH:MM（标签行时间；与 dayline 配合，细粒度只到分）。 */
export function msgTime(ts: number): string {
  const t = new Date(ts);
  return `${String(t.getHours()).padStart(2, "0")}:${String(t.getMinutes()).padStart(2, "0")}`;
}

export function dayLabel(ts: number): string {  const d = new Date(ts);
  const now = new Date();
  const day = (x: Date) => `${x.getFullYear()}-${x.getMonth()}-${x.getDate()}`;
  if (day(d) === day(now)) return "今天";
  const y = new Date(now.getTime() - 86400000);
  if (day(d) === day(y)) return "昨天";
  return `${d.getMonth() + 1}月${d.getDate()}日`;
}

export function renderAtts(atts?: AttInfo[]): string {
  if (!atts || atts.length === 0) return "";
  return atts.map((a) => {
      // 图片加载：原图直载 vs 滚动懒载（设置·数据·图片加载）。
      //
      // 加 `onerror` 兜底而不是直接不管：解码器认不出时会渲染成一个碎图标，
      // 用户看到的是"图坏了"却不知道为什么。注意 `a.kind` 是**入库时调用方传的
      // 字符串**（`list_attachments` 原样读回），所以这里**不假设**它一定按魔数
      // 判定过 —— 侧边栏的图片路径因此改走 `neobot_vision_load` 拿库核验过的
      // media_type，那条路径才有「认魔数」的保证。线程这条路径维持原样的直载
      // （改动它要动 renderAtts 的同步签名，波及所有调用点），只补失败可见性。
      if (a.kind === "image") {
        const alt = esc(a.name);
        return `<img class="attimg" src="${convertFileSrc(a.path)}" alt="${alt}" loading="${load<string>("ntos_pref_autodl", "lazy") === "full" ? "eager" : "lazy"}" onerror="this.outerHTML='&lt;div class=\'attfile\'&gt;⚠ 无法解码为图片 · ${alt}&lt;/div&gt;'" />`;
      }
    if (a.kind === "video") return `<video class="attvid" src="${convertFileSrc(a.path)}" controls preload="metadata"></video>`;
    if (a.kind === "audio") return `<audio class="attaudio" src="${convertFileSrc(a.path)}" controls preload="metadata"></audio>`;
    return `<div class="attfile">${esc(a.kind === "text" ? "文" : "件")} · ${esc(a.name)}</div>`;
  }).join("");
}

/**
 * 会话分界标记：会话名 + 「群组对话 · 成员 · N轮」那串事实。
 *
 * 事实用**词**而不是符号（"2轮" 而非 "2r"）：这串字是给人读的，不是给
 * 仪表盘扫的 —— 头栏时代它被当装饰性副标题，现在它回到流里，成了上下文的一部分。
 */
function sessionMark(convoId: string): string {
  const c = cache.convos.find((x) => x.id === convoId);
  let me = "我";
  try { me = load<string>(K.me, "我") || "我"; } catch { /* 读不到就用默认 */ }
  if (!c) {
    // 新对话尚未落库（发送时才建）⇒ 还没有 kind/members 可说。
    // 仍然给出标记：一句「新对话」比**什么都没有**更能说明「流从这儿开始」。
    return `<div class="session-mark"><span class="session-mark-name">新对话</span></div>`;
  }
  const isDm = c.kind === "dm";
  const who = isDm ? (c.members.find((m) => m !== me) ?? c.members[0] ?? me) : c.title;
  const bits = [isDm ? "个人对话" : "群组对话"];
  if (c.members.length > 0) bits.push(c.members.length <= 4 ? c.members.join("、") : `${c.members.length}人`);
  bits.push(`${c.task_count}轮`);
  return `<div class="session-mark">`
    + `<span class="session-mark-name">${esc((who || "新对话").trim())}</span>`
    + `<span class="session-mark-sub">${esc(bits.join(" · "))}</span>`
    + `</div>`;
}

export function renderThread(): void {
  const convo = currentConvo();
  const msgs = threadOf(convo);
  let html: string;
  // 会话分界标记 —— 原先是聊天头里的 `head-title` + `head-sub` 两行
  // （`qaroute` / `群组对话 · neo · 2轮`）。2026-09-29 用户要求「对话界面上面
  // 不要显示那条标签组件」，改为**融合进流**：它是流的**起点**，本来就该在流里。
  //
  // 放流里的额外好处：切会话时它跟着内容一起滚，读到哪一段就知道那段属于
  // 哪个会话 —— 而头栏的标签只说明「你现在在哪个会话」，不说明「这段是谁的」。
  const mark = sessionMark(convo);
  if (msgs.length === 0) {
    // ⭐ 2026-10-10 lorca ChatEmptyStateView 式：标题（19sb）+ 副（12.5）+ 建议 chips。
    //   逆转 09-27"建议下线" —— 用户最新指令一切以 Lorca 为基准。
    //   ⛔ chips 用 DEFAULT_STARTERS（已有文案，不另起一套，防漂）。
    //   ⛔ 成员头像用 convo.members（会话级已知；⛔ 转录内 per-msg 作者仍无 sender，做不到）。
    const starters = load(K.starters, DEFAULT_STARTERS);
    const info = cache.convos.find((x) => x.id === convo);
    const members: string[] = info?.members ?? [];
    const sub = members.length > 1
      ? `${members.map(esc).join("、")} \n@ 某人单聊，或 @所有人一起回。`
      : members.length === 1
        ? `当前只有 ${esc(members[0])}。去检查器加机器人。`
        : `这个群还没有机器人。`;
    const chips = starters.map((st: { prompt: string }, idx: number) =>
      `<button class="sug-chip" data-suggest="${idx}">${esc(st.prompt.slice(0, 18))}</button>`).join("");
    const faces = members.slice(0, 4).map((m: string) =>
      `<span class="avatar" style="background:${avatarBg(m)}">${esc(m.slice(0, 1))}</span>`).join("");
    html = `${mark}<div class="empty-hero lorca"><div class="empty-faces">${faces}</div>`
      + `<div class="empty-title">${esc(info?.title || "新会话")}</div>`
      + `<div class="empty-sub">${sub}</div>`
      + `<div class="empty-sugs">${chips}</div></div>`;
  } else {
    const parts: string[] = [mark];
    let lastDay = "";
    let lastTs = 0;
    msgs.forEach((m, i) => {
      const day = dayLabel(m.ts);
      if (day !== lastDay) { lastDay = day; parts.push(`<div class="dayline"><span>${day}</span></div>`); }
      // ⭐ 15 分钟静默分隔线（lorca 范式："Today 4:13 AM"）。
      //   ⛔ 只在**同一天内**超 15 分钟才插 —— 跨天的由上面的 dayline 负责，
      //   两处都插会叠出两条线。⛔ sys 行不参与计时（系统行不是对话节奏）。
      else if (m.role !== "sys" && lastTs > 0 && m.ts - lastTs > 15 * 60 * 1000) {
        const t = new Date(m.ts);
        const hh = String(t.getHours()).padStart(2, "0");
        const mm = String(t.getMinutes()).padStart(2, "0");
        parts.push(`<div class="timeline"><span>${hh}:${mm}</span></div>`);
      }
      if (m.role !== "sys") lastTs = m.ts;
      if (m.role === "sys") {
        parts.push(`<div class="sysline"><span>${esc(m.text)}</span></div>`);
      } else if (m.role === "user") {
        parts.push(`<div class="msg user" data-mi="${i}"><div class="say">${renderAtts(m.atts)}${esc(m.text)}<span class="ticks" title="已保存到本地">${icon("check", 11)}${icon("check", 11)}</span>${stampHtml(m.ts)}</div>${userWho()}<div class="msg-actions"><button data-mact="copy">复制</button><button data-mact="rerun">重跑</button><button data-mact="quote">引用</button><button data-mact="edit">编辑</button><button data-mact="del">删除</button></div></div>`);
      } else if (m.agent) {
        // 标准化输出块：标签 chips（气泡顶部）→ 正文（证据行已抽为引用卡，无裸 URL）→ 执行轨迹 → 任务卡 → 时间行。
        // 精简：模型名只在顶部 chips 出现一次，meta 行只留时间（`agent.model_used` 内联前缀已删）。
        const spl = splitEvidence(m.agent.output);
        // 时间已在署名行（whoLine）里, 这里不再重复 —— 同一屏出现两次同一时间
        // 只会让人以为有两个不同的时刻。
        const au = "";
        const taskCard = m.taskId ? taskNodeHtml(m.taskId) : "";
        parts.push(`<div class="msg bot" data-mi="${i}"><span class="avatar msg-avatar" style="background:${avatarBg("NeoBot")}">N</span><div class="say">${sayText(spl.body)}${stampHtml(m.ts)}</div>${evidenceHtml(spl.evs)}<div class="ev-verdict-slot" data-audit="${i}"></div>${agentTraceHtml(m.agent.trace)}${taskCard}${au}${replyTagsHtml(m.agent.labels, m.agent.model_used)}${botWho()}</div><div class="msg-actions"><button data-mact="copy">复制</button><button data-mact="quote">引用</button><button data-mact="rerun">重跑</button><button data-mact="del">删除</button></div></div>`);
      } else {
        const taskCard = m.taskId ? taskNodeHtml(m.taskId) : "";
        const spl = m.node ? { body: m.text, evs: [] } : splitEvidence(m.text);
        parts.push(m.node
          ? `<div class="msg bot" data-mi="${i}">${taskNodeHtml(m.node.task)}</div>`
          : `<div class="msg bot" data-mi="${i}">${botWho()}${replyTagsHtml(m.labels)}<span class="avatar msg-avatar" style="background:${avatarBg("NeoBot")}">N</span><div class="say">${sayText(spl.body)}${stampHtml(m.ts)}</div>${evidenceHtml(spl.evs)}<div class="ev-verdict-slot" data-audit="${i}"></div>${taskCard}</div><div class="msg-actions"><button data-mact="copy">复制</button><button data-mact="quote">引用</button><button data-mact="rerun">重跑</button><button data-mact="del">删除</button></div></div>`);
      }
    });
    html = parts.join("");
  }
  // ⭐ 工作行文案（lorca WorkingCell："Name is working…" 12.5 + shimmer 字）。
  //   dots 动画已有（≈shimmer），补名字+字。⛔ 名字取当前会话首个成员（per-msg sender 无字段，诚实写来源）。
  if (shell.running && !thread.querySelector(".streaming-live")) {
    const info = cache.convos.find((x) => x.id === currentConvo());
    const who = info?.members?.[0] ?? "NeoBot";
    html += `<div class="msg bot typing"><span class="avatar" style="width:26px;height:26px;font-size:10px;background:${avatarBg(who)}">${esc(who.slice(0, 1).toUpperCase())}</span><div class="working-label">${esc(who)} 正在工作…</div><div class="dots"><span></span><span></span><span></span></div></div>`;
  }
  thread.innerHTML = html;
  // 证据硬约束的**权威**判定：向 Rust 要（`nt_evidence::audit`）。上面那些
  // 证据卡是本地正则切的显示层，判定以这里回来的结论为准 —— 两者不一致时
  // 以 Rust 为准。逐条异步填，不阻塞整条消息渲染。
  thread.querySelectorAll<HTMLElement>("[data-audit]").forEach((slot) => {
    const src = msgs[Number(slot.dataset["audit"] ?? "-1")];
    const text = src?.agent?.output ?? (src && !src.agent ? src.text : "");
    if (!text) return;
    void evidenceVerdict(text).then((v) => {
      const html = verdictHtml(v);
      if (html) slot.innerHTML = html;
    });
  });
  thread.querySelectorAll<HTMLButtonElement>("[data-suggest]").forEach((b) => {
    b.onclick = () => {
      needActions()?.onSuggest(Number(b.dataset["suggest"]));
    };
  });
  thread.querySelectorAll<HTMLButtonElement>("[data-mact]").forEach((b) => {
    b.onclick = (e) => {
      e.stopPropagation();
      const row = b.closest("[data-mi]");
      const idx = Number(row?.getAttribute("data-mi"));
      needActions()?.onMsg(currentConvo(), b.dataset["mact"] ?? "", idx);
    };
  });
  thread.querySelectorAll<HTMLButtonElement>("[data-tact]").forEach((b) => {
    b.onclick = (e) => {
      e.stopPropagation();
      needActions()?.onTask(b.dataset["tact"] ?? "", b.dataset["tid"] ?? "");
    };
  });
  thread.querySelectorAll<HTMLButtonElement>("[data-cite]").forEach((b) => {
    b.onclick = (e) => {
      e.stopPropagation();
      needActions()?.onCite(b.dataset["cite"] ?? "");
    };
  });
  // 证据卡"其余 N 条"折叠: 与 data-cite 同处一块委托区, 就地绑一次即可
  // (这些行随 renderThread 重建, 走全局委托要额外维护索引映射)。
  thread.querySelectorAll<HTMLButtonElement>("[data-ev-more]").forEach((b) => {
    b.onclick = (e) => {
      e.stopPropagation();
      const rest = b.parentElement?.querySelector<HTMLElement>(".ev-rest");
      if (!rest) return;
      const open = rest.hasAttribute("hidden");
      rest.toggleAttribute("hidden", !open);
      b.setAttribute("aria-expanded", String(open));
    };
  });
  thread.scrollTop = thread.scrollHeight;
}

export function taskNodeHtml(taskId: string): string {
  const t = cache.tasks.find((t) => t.id === taskId);
  if (!t) return `<div class="say">（任务已删除）</div>`;
  const st = STATUS_CN[t.status] ?? t.status;
  // ⭐ P1-2：reason/result 有才渲染（⛔ 空值不占行）。
  //   awaiting_review 状态后端还没给 —— ⛔ 不在前端硬编，STATUS_CN 里没有就不显示徽。
  const reasonRow = (t.reason && t.reason.trim()) ? `<div class="tn-reason">${esc(t.reason)}</div>` : "";
  const resultRow = (t.result && t.result.trim()) ? `<div class="tn-result">${esc(t.result.slice(0, 120))}</div>` : "";
  const reviewBadge = t.status === "awaiting_review" ? `<span class="tn-badge">待验收</span>` : "";
  return `<div class="say tasknode"><div class="tn-head"><span class="status-dot st-${esc(t.status)}"></span><b>${esc(t.title)}</b>${reviewBadge}</div><div class="tn-meta">${esc(st)} · ${esc(t.claimed_by ? `${t.claimed_by}认领中` : "未认领")}</div>${reasonRow}${resultRow}<div class="tn-acts"><button class="chip-btn" data-tact="claim" data-tid="${esc(t.id)}">${t.claimed_by ? "释放" : "认领"}</button><button class="chip-btn" data-tact="cancel" data-tid="${esc(t.id)}" ${t.status !== "pending" && t.status !== "running" ? "disabled" : ""}>取消</button><button class="chip-btn" data-tact="retry" data-tid="${esc(t.id)}" ${t.status !== "failed" && t.status !== "cancelled" ? "disabled" : ""}>重跑</button></div></div>`;
}

export function pushTaskNode(convo: string, taskId: string): void {
  pushMsg(convo, "assistant", "", undefined, { task: taskId });
}

/** 任务卡并入本轮回答（标准化输出块；无回答消息时才退回独立节点卡）。 */
export function attachTaskToLast(convo: string, taskId: string): void {
  const all = allThreads();
  const msgs = all[convo] ?? [];
  for (let i = msgs.length - 1; i >= 0; i--) {
    if (msgs[i].role === "assistant") {
      msgs[i].taskId = taskId;
      all[convo] = msgs;
      saveThreads(all);
      renderThread();
      return;
    }
  }
  pushTaskNode(convo, taskId);
}

export function allThreads(): Record<string, ChatMsg[]> {
  return load<Record<string, ChatMsg[]>>(K.threads, {});
}

export function saveThreads(t: Record<string, ChatMsg[]>): void { save(K.threads, t); }

export function currentConvo(): string {
  // 空 = 新对话（未落库）：thread 显示空态，发送时再建。
  const id = load<string>(K.selConvo, "");
  if (id && cache.convos.some((c) => c.id === id)) return id;
  return "";
}

export function migrateThreads(): void {
  try {
    if (localStorage.getItem(K.threads)) return;
  } catch { return; }
  const old = load<ChatMsg[]>(K.msgs, []);
  if (old.length === 0) { saveThreads({}); return; }
  const target = cache.convos[0]?.id ?? "general";
  saveThreads({ [target]: old });
}

export function threadOf(convo: string): ChatMsg[] { return allThreads()[convo] ?? []; }

export function pushMsg(convo: string, role: ChatMsg["role"], text: string, atts?: AttInfo[], node?: { task: string }, labels?: TurnLabels): void {
  const all = allThreads();
  const msgs = all[convo] ?? [];
  msgs.push({ role, text, ts: Date.now(), atts, node, labels });
  all[convo] = msgs.slice(-300);
  saveThreads(all);
  renderThread();
}

export function pushSys(text: string, convo?: string): void { pushMsg(convo ?? currentConvo(), "sys", text); }

/** Mac 风工具图标：kind 关键字 → 极简线条 icon（16 网格单色，与图标系统同语言）。 */
function traceIcon(kind: string): string {
  const k = kind.toLowerCase();
  const name = /search|recall|grep|find|query/.test(k) ? "search"
    : /run|exec|shell|bash|command|test/.test(k) ? "play"
    : /edit|write|patch|apply|create|save/.test(k) ? "edit"
    : /browse|fetch|web|http|url|crawl/.test(k) ? "globe"
    : /skill|agent|plan|task/.test(k) ? "puzzle"
    : /read|cat|load/.test(k) ? "doc"
    : "info";
  return `<span class="trace-ic">${icon(name, 12)}</span>`;
}

export function agentTraceHtml(trace: AgentTraceItem[]): string {
  if (!trace || trace.length === 0) return "";
  const rows = trace.slice(0, 20).map((t) =>
    `<div class="audit-line"><span>${traceIcon(t.kind)}</span> <b>${esc(t.kind)}</b> · ${esc(t.detail.slice(0, 160))}</div>`).join("");
  return `<details><summary>思考过程（${trace.length}步）</summary>${rows}</details>`;
}

export function pushAgentMsg(convo: string, output: string, trace: AgentTraceItem[], modelUsed?: string, labels?: TurnLabels): void {
  const all = allThreads();
  const msgs = all[convo] ?? [];
  msgs.push({ role: "assistant", text: output, ts: Date.now(), agent: { output, trace, model_used: modelUsed, labels } });
  all[convo] = msgs.slice(-300);
  saveThreads(all);
  renderThread();
}

/** 回复标签（极简：只留一个引擎名 chip；详情进 title 悬停）。
 *  无标签回空（老消息不炸）。 */
export function replyTagsHtml(labels?: TurnLabels, fallbackModel?: string): string {
  const norm = normalizeLabels(labels, fallbackModel);
  if (!norm) return "";
  const u = norm.usage;
  const tip = `${norm.model} · ${norm.mode} · 工具${norm.tools.length} · in ${u.input_tokens}/out ${u.output_tokens}`;
  return `<div class="reply-tags" aria-label="回复标签">`
    + `<span class="reply-tag model" title="${esc(tip)}">${esc(norm.model)}</span>`
    + `</div>`;
}

/** 标签归一（后端缺省降级：model 空回 fallbackModel/echo，mode 非法回 direct）。 */
function normalizeLabels(labels?: TurnLabels, fallbackModel?: string): TurnLabels | null {
  const model = (labels?.model ?? "").trim() || (fallbackModel ?? "").trim();
  if (!labels && !model) return null;
  const mode: ReplyMode = labels?.mode === "passthrough" || labels?.mode === "fallback" || labels?.mode === "direct"
    ? labels.mode
    : "direct";
  const tools = Array.isArray(labels?.tools)
    ? labels.tools.filter((t): t is string => typeof t === "string").map((t) => t.trim()).filter((t) => t.length > 0).slice(0, 20)
    : [];
  const u = labels?.usage;
  const input = numOr(u?.input_tokens, 0);
  const out = numOr(u?.output_tokens, 0);
  const micros = numOr(u?.cost_micros, 0);
  const costUsd = typeof u?.cost_usd === "number" && Number.isFinite(u.cost_usd) && u.cost_usd > 0 ? u.cost_usd : 0;
  return {
    model: model || "echo",
    mode,
    tools,
    usage: {
      input_tokens: input,
      output_tokens: out,
      cost_usd: costUsd,
      cost_micros: micros > 0 ? micros : Math.round(costUsd * 1000000),
      measured: u?.measured === true,
    },
  };
}
