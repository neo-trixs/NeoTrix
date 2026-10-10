// ══ 作曲区（2026-10-10，对齐 Go desktop/composer.go）════════════════════
// Go 的 composer 拥有 field + 按钮 + 发送接线；本模块同理：输入框单元自包含
// （自增高/草稿/占位/发送态/附件），编排（onSend 跑轮/切会话）留在 main.ts。
//
// ⛔ 依赖单向：composer → core/thread/invoke/icons；main → composer。
//   peerOf/isCmdEnter/onSend 经 ComposerActions 注入（main 局部，无循环）。

import { convertFileSrc } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  K, load, save, esc, cache, shell, input, sendBtn, toast, $,
  type AttInfo, type AttRow, type ConvoItem,
} from "./core";
import { currentConvo, renderThread } from "./thread";
import { ntInvoke } from "./invoke";
import { icon } from "./icons";

export interface ComposerActions {
  onSend(): void;
  isCmdEnter(): boolean;
  peerOf(c: ConvoItem, me: string): string;
}

let actions: ComposerActions | null = null;

let pendingAtts: AttInfo[] = [];
/** 取待发附件拷贝（main.ts onSend 用；⛔ 只读不拿引用）。 */
export function getPendingAtts(): AttInfo[] { return pendingAtts.slice(); }
/** 清待发附件（main.ts onSend 发送后用）。 */
export function clearPendingAtts(): void { pendingAtts = []; }

// ─── 作曲区（textarea 自增高；Enter 发送，Shift+Enter 换行） ───
export function autogrow(): void {
  input.style.height = "auto";
  input.style.height = Math.min(input.scrollHeight, 120) + "px";
}
/** 草稿全表（main.ts 迁移/清理旧草稿用；⛔ 写只走 persistDraft）。 */
export function allDrafts(): Record<string, string> {
  // 存量单字符串草稿（旧版）视为未落库新对话的草稿，读一次即迁走。
  const raw = load<unknown>(K.drafts, {});
  if (typeof raw === "string") return raw ? { "": raw } : {};
  if (raw && typeof raw === "object") return raw as Record<string, string>;
  return {};
}
export function restoreDraft(): void {
  input.value = allDrafts()[currentConvo()] ?? "";
  autogrow();
}
export function persistDraft(): void {
  const all = allDrafts();
  all[currentConvo()] = input.value;
  save(K.drafts, all);
}
// token 估算 + 发送键状态（对齐主 App InputArea：空禁发、估算、生成中占位）。
export function updateSendState(): void {
  const has = input.value.trim().length > 0 || pendingAtts.length > 0;
  const est = $("tok-est");
  est.classList.toggle("hidden", !has);
  if (has) est.textContent = `≈${Math.max(1, Math.round(input.value.length / 4))} tok`;
  (sendBtn as HTMLButtonElement).toggleAttribute("disabled", !has && !shell.running);
  // ⭐ 占位动态（lorca chatPlaceholder：DM 报 bot 名；多人带 @ 提示；⛔ 中文译法，结构照搬）。
  const ci = cache.convos.find((x) => x.id === currentConvo());
  let idle = "输入消息…（Enter 发送，Shift+Enter 换行）";
  if (ci) {
    if (ci.kind === "dm") idle = `给 ${actions?.peerOf(ci, load<string>(K.me, "neo") || "neo") ?? ci.title} 发消息…`;
    else if (ci.members.length > 1) idle = `给 ${ci.title} 发消息…（@ 指定一人）`;
    else idle = `给 ${ci.title} 发消息…`;
  }
  input.placeholder = shell.running ? "生成中仍可输入，下一条稍后发送…" : idle;
}
export function setRunning(on: boolean): void {
  shell.running = on;
  // ↑ 发送 / ■ 停止（图标即状态，无需读字）。
  sendBtn.innerHTML = icon(on ? "stop" : "arrow-up", 18);
  sendBtn.classList.toggle("stop", on);
  sendBtn.title = on ? "停止（草稿保留）" : "发送";
  updateSendState();
  renderThread();
}

// ─── 附件（作曲区待发 + 会话落库；图直显，文件/视频芯片） ───
async function onAttach(): Promise<void> {
  const convo = currentConvo();
  let picked: string[] | null = null;
  try {
    const sel = await openDialog({ multiple: true, title: "添加附件" });
    if (!sel) return;
    picked = (Array.isArray(sel) ? sel : [sel]).filter((p): p is string => typeof p === "string");
  } catch (e) { toast(`选择失败：${String(e).slice(0, 60)}`, "err"); return; }
  for (const p of picked.slice(0, 5)) {
    try {
      const id = await ntInvoke<string>("neobot_attach_add", { convoId: convo, srcPath: p });
      const rows = await ntInvoke<AttRow[]>("neobot_attachments", { convoId: convo });
      const row = rows.find((r) => r.id === id);
      if (row) pendingAtts.push({ id: row.id, kind: row.kind, name: row.name, path: row.path });
    } catch (e) { toast(`附件失败：${String(e).slice(0, 60)}`, "err"); }
  }
  renderAttChips();
  updateSendState();
}
export function renderAttChips(): void {
  const box = $("attchips");
  box.classList.toggle("hidden", pendingAtts.length === 0);
  box.innerHTML = "";
  for (const a of pendingAtts) {
    const chip = document.createElement("span");
    chip.className = "attchip";
    const thumb = a.kind === "image" ? `<img src="${convertFileSrc(a.path)}" alt="" />` : "";
    chip.innerHTML = `${thumb}<span>${esc(a.name)}</span><button data-unatt="${esc(a.id)}" title="移除">✕</button>`;
    box.appendChild(chip);
  }
  box.querySelectorAll<HTMLButtonElement>("[data-unatt]").forEach((b) => {
    b.onclick = async () => {
      const id = b.dataset["unatt"] ?? "";
      try { await ntInvoke("neobot_attach_remove", { id }); } catch { /* 行没了就行 */ }
      pendingAtts = pendingAtts.filter((a) => a.id !== id);
      renderAttChips();
      updateSendState();
    };
  });
}

/** 作曲区接线（main.ts 启动时调一次；⛔ 监听只绑一次，重调不重绑）。 */
export function initComposer(a: ComposerActions): void {
  actions = a;
  input.addEventListener("input", () => { persistDraft(); autogrow(); updateSendState(); });
  sendBtn.onclick = () => actions?.onSend();
  input.addEventListener("keydown", (e) => {
    // ⭐ IME 组字期间 Enter 是**选词确认**，不是发送。
    //   ⛔ 缺这行：中文输入法选第二个候选词时，整句话被提前发出去了。
    if (e.isComposing) return;
    const cmdEnter = actions?.isCmdEnter() ?? false;
    const want = e.key === "Enter" && (cmdEnter ? (e.metaKey || e.ctrlKey) : !e.shiftKey);
    if (want) { e.preventDefault(); actions?.onSend(); }
  });
  ($("btn-attach") as HTMLButtonElement).addEventListener("click", () => void onAttach());
}
