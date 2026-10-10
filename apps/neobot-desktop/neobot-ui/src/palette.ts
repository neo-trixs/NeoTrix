// ══ Cmd+K 命令面板（2026-10-10，lorca palette 范式）══════════════════════
// lorca 的判断：**命令面板是键盘第一入口** —— 动作（新建/设置/标已读…）+
// 会话搜索 + 设置项搜索，三者在**同一个输入框**里过滤。
//
// ⛔ 本文件只管面板自己。动作的执行体全由调用方经 PaletteActions 注入 ——
//    palette 不直调 selectConvo/newGroupConvo（它们在 main.ts 里是局部函数，
//    import 不到；硬 import 会循环依赖 main↔palette）。
// ⛔ 面板内方向键导航 + Enter 执行 + Esc 关闭（lorca 键盘契约照搬，见对账文档 §2）。
// 2026-10-10 搜索标签已改道面板（用户：侧栏交互与 lorca 一致）——行内过滤退役，面板是唯一入口。

import { cache } from "./core";
import { esc } from "./core";

export interface PaletteActions {
  newGroup(): void;
  openSettings(): void;
  openSettingsPane(tab: string): void;
  markAllRead(): void;
  focusInput(): void;
  selectConvo(id: string): void;
}

let actions: PaletteActions | null = null;
export function setPaletteActions(a: PaletteActions): void { actions = a; }

interface Item {
  kind: "action" | "convo";
  label: string;
  sub?: string;
  run(): void;
}

let root: HTMLElement | null = null;
let input: HTMLInputElement | null = null;
let list: HTMLElement | null = null;
let items: Item[] = [];
let cursor = 0;

function buildItems(): Item[] {
  const out: Item[] = [];
  const a = actions;
  if (a) {
    out.push(
      { kind: "action", label: "新群组对话", sub: "动作", run: () => a.newGroup() },
      { kind: "action", label: "打开设置", sub: "动作", run: () => a.openSettings() },
      // ⭐ 设置四页直达（lorca SettingsSearch reveal：搜到设置即开其页）。
      //   ⛔ 用中文名（与设置导航同拼写，共用拼写原则）。
      { kind: "action", label: "设置 · 通用", sub: "设置", run: () => a.openSettingsPane("general") },
      { kind: "action", label: "设置 · 机器人", sub: "设置", run: () => a.openSettingsPane("bots") },
      { kind: "action", label: "设置 · 供应商", sub: "设置", run: () => a.openSettingsPane("providers") },
      { kind: "action", label: "设置 · 用量", sub: "设置", run: () => a.openSettingsPane("usage") },
      { kind: "action", label: "全部标已读", sub: "动作", run: () => { void a.markAllRead(); } },
      { kind: "action", label: "聚焦输入框", sub: "动作", run: () => a.focusInput() },
    );
  }
  for (const c of cache.convos) {
    const id = c.id;
    out.push({
      kind: "convo",
      label: c.title || id,
      sub: c.unread > 0 ? `${c.unread} 条未读` : "会话",
      run: () => actions?.selectConvo(id),
    });
  }
  return out;
}

function render(filter: string): void {
  if (!list) return;
  const needle = filter.trim().toLowerCase();
  items = buildItems().filter((i) =>
    !needle || i.label.toLowerCase().includes(needle) || (i.sub ?? "").toLowerCase().includes(needle),
  );
  // ⛔ 动作永远排在会话前面 —— 输一个字就想切会话的人，不会被四个动作挡路；
  //   动作排后面则每次都要滚过几十个会话。顺序即优先级。
  items.sort((a, b) => (a.kind === b.kind ? 0 : a.kind === "action" ? -1 : 1));
  if (cursor >= items.length) cursor = Math.max(0, items.length - 1);
  list.innerHTML = items.length === 0
    ? `<div class="palette-empty">没有匹配</div>`
    : items.map((i, idx) =>
      `<button class="palette-item${idx === cursor ? " on" : ""}" data-idx="${idx}">
        <span class="palette-label">${esc(i.label)}</span>
        ${i.sub ? `<span class="palette-sub">${esc(i.sub)}</span>` : ""}
      </button>`,
    ).join("");
  list.querySelectorAll<HTMLButtonElement>(".palette-item").forEach((b) => {
    b.addEventListener("click", () => {
      cursor = Number(b.dataset["idx"]);
      commit();
    });
    b.addEventListener("mousemove", () => {
      const n = Number(b.dataset["idx"]);
      if (n !== cursor) { cursor = n; highlight(); }
    });
  });
}

function highlight(): void {
  list?.querySelectorAll(".palette-item").forEach((el, idx) => {
    el.classList.toggle("on", idx === cursor);
  });
  list?.querySelector(".palette-item.on")?.scrollIntoView({ block: "nearest" });
}

function commit(): void {
  const it = items[cursor];
  close();
  it?.run();
}

function ensureDom(): void {
  if (root) return;
  root = document.createElement("div");
  root.id = "palette";
  root.className = "hidden";
  root.innerHTML = `
    <div class="palette-backdrop"></div>
    <div class="palette-panel" role="dialog" aria-label="命令面板">
      <input id="palette-input" placeholder="输命令或搜会话…" autocomplete="off" />
      <div id="palette-list"></div>
      <div class="palette-hint">↑↓ 选择 · Enter 执行 · Esc 关闭</div>
    </div>`;
  document.body.appendChild(root);
  input = root.querySelector("#palette-input");
  list = root.querySelector("#palette-list");
  root.querySelector(".palette-backdrop")?.addEventListener("click", close);
  input?.addEventListener("input", () => { cursor = 0; render(input?.value ?? ""); });
  input?.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); cursor = Math.min(items.length - 1, cursor + 1); highlight(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); cursor = Math.max(0, cursor - 1); highlight(); }
    else if (e.key === "Enter") { e.preventDefault(); commit(); }
    else if (e.key === "Escape") { e.preventDefault(); close(); }
  });
}

export function openPalette(): void {
  ensureDom();
  cursor = 0;
  root?.classList.remove("hidden");
  if (input) { input.value = ""; render(""); input.focus(); }
}

export function closePalette(): void { close(); }

function close(): void {
  root?.classList.add("hidden");
}

export function paletteOpen(): boolean {
  return !!root && !root.classList.contains("hidden");
}
