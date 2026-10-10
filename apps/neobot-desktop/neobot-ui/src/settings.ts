/**
 * 设置窗口（个人信息 / 通用 / 模型管理 / 关于）。
 * 数据面直调 neobot IPC（共享 SQLite）；外观偏好与备份经事件委托主窗口
 * （localStorage 按 webview 隔离，不可直读主窗口键）。
 */
import "./settings.css";
import { emit, listen } from "@tauri-apps/api/event";
import { icon } from "./icons";
import { ntInvoke } from "./invoke";
import { mountLlamaPanel } from "./llamacpp";
import { CapabilityRegistry, type HostKind } from "@neobot/src/plugin/contract.ts";
import { SETTINGS_PLUGINS } from "./plugins.ts";
import { defaultCapabilities } from "@neobot/src/host/host.ts";
import { avatarBg, BUILTIN_THEMES, FONT_FACES, type ThemeTokens } from "./theme";

const $ = (id: string) => document.getElementById(id) as HTMLElement;
function esc(s: string): string { return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"); }
function toast(text: string, kind: "ok" | "err" = "ok"): void {
  const box = $("toasts");
  const el = document.createElement("div");
  el.className = `toast ${kind}`; el.textContent = text;
  box.appendChild(el);
  setTimeout(() => el.remove(), 2400);
}

// ─── 标签页 ───
// ⭐ 深链：settings.html#<tab> 直达面板（命令面板可跳设置某页；lorca reveal 同款"直达行"）。
//   ⛔ hash 非法值忽略（不报错不跳，停在默认首面板）。
(function deepLink() {
  const tab = (location.hash || "").replace(/^#/, "");
  if (!tab) return;
  const btn = document.querySelector<HTMLButtonElement>(`#setnav button[data-tab="${tab}"]`);
  // nav 可能是注册表重建的 —— 晚一拍等它建完（⛔ 不轮询：重建是同步的，rAF 一帧足够）。
  const go = () => {
    const b = document.querySelector<HTMLButtonElement>(`#setnav button[data-tab="${tab}"]`);
    if (b) b.click();
  };
  if (btn) btn.click();
  else requestAnimationFrame(go);
})();
document.querySelectorAll<HTMLButtonElement>("#setnav button").forEach((b) => {
  b.onclick = () => {
    document.querySelectorAll("#setnav button").forEach((x) => x.classList.remove("on"));
    b.classList.add("on");
    document.querySelectorAll<HTMLElement>("[data-pane]").forEach((p) => {
      p.classList.toggle("hidden", p.dataset["pane"] !== b.dataset["tab"]);
    });
    // 换页必须回到顶部。`.setmain` 自己滚动, 原来不重置 ⇒ 从「通用」滚到底
    // 再切「关于」会落在空白区, 看着像这一页没内容。
    document.querySelector<HTMLElement>(".setmain")?.scrollTo({ top: 0, behavior: "auto" });
  };
});

// ─── 确认框 ───
let confirmFn: (() => void) | null = null;
function askConfirm(text: string, fn: () => void): void {
  ($("confirm-text") as HTMLElement).textContent = text;
  confirmFn = fn;
  $("confirm").classList.remove("hidden");
}
$("confirm-no").addEventListener("click", () => { confirmFn = null; $("confirm").classList.add("hidden"); });
$("confirm-yes").addEventListener("click", () => {
  $("confirm").classList.add("hidden");
  const fn = confirmFn; confirmFn = null;
  fn?.();
});

// ─── 个人信息 ───
function paintHero(name: string, sub: string): void {
  $("s-hero-name").textContent = name;
  $("s-hero-sub").textContent = sub;
  const av = $("s-avatar");
  av.textContent = (name.trim().charAt(0) || "我").toUpperCase();
  (av as HTMLElement).style.background = avatarBg(name);
}
async function refreshMembers(): Promise<void> {
  try {
    // 2026-10-10 neobot_members→neobot_member_list（旧名无后端；形同，直接换）。
    const members = await ntInvoke<Array<{ id: string; kind: string; owner: boolean }>>("neobot_member_list");
    const presence = await ntInvoke<Array<{ id: string; presence: string }>>("neobot_roster_list").catch(() => [] as Array<{ id: string; presence: string }>);
    const pres = new Map(presence.map((p) => [p.id, p.presence]));
    const box = $("s-members");
    box.innerHTML = members.length === 0 ? `<li class="empty-note">暂无成员</li>` : "";
    const owner = members.find((m) => m.owner);
    for (const m of members) {
      const li = document.createElement("li");
      const dot = pres.get(m.id);
      const dotHtml = dot ? `<span class="status-dot st-${dot === "active" ? "done" : dot === "idle" ? "running" : "cancelled"}"></span>` : "";
      // 原来一行挤「名字 + 职位 + ·主 + 在线态 + 移除按钮」, 全是裸文本, 没有分隔也没有角色层次。拆成 member-* 结构, 角色/在线各自成块。
      // ⭐ BotRow 式（lorca：28 头像 + 13 medium 名 + caption 详情 + 右侧动作，46h）。
      //   ⛔ 角色 chip 保留（我方 owner/kind 概念 lorca 无对应，不丢信息）。
      li.className = "member-row botrow";
      li.innerHTML =
        `<span class="avatar" style="background:${avatarBg(m.id)}">${esc(m.id.slice(0, 1).toUpperCase())}</span>` +
        `<span class="botrow-text"><span class="member-name">${esc(m.id)}</span>` +
        `<span class="botrow-detail">${m.owner ? "主人" : esc(m.kind)} · ${dot ? esc(dot) : "离线"}</span></span>` +
        `<span class="role-chip${m.owner ? " owner" : ""}">${m.owner ? "主人" : esc(m.kind)}</span>` +
        `${dotHtml}` +
        `<button class="chip-btn" data-rm="${esc(m.id)}">移除</button>`;
      box.appendChild(li);
    }
    box.querySelectorAll<HTMLButtonElement>("[data-rm]").forEach((b) => {
      b.onclick = () => {
        const id = b.dataset["rm"] ?? "";
        askConfirm(`移除成员 ${id}？`, async () => {
          try { await ntInvoke("neobot_member_remove", { id }); toast("已移除"); }
          catch (e) { toast(`移除失败：${String(e).slice(0, 60)}`); }
          void refreshMembers();
        });
      };
    });
    if (owner) paintHero(owner.id, owner.kind === "human" ? "本机成员 · 主" : "agent · 主");
  } catch { /* 忽略 */ }
}
$("s-me-save").addEventListener("click", async () => {
  const name = (($("s-me") as HTMLInputElement).value || "").trim().slice(0, 8);
  if (!name) return;
  try {
    await ntInvoke("neobot_member_add", { id: name, kind: "human" });
    await emit("neobot:set-me", { name });
    paintHero(name, "本机成员");
    toast(`已设为 ${name}`);
  } catch (e) { toast(`失败：${String(e).slice(0, 60)}`); }
  void refreshMembers();
});
($("s-me") as HTMLInputElement).addEventListener("keydown", (e) => {
  if (e.key === "Enter") ($("s-me-save") as HTMLButtonElement).click();
});
$("s-member-add").addEventListener("click", async () => {
  const id = (($("s-member") as HTMLInputElement).value || "").trim().slice(0, 8);
  if (!id) return;
  try { await ntInvoke("neobot_member_add", { id, kind: "human" }); toast("已添加"); }
  catch (e) { toast(`失败：${String(e).slice(0, 60)}`); }
  ($("s-member") as HTMLInputElement).value = "";
  void refreshMembers();
});
async function refreshControl(): Promise<void> {
  try {
    const holder = await ntInvoke<string | null>("neobot_control_status");
    $("s-control").textContent = holder ? `被 ${holder} 接管` : "空闲";
  } catch { $("s-control").textContent = "未知"; }
}
$("s-take").addEventListener("click", async () => {
  const name = (($("s-me") as HTMLInputElement).value || "").trim() || "owner";
  try { await ntInvoke("neobot_control_take", { holder: name }); toast("已接管"); }
  catch (e) { toast(`失败：${String(e).slice(0, 60)}`); }
  void refreshControl();
});
$("s-release").addEventListener("click", async () => {
  const name = (($("s-me") as HTMLInputElement).value || "").trim() || "owner";
  try { await ntInvoke("neobot_control_release", { holder: name }); toast("已交棒"); }
  catch (e) { toast(`失败：${String(e).slice(0, 60)}`); }
  void refreshControl();
});

// ─── 主题（模板七选 + 七色微调 + 字体；定义见 theme.ts，主窗口实时生效） ───
const TOKEN_LABEL: Record<keyof ThemeTokens, string> = {
  skype: "主", deep: "深", ink: "墨", coral: "珊", gold: "金", whisper: "雾", avail: "活",
};
let curName = "默认";
let curTokens: ThemeTokens = { ...BUILTIN_THEMES["default"].tokens };
function emitTheme(): void {
  void emit("neobot:theme", { name: curName, tokens: { ...curTokens } });
}
function paintTemplates(): void {
  const box = $("s-themes");
  box.innerHTML = "";
  for (const [id, t] of Object.entries(BUILTIN_THEMES)) {
    const b = document.createElement("button");
    b.className = "btn" + (t.label === curName ? " primary" : "");
    b.dataset["theme"] = id;
    b.textContent = t.label;
    b.title = t.label;
    b.onclick = () => {
      curName = t.label;
      curTokens = { ...t.tokens };
      paintTemplates();
      paintColors();
      paintMini();
      emitTheme();
      toast(`主题：${t.label}`);
    };
    box.append(b);
  }
}
/**
 * ⭐ 主题实时预览（OpenMausBot SkinPicker 范式）。
 *
 * ⛔ 选主题是**视觉决定**：只给色块让人猜，等于闭眼点菜。
 *   缩略模型 = 真实的迷你界面（侧栏条 + 会话行 + 发送键），
 *   ⛔ 不是一排色点 —— 色点看不出「字能不能读」。
 * 用当前 tokens 直绘，换主题/调色即时重绘。
 */
function paintMini(): void {
  const box = document.querySelector<HTMLElement>("#theme-mini");
  if (!box) return;
  const t = curTokens as Record<string, string>;
  const skype = t["skype"] ?? "#1473C8";
  const ink = t["ink"] ?? "#11191C";
  box.innerHTML =
    `<div style="display:flex;gap:6px;align-items:stretch">` +
    `<div style="width:34px;border-radius:8px;background:${skype}22;border:1px solid ${skype}44;padding:5px 0;display:flex;flex-direction:column;gap:4px;align-items:center">` +
    `<div style="width:14px;height:14px;border-radius:50%;background:${skype}"></div>` +
    `<div style="width:14px;height:14px;border-radius:4px;background:${ink}22"></div>` +
    `<div style="width:14px;height:14px;border-radius:4px;background:${ink}22"></div></div>` +
    `<div style="flex:1;border-radius:8px;border:1px solid ${ink}22;padding:6px;display:flex;flex-direction:column;gap:4px">` +
    `<div style="font-size:11px;color:${ink};font-weight:700">你好，海豚</div>` +
    `<div style="font-size:11px;color:${ink}99">这是一条预览消息，看字能不能读。</div>` +
    `<div style="display:flex;gap:4px;justify-content:flex-end;align-items:center">` +
    `<div style="flex:1;height:22px;border-radius:11px;border:1px solid ${ink}33"></div>` +
    `<div style="width:22px;height:22px;border-radius:50%;background:${skype}"></div>` +
    `</div></div></div>`;
}

function paintColors(): void {
  const box = $("s-colors");
  box.innerHTML = "";
  (Object.keys(TOKEN_LABEL) as Array<keyof ThemeTokens>).forEach((k) => {
    const label = document.createElement("span");
    label.className = "cinput";
    label.title = k;
    const dot = document.createElement("i");
    dot.textContent = TOKEN_LABEL[k];
    const input = document.createElement("input");
    input.type = "color";
    input.value = curTokens[k];
    input.oninput = () => {
      curTokens[k] = input.value;
      curName = "自定";
      paintTemplates();
      emitTheme();
    };
    label.append(dot, input);
    box.append(label);
  });
}
function isHex6(s: string): boolean { return /^#[0-9a-fA-F]{6}$/.test(s); }
paintTemplates();
paintColors();
let wantExport = false;
$("s-theme-export").addEventListener("click", () => { wantExport = true; void emit("neobot:theme-query", {}); });
void listen<{ name: string; tokens: ThemeTokens }>("neobot:theme-state", (e) => {
  if (!wantExport) return;
  wantExport = false;
  const blob = new Blob([JSON.stringify(e.payload, null, 2)], { type: "application/json" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob); a.download = `neobot-theme-${e.payload.name}.json`; a.click();
});
// 启动时向主窗口要当前主题，种子化本地调节器（主窗口每次保存即真相，故可复用）。
let seeded = false;
void listen<{ name: string; tokens: Partial<ThemeTokens> }>("neobot:theme-state", (e) => {
  if (seeded) return;
  seeded = true;
  curName = e.payload.name || curName;
  for (const k of Object.keys(TOKEN_LABEL) as Array<keyof ThemeTokens>) {
    const v = e.payload.tokens[k];
    if (typeof v === "string" && isHex6(v)) curTokens[k] = v;
  }
  paintTemplates();
  paintColors();
  paintMini();
});
void emit("neobot:theme-query", {});
$("s-theme-import").addEventListener("click", () => ($("s-theme-file") as HTMLInputElement).click());
($("s-theme-file") as HTMLInputElement).addEventListener("change", async (e) => {
  const f = (e.target as HTMLInputElement).files?.[0];
  if (!f) return;
  try {
    const j = JSON.parse(await f.text()) as { name?: string; tokens?: Record<string, string> };
    const tokens = j.tokens ?? {};
    for (const k of ["skype", "deep", "ink", "coral", "gold", "whisper", "avail"] as const) {
      if (!isHex6(tokens[k] ?? "")) { toast(`主题缺合法的 ${k}（#rrggbb）`); return; }
    }
    const name = (j.name || f.name.replace(/\.json$/i, "") || "自定").slice(0, 16);
    curName = name;
    for (const k of ["skype", "deep", "ink", "coral", "gold", "whisper", "avail"] as const) {
      curTokens[k] = tokens[k] as string;
    }
    paintTemplates();
    paintColors();
    emitTheme();
    toast(`主题已导入：${name}`);
  } catch { toast("主题解析失败", "err"); }
});
type Prefs = { density: string; fontsize: string; motion: string; msgwidth: string; fontface: string; bubble: string; dark: string; enterkey: string; nbanner: string; nview: string; nsound: string; reads: string; autodl: string; wall: string };
const prefs: Prefs = { density: "comfortable", fontsize: "md", motion: "full", msgwidth: "normal", fontface: "system", bubble: "snow", dark: "light", enterkey: "enter", nbanner: "on", nview: "full", nsound: "on", reads: "on", autodl: "lazy", wall: "snow" };
const CARD_KEY: Record<string, keyof Prefs> = {
  "s-density": "density",
  "s-font": "fontsize",
  "s-motion": "motion",
  "s-width": "msgwidth",
  "s-face": "fontface",
  "s-dark": "dark",
  "s-enter": "enterkey",
  "s-nbanner": "nbanner",
  "s-nview": "nview",
  "s-nsound": "nsound",
  "s-reads": "reads",
  "s-autodl": "autodl",
  "s-wall": "wall",
};
// 字体分段按 FONT_FACES 渲染（与模板同源，避免硬编码漂移）。
(function paintFaces() {
  const box = $("s-face");
  box.innerHTML = "";
  for (const f of FONT_FACES) {
    const b = document.createElement("button");
    b.dataset["v"] = f.id;
    b.textContent = f.label;
    box.append(b);
  }
})();
function paintCards(): void {
  for (const [card, key] of Object.entries(CARD_KEY)) {
    document.querySelectorAll<HTMLButtonElement>(`#${card} button`).forEach((b) => {
      b.classList.toggle("on", b.dataset["v"] === prefs[key]);
    });
  }
}
for (const [card, key] of Object.entries(CARD_KEY)) {
  document.querySelectorAll<HTMLButtonElement>(`#${card} button`).forEach((b) => {
    b.onclick = () => {
      prefs[key] = b.dataset["v"] ?? prefs[key];
      paintCards();
      void emit("neobot:prefs", { ...prefs });
    };
  });
}
void listen<Prefs>("neobot:prefs-state", (e) => {
  Object.assign(prefs, e.payload);
  paintCards();
});
void emit("neobot:prefs-query", {});

// ─── 聊天三件套（2026-10-10，lorca General>Chats）─────────────────────
// ⛔ 值需翻译，不走 CARD_KEY 直映射（enterkey 的值是 enter/cmdenter，不是 on/off）。
function paintChatTrio(): void {
  const sw = (id: string, on: boolean) => {
    const box = document.querySelector<HTMLInputElement>(`#${id}`);
    if (box) box.checked = on;
  };
  sw("s-enter-send", prefs.enterkey !== "cmdenter");
  let stamps = "on";
  try { stamps = localStorage.getItem("ntos_pref_stamps") ?? "on"; } catch { /* 读不到默认开 */ }
  sw("s-stamps", stamps !== "off");
  document.querySelectorAll<HTMLButtonElement>("#s-appearance button").forEach((b) => {
    b.classList.toggle("on", b.dataset["v"] === prefs.dark);
  });
}
document.querySelector<HTMLInputElement>("#s-enter-send")?.addEventListener("change", (e) => {
  const on = (e.target as HTMLInputElement).checked;
  // 开=回车直发（enter），关=Cmd+Enter 发（cmdenter，与 main.ts 语义一致）。
  void emit("neobot:prefs", { ...prefs, enterkey: on ? "enter" : "cmdenter" });
});
document.querySelector<HTMLInputElement>("#s-stamps")?.addEventListener("change", (e) => {
  const on = (e.target as HTMLInputElement).checked;
  // 时间戳 pref 主窗读（thread.ts showStamps）；改完要主窗重渲才即时生效，
  // 故走 prefs 事件带 stamps 键（main.ts 监听到才 renderThread，⛔ 别全量重渲）。
  try { localStorage.setItem("ntos_pref_stamps", on ? "on" : "off"); } catch { /* 写失败不管 */ }
  void emit("neobot:prefs", { stamps: on ? "on" : "off" });
});
document.querySelectorAll<HTMLButtonElement>("#s-appearance button").forEach((b) => {
  b.onclick = () => {
    // system 走 applyDark 的 matchMedia 分支（main.ts:1808 已有，⛔ 不另起逻辑）。
    void emit("neobot:prefs", { ...prefs, dark: b.dataset["v"] ?? "light" });
  };
});
// prefs-state 回来后重绘三件套（paintCards 只管 CARD_KEY，不管这三组）。
// ⛔ 另一个 prefs-state 监听（上 308 行）管 assign+paintCards，两者各管一摊，不合并 ——
//   合并要动现有监听，风险大于一个多余监听的成本。
void listen<Prefs>("neobot:prefs-state", () => { paintChatTrio(); });

// ─── 桌宠区（2026-10-10，DSH pet 设置页对标）─────────────────────────
async function refreshPetSection(): Promise<void> {
  try {
    const st = await ntInvoke<{ enabled: boolean; active_pet: string; pet_size?: number | null }>("get_pet_status");
    const on = document.querySelector<HTMLInputElement>("#s-pet-on");
    if (on) on.checked = st.enabled;
    const size = String(Math.round(st.pet_size ?? 100));
    document.querySelectorAll<HTMLButtonElement>("#s-pet-size button").forEach((b) => {
      b.classList.toggle("on", b.dataset["v"] === size || (size !== "75" && size !== "150" && b.dataset["v"] === "100"));
    });
    const box = document.querySelector<HTMLElement>("#s-pet-list");
    if (box) {
      try {
        const pets = await ntInvoke<Array<{ id: string; name: string }>>("list_pets", { source: "codex" });
        box.innerHTML = pets.length === 0
          ? `<span class="v muted">无可用形象</span>`
          : pets.map((p) =>
              `<button class="chip-btn${p.id === st.active_pet ? " on" : ""}" data-pet="${p.id}">${p.name || p.id}</button>`,
            ).join(" ");
        box.querySelectorAll<HTMLButtonElement>("[data-pet]").forEach((b) => {
          b.onclick = async () => {
            try { await ntInvoke("set_active_pet", { id: b.dataset["pet"] ?? "" }); toast("已切换形象"); }
            catch (e) { toast(String(e).slice(0, 60), "err"); }
            void refreshPetSection();

// ─── 服务端备份（2026-10-10，DSH profile backup 对标：列表 + 删除；⛔ 无恢复命令，不谎称）─
async function refreshBackups(): Promise<void> {
  const box = document.querySelector<HTMLElement>("#s-backups");
  if (!box) return;
  try {
    const rows = await ntInvoke<Array<{ timestamp: string; path: string; size: number; include_credentials: boolean }>>("list_backups");
    box.innerHTML = rows.length === 0 ? `<li class="empty-note">暂无服务端备份</li>` : "";
    for (const r of rows) {
      const li = document.createElement("li");
      li.innerHTML =
        `<span class="ep-main"><span class="ep-name">${esc(r.timestamp)}</span>` +
        `<span class="ep-sub">${Math.max(1, Math.round(r.size / 1024))} KB${r.include_credentials ? " · 含密钥" : ""}</span></span>` +
        `<span class="ep-actions"><button class="chip-btn" data-bk="${esc(r.path)}">删除</button></span>`;
      box.appendChild(li);
    }
    box.querySelectorAll<HTMLButtonElement>("[data-bk]").forEach((b) => {
      b.onclick = () => {
        const path = b.dataset["bk"] ?? "";
        askConfirm(`删除备份 ${path}？`, async () => {
          try { await ntInvoke("delete_backup", { path }); toast("已删除"); }
          catch (e) { toast(String(e).slice(0, 60), "err"); }
          void refreshBackups();
        });
      };
    });
  } catch { box.innerHTML = `<li class="empty-note">备份不可读</li>`; }
}
void refreshBackups();

// ─── 定时任务（2026-10-10，DSH scheduler 对标：列表 + 新建 + 移除）──────
async function refreshRoutines(): Promise<void> {
  const box = document.querySelector<HTMLElement>("#s-rt-list");
  if (!box) return;
  try {
    const rows = await ntInvoke<Array<{ name: string; interval_secs: number; owner: string; failures: number; disabled: number; next_run_at: number; instruction: string }>>("neobot_routine_list");
    box.innerHTML = rows.length === 0 ? `<li class="empty-note">暂无定时任务</li>` : "";
    for (const r of rows) {
      const li = document.createElement("li");
      li.innerHTML =
        `<span class="ep-main"><span class="ep-name">${esc(r.name)}` +
        (r.disabled ? ` <span class="ep-state-off">（已停用）</span>` : "") +
        `</span><span class="ep-sub">每 ${Math.round(r.interval_secs / 60)} 分钟 · ${esc(r.instruction.slice(0, 40))}` +
        (r.failures > 0 ? ` · 失败 ${r.failures} 次` : "") + `</span></span>` +
        `<span class="ep-actions"><button class="chip-btn" data-rt="${esc(r.name)}">移除</button></span>`;
      box.appendChild(li);
    }
    box.querySelectorAll<HTMLButtonElement>("[data-rt]").forEach((b) => {
      b.onclick = () => {
        const name = b.dataset["rt"] ?? "";
        askConfirm(`移除定时任务 ${name}？`, async () => {
          try { await ntInvoke("neobot_routine_remove", { name }); toast("已移除"); }
          catch (e) { toast(String(e).slice(0, 60), "err"); }
          void refreshRoutines();
        });
      };
    });
  } catch { box.innerHTML = `<li class="empty-note">任务不可读</li>`; }
}
document.querySelector<HTMLButtonElement>("#s-rt-add")?.addEventListener("click", () => {
  const name = (document.querySelector<HTMLInputElement>("#s-rt-name")?.value || "").trim();
  const mins = Number((document.querySelector<HTMLInputElement>("#s-rt-interval")?.value || "").trim());
  const instr = (document.querySelector<HTMLInputElement>("#s-rt-instr")?.value || "").trim();
  if (!name || !instr || !(mins >= 15)) { toast("名字/话术必填，间隔≥15 分钟", "err"); return; }
  void (async () => {
    try {
      await ntInvoke("neobot_routine_register", { name, interval_secs: Math.round(mins * 60), instruction: instr, owner: "owner" });
      toast("已保存");
      (document.querySelector<HTMLInputElement>("#s-rt-name") ?? {} as HTMLInputElement).value = "";
      (document.querySelector<HTMLInputElement>("#s-rt-instr") ?? {} as HTMLInputElement).value = "";
    } catch (e) { toast(String(e).slice(0, 80), "err"); }
    void refreshRoutines();
  })();
});
void refreshRoutines();
          };
        });
      } catch { box.innerHTML = `<span class="v muted">形象不可读</span>`; }
    }
  } catch { /* 状态不可读就不画，保持读取中 */ }
}
document.querySelector<HTMLInputElement>("#s-pet-on")?.addEventListener("change", (e) => {
  const on = (e.target as HTMLInputElement).checked;
  void (async () => {
    try { await ntInvoke("set_pet_enabled", { enabled: on }); }
    catch (err) { toast(String(err).slice(0, 60), "err"); (e.target as HTMLInputElement).checked = !on; }
  })();
});
document.querySelectorAll<HTMLButtonElement>("#s-pet-size button").forEach((b) => {
  b.onclick = () => {
    void (async () => {
      try { await ntInvoke("set_pet_size", { size: Number(b.dataset["v"] ?? "100") }); }
      catch (err) { toast(String(err).slice(0, 60), "err"); }
      void refreshPetSection();
    })();
  };
});
void refreshPetSection();
// 存储用量（本地估算只读展示）。
(function paintStorage() {
  // 2026-09-29 修：settings.html 里**没有** `s-storage` 节点，`$()` 拿到 null，
  // 下面 `el.textContent =` 是 TypeError。原来它藏在 IIFE 里、且 try 只包住
  // localStorage 累加那一段，赋值在 try 之外 ——
  //   · 走 `navigator.storage.estimate()` 分支时，抛在 promise 回调里
  //     （unhandled rejection，症状轻，但存储用量永远不显示）；
  //   · 走 else 分支时**同步抛出**，整个 IIFE 中断 ⇒ 第 283 行往后的所有
  //     监听（`s-import` / `s-file` / 备份预览…）一个都绑不上，
  //     表现为「设置页有些按钮点了没反应」，而报错在控制台里、不在界面上。
  //
  // 这次不补 UI（用户没要求加存储面板），只让它**不可能炸**：没有宿主节点就
  // 直接返回。哪天要加这个读数，把 `<div id="s-storage">` 放进 settings.html
  // 就会自动生效。
  const el = document.getElementById("s-storage");
  if (!el) return;
  const fmt = (n: number) => n > 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`;
  let ls = 0;
  try { for (let i = 0; i < localStorage.length; i++) { const k = localStorage.key(i); if (k) ls += (localStorage.getItem(k) ?? "").length * 2; } } catch { ls = 0; }
  if (navigator.storage?.estimate) {
    navigator.storage.estimate().then((e) => { el.textContent = `本地 ${fmt(ls)} · 浏览器配额 ${fmt(e.quota ?? 0)}（已用 ${fmt(e.usage ?? 0)}）`; }).catch(() => { el.textContent = `本地 ${fmt(ls)}`; });
  } else {
    el.textContent = `本地 ${fmt(ls)}`;
  }
})();
void listen<string>("neobot:backup-data", (e) => {
  $("s-preview").textContent = e.payload.slice(0, 2000);
  syncPreview();
  const blob = new Blob([e.payload], { type: "application/json" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob); a.download = "neobot-backup.json"; a.click();
});
$("s-import").addEventListener("click", () => ($("s-file") as HTMLInputElement).click());
($("s-file") as HTMLInputElement).addEventListener("change", async (e) => {
  const f = (e.target as HTMLInputElement).files?.[0];
  if (!f) return;
  const text = await f.text();
  try {
    const j = JSON.parse(text) as { app?: string };
    if (j.app !== "neobot") { $("s-preview").textContent = "导入失败：非 neobot 备份"; return; }
  syncPreview();
  } catch { $("s-preview").textContent = "导入失败：JSON 解析失败"; return; }
  syncPreview();
  askConfirm("覆盖主窗口会话/队友/提示词库？", () => void emit("neobot:backup-import", { text }));
});
  // 导出备份: 发事件给主窗口（主窗口持有 SQLite 与附件, 导出串由它拼 —
  // 见 main.ts 的 `neobot:backup-export` 监听, 它回 `neobot:backup-data`）。
  // 2026-09-29 修: 这个按钮此前在 settings.html 里存在但**全前端零引用**,
  // 点了没反应; 收方一直就绪, 缺的只是这一行 emit。
  $("s-export")?.addEventListener("click", () => {
    void emit("neobot:backup-export", {});
  });
/** 备份预览框：只在真有内容时显示。
 *  它只由备份/导入事件写入, 启动时恒为空 —— 而一个空盒子会在「数据」段下面
 *  凭空多出一块灰框, 看着像界面坏了。 */
function syncPreview(): void {
  const el = $("s-preview") as HTMLElement;
  el.classList.toggle("hidden", el.textContent.trim().length === 0);
}
void syncPreview();

/**
 * 能力门控在启动时跑一次。
 *
 * ⛔ 之前这一行不存在 —— `applyCapabilityGates` 写好了、类型也过了，
 *    但**没人调用**，于是 rollup 把它当死代码 tree-shake 掉，产物里
 *    `querySelectorAll("[data-cap]")` 根本不存在。教训：
 *    「导出/写完 ≠ 接入」，而且这类失败**编译期完全静默**，
 *    只能靠在产物里 grep 标记来发现。
 */
void applyCapabilityGates();
void listen<string>("neobot:backup-done", (e) => { ($("s-preview") as HTMLElement).textContent = e.payload; syncPreview(); });
$("s-clear").addEventListener("click", () => {
  askConfirm("清空主窗口会话转录？（任务/审计不受影响）", () => void emit("neobot:msgs-clear", {}));
});

// ─── 模型管理 ───
// ─── 模型管理：第三方端点 + 引擎自检 + 模型池 ───
interface ProviderItem { name: string; base_url: string; key_env: string; model: string; enabled: boolean; }
/**
 * 能力门控 —— neobot/plugin/contract.ts。
 *
 * 宿主在这里**如实声明**自己有什么，界面不写 `if (isTauri)`。
 * 换来三件事：浏览器预览能跑、换宿主不动组件、以及「为什么这个功能不见了」
 * 有确定答案（`verdict.hint`），而不是让用户猜。
 */
const caps = new CapabilityRegistry();
caps.provideAll(defaultCapabilities(tauriHostKind()));

/**
 * ⭐ 后端命令级能力（2026-10-10）：宿主级能力（托盘/本地模型）之外，
 *   还有一类「后端有没有这个命令」。⛔ 调不存在的命令永远失败，
 *   与其让用户点一下吃一个报错 toast，不如**直接不显示那块**并说明原因。
 * ⛔ 清单与 `docs/architecture/NEOBOT-UI-CODEMAP-2026-10-10.md` 同源 ——
 *   后端重构落地加命令时，同步把这里的 supported 翻成 true。
 *   （⛔ 不要靠 try/catch 运行时探测：那等于拿用户点击做探针。）
 */
caps.provideAll([
  { id: "control-handover", label: "控制权交接", supported: true, reason: "2026-10-10 命令已接线" },
  { id: "provider-mgmt", label: "模型供应管理", supported: true, reason: "2026-10-10 命令已接线" },
  { id: "channel-mgmt", label: "频道管理", supported: true, reason: "2026-10-10 命令已接线" },
  { id: "task-queue", label: "任务队列", supported: true, reason: "2026-10-10 命令已接线" },
  { id: "doctor", label: "自检", supported: true, reason: "2026-10-10 命令已接线" },
]);

/**
 * ⭐⭐ 设置导航**从注册表渲染** —— 「万物皆插件」的第一个实例。
 *
 * ⛔ 以前导航是写死在 settings.html 里的 5 个 button：
 *   加一个面板要改 HTML，禁一个面板要注释 HTML，换宿主要求改两处。
 *   ⇒ 现在导航 = `registry.pluginsFor(宿主)` 按 `order` 排序渲染。
 *   加面板 = `plugins.ts` 加一条；禁面板 = `enabled: false`。
 *
 * ⛔ HTML 里仍保留 5 个 button 作**首屏占位**（JS 跑起来之前不白屏），
 *   JS 一跑就按注册表重建 —— 两者不一致时以注册表为准（并 console 告警）。
 */
{
  const kind = tauriHostKind();
  for (const p of SETTINGS_PLUGINS) caps.register(p);
  const nav = document.querySelector<HTMLElement>("#setnav");
  if (nav) {
    const panels = caps.pluginsFor(kind);
    const htmlCount = nav.querySelectorAll("button[data-tab]").length;
    if (htmlCount !== panels.length) {
      console.warn(`[plugins] 设置导航 HTML 有 ${htmlCount} 个，注册表有 ${panels.length} 个 —— 以注册表为准重建`);
    }
    nav.innerHTML = "";
    for (const p of panels) {
      const b = document.createElement("button");
      // ⛔ data-tab 必须等于 pane 的 id 后缀（`settings-` 前缀是命名空间）：
      //   切换逻辑按 `p.dataset["pane"] !== b.dataset["tab"]` 配对，错一位就全乱。
      const tab = p.id.replace(/^settings-/, "");
      b.dataset["tab"] = tab;
      b.textContent = p.name;
      b.title = p.summary;
      // ⭐ 图标走同一套 data-icon 注入（与 main.ts 的极简图标系统同源）。
      //   ⛔ settings 窗是独立 HTML，没有 main.ts 的注入 ⇒ 这里自己跑一遍。
      if (p.icon) b.dataset["icon"] = p.icon;
      nav.appendChild(b);
    }
    // 首个默认选中（与原来 HTML 里 class="on" 的第一个一致）。
    nav.querySelector<HTMLButtonElement>("button")?.classList.add("on");

  // ⭐ 设置内搜索：输入即过滤面板按钮；回车跳第一个命中并滚动+闪一下。
  //   ⛔ 结果与页面共用拼写 —— 按钮文本就是行标题，不另起一套关键词表
  //   （另起一套必漂：改了页面忘了改表，搜得到点不到）。
  // ⭐ 关键词表（lorca SettingsEntry.keywords：标题之外的寻路词）。
  //   ⛔ 只给导航按钮"放行"用，不高亮行 —— 行高亮只认行标签原文（唯一真源，不漂）。
  const KEYWORDS: Record<string, string> = {
    bots: "成员 接管 名字 头像 member handover",
    general: "主题 深色 浅色 字号 字体 备份 转录 晶体 回车 时间戳 外观 theme backup",
    providers: "模型 端点 key 密钥 第三方 推理 插件 model endpoint",
    usage: "token 消耗 额度 统计 cost",
  };
  // ⭐ reveal：滚动到首个命中并闪一下（lorca SettingsPaneViewController.reveal + FlashView）。
  function revealFirstHit(): void {
    const hit = document.querySelector<HTMLElement>("[data-pane]:not(.hidden) .hit");
    if (!hit) return;
    hit.scrollIntoView({ block: "center", behavior: "smooth" });
    hit.classList.remove("flash");
    // ⛔ 强迫回流（否则重复搜索同一词时 class 重加不触发动画）。
    void hit.offsetWidth;
    hit.classList.add("flash");
  }
  const q = document.querySelector<HTMLInputElement>("#setnav-q");
  q?.addEventListener("input", () => {
    const needle = q.value.trim().toLowerCase();
    nav.querySelectorAll<HTMLButtonElement>("button[data-tab]").forEach((b) => {
      const tab = b.dataset["tab"] ?? "";
      const hit = !needle
        || (b.textContent ?? "").toLowerCase().includes(needle)
        || (KEYWORDS[tab] ?? "").toLowerCase().includes(needle);
      b.classList.toggle("hidden", !hit);
    });
    // ⭐ 面板内命中高亮（2026-10-10）：只扫**可见**面板的行标签。
    //   ⛔ 隐藏面板的不扫 —— 高亮了用户也看不见，还污染切页后的状态。
    //   ⛔ 输入框/按钮文本不参与 —— 它们是可操作项，高亮等于催促误点。
    document.querySelectorAll<HTMLElement>("[data-pane]:not(.hidden)").forEach((pane) => {
      pane.querySelectorAll<HTMLElement>(".slabel, .sline, .page-title").forEach((el) => {
        const hit = !!needle && (el.textContent ?? "").toLowerCase().includes(needle);
        el.classList.toggle("hit", hit);
      });
    });
  });
  q?.addEventListener("keydown", (e) => {
    if (e.key !== "Enter") return;
    e.preventDefault();
    const first = nav.querySelector<HTMLButtonElement>("button[data-tab]:not(.hidden)");
    first?.click();
    // click 切页是同步（display 切换），reveal 紧跟即可（⛔ 不 setTimeout 猜时机）。
    revealFirstHit();
  });
  }
}

function tauriHostKind(): HostKind {
  // 只认「有没有 Tauri 运行时」，不认平台。
  const w = window as unknown as { __TAURI_INTERNALS__?: unknown };
  return w.__TAURI_INTERNALS__ ? "tauri" : "browser";
}

/** 把能力判定落到 DOM 上：不可用则整块隐藏，并给一句可读的说明。 */
function applyCapabilityGates(root: ParentNode = document): void {
  root.querySelectorAll<HTMLElement>("[data-cap]").forEach((el) => {
    const v = caps.verdict(el.dataset["cap"] ?? "");
    el.hidden = !v.visible;
    if (!v.visible) {
      const hint = el.querySelector<HTMLElement>("[data-cap-when='off']");
      if (hint) {
        hint.textContent = v.hint ?? "当前宿主不支持该功能";
        hint.hidden = false;
      }
    }
  });
}

async function refreshProviders(): Promise<void> {
  const box = $("s-prov-list");
  try {
    // 内置 neotrix 端点自动直连，不在此展示（池子自动聚合 + 自动刷新）。
    const rows = (await ntInvoke<ProviderItem[]>("neobot_providers")).filter((p) => p.name !== "neotrix");
    box.innerHTML = rows.length === 0 ? `<li class="empty-note">暂无自加端点 — 上面手动添加；neotrix 池自动在席</li>` : "";
    // 入场动画只演一次：模型池每 12s 自动刷，innerHTML 重建会让动画重放，
    // 列表于是每 12 秒闪一下。首绘后打标记，CSS 就不再匹配入场规则。
    box.classList.add("已入场");
      for (const p of rows) {
        const li = document.createElement("li");
        li.className = "ep-row";
        // 改版前是「名字 + 一长串 muted 文本 + 两个按钮」挤在一行，地址/模型/key
        // 全糊成一句。拆成两行：名字压住，次要信息降到 11px 并单行省略 ——
        // 长 URL 以前会把后面的按钮顶出可视区。
        // ⭐ StatusRow 式（lorca：12.5 medium 标题 + caption 副 + 状态色 + 右侧动作）。
        //   ⛔ 停用橙色（lorca problem 橙：需用户行动的状态）—— 一眼可扫。
        li.innerHTML =
          `<span class="ep-main">` +
          `<span class="ep-name">${esc(p.name)}` +
          (p.enabled ? "" : ` <span class="ep-state-off">（已停用）</span>`) +
          `</span>` +
          `<span class="ep-sub">${esc(p.base_url)}` +
          (p.model ? ` · ${esc(p.model)}` : "") +
          (p.key_env ? ` · key:$${esc(p.key_env)}` : "") +
          `</span></span>` +
          `<span class="ep-state">${p.enabled ? "就绪" : "停用"}</span>` +
          `<span class="ep-actions">` +
          `<button class="chip-btn" data-tg="${esc(p.name)}">${p.enabled ? "停用" : "启用"}</button>` +
          `<button class="chip-btn" data-rmprov="${esc(p.name)}">移除</button>` +
          `</span>`;
        box.appendChild(li);
      }
      // 计数徽标：让「已添加端点」这一块能一眼看出规模。
      $("s-prov-count").textContent = rows.length === 0 ? "无" : `${rows.length} 个`;
    box.querySelectorAll<HTMLButtonElement>("[data-tg]").forEach((b) => {
      b.onclick = async () => {
        const cur = rows.find((r) => r.name === b.dataset["tg"]);
        // `?? ""` 是纯类型收窄：`[data-tg]` 选择器已保证该属性存在，运行时不改。
        try { await ntInvoke("neobot_provider_toggle", { name: b.dataset["tg"] ?? "", enabled: !cur?.enabled }); toast("已切换"); }
        catch (e) { toast(`失败：${String(e).slice(0, 60)}`); }
        void refreshProviders();
      };
    });
    box.querySelectorAll<HTMLButtonElement>("[data-rmprov]").forEach((b) => {
      b.onclick = () => {
        const name = b.dataset["rmprov"] ?? "";
        askConfirm(`移除端点 ${name}？`, async () => {
          try { await ntInvoke("neobot_provider_remove", { name }); toast("已移除"); }
          catch (e) { toast(`失败：${String(e).slice(0, 60)}`); }
          void refreshProviders();
        });
      };
    });
  } catch {
    box.innerHTML = `<li class="empty-note">端点加载失败</li>`;
    $("s-prov-count").textContent = "—";
  }
}
$("s-prov-add").addEventListener("click", async () => {
  const name = (($("s-prov-name") as HTMLInputElement).value || "").trim();
  const baseUrl = (($("s-prov-base") as HTMLInputElement).value || "").trim();
  // 输入时顺手回答「这个 URL 会不会走代理」。`neobot_web_proxy_for` 无后端，
  // 调用点 catch 显示"判定失败"（诚实降级；门 HONEST 集有名）。
  if (!name || !baseUrl) { toast("名字和地址必填"); return; }
  try {
    await ntInvoke("neobot_provider_add", {
      name,
      baseUrl,
      keyEnv: (($("s-prov-key") as HTMLInputElement).value || "").trim(),
      model: (($("s-prov-model") as HTMLInputElement).value || "").trim(),
    });
    toast("已保存");
  } catch (e) { toast(`失败：${String(e).slice(0, 80)}`); }
  void refreshProviders();
});
// 刷新按钮：文字包进 .btn-label，转圈时用 .btn-ico-wrap **替换**它
// （与主窗口 .btn busy 同一约定：图标位被替换，不是叠加）。
// 此前点下去毫无反馈，而模型池每 12s 自动刷一次 —— 用户分不清
// 「正在拉」和「拉空了」，于是反复点按钮。
document.querySelectorAll<HTMLElement>(".btn-ico-wrap").forEach((w) => {
  const host = w.closest("button");
  if (host) w.innerHTML = icon("refresh", 14);
});
/** 刷新中：转圈 + 禁用，防止连点。 */
function withBusy(id: string, fn: () => Promise<void>): Promise<void> {
  const b = $(id) as HTMLButtonElement;
  b.classList.add("is-busy");
  b.disabled = true;
  return fn().finally(() => {
    b.classList.remove("is-busy");
    b.disabled = false;
  });
}
$("s-models").addEventListener("click", () => void withBusy("s-models", refreshModels));
// 模型池自动刷新（模型页可见时 12s 一轮；串行 guard 防重叠）。
let modelsRefreshing = false;
async function autoRefreshModels(): Promise<void> {
  const pane = document.querySelector<HTMLElement>('[data-pane="providers"]');
  if (!pane || pane.classList.contains("hidden") || modelsRefreshing) return;
  modelsRefreshing = true;
  try {
    await refreshModels();
    await refreshProviders();
  } finally {
    modelsRefreshing = false;
  }
}
setInterval(() => void autoRefreshModels(), 12_000);
async function refreshModels(): Promise<void> {
  const box = $("s-model-list");
  try {
    const rows = await ntInvoke<Array<{ id: string; owner: string; source: string }>>("neobot_models");
    box.innerHTML = rows.length === 0 ? `<li class="empty-note">模型池为空（端点不可达或未配置）</li>` : "";
      // 截断了也要说清, 否则「30 条」显示成 20 条看着像 bug
      box.classList.add("已入场");
      $("s-model-count").textContent =
        rows.length === 0 ? "无" : rows.length > 20 ? `20 / ${rows.length}` : `${rows.length} 个`;
    for (const m of rows.slice(0, 20)) {
      const li = document.createElement("li");
      li.innerHTML = `<b>${esc(m.id)}</b> <span class="muted">${esc(m.owner)} · ${esc(m.source)}</span>`;
      box.appendChild(li);
    }
  } catch {
    box.innerHTML = `<li class="empty-note">需 HTTP 引擎（NEOBOT_* env）</li>`;
    $("s-model-count").textContent = "—";
  }
}

// ─── 启动：导航图标 + 数据 ───
void refreshProviders();
interface CoreStatus {
  paired: boolean; online: boolean; model: string; detail: string;
  base_url?: string; models?: number; latency_ms?: number;
  crystal_version?: string; tool_count?: number;
}
void (async () => {
  try {
    const s = await ntInvoke<CoreStatus>("neobot_core_status");
    if (!s.paired) {
      $("s-engine").textContent = "本地回显（未嵌入晶体核心）";
    } else {
      // 只显示名称。原实现拼 `模型 · 晶体 X · 工具 N · detail`，而 detail 是
      // 后端错误原文（如 `engine 'pool:neotrix': http://127.0.0.1:3000/v1/models:
      // Connection refused`）—— 把整行撑成一段错误栈，用户要的信息只是
      // "现在用哪个模型"。诊断细节在灵魂/诊断面板里有完整版，不挤在这行。
      // 名称为空（后端没给）时回落 detail，宁可显示原始串也不显示空白。
      $("s-engine").textContent = s.model.trim() || s.detail || "未知模型";
    }
  } catch {
    try {
      const out = await ntInvoke<string>("neobot_doctor");
      const m = /engine=(\S(?:.*?\S)?) tasks=/.exec(out);
      if (m) $("s-engine").textContent = m[1];
    } catch { /* 忽略 */ }
  }
})();
document.querySelectorAll<HTMLButtonElement>("#setnav button").forEach((b) => {
  const name = b.dataset["icon"] as "user" | "sliders" | "chart" | "globe" | "info";
  b.insertAdjacentHTML("afterbegin", icon(name, 15));
});
void refreshMembers();
void refreshControl();
void (async () => { try { await ntInvoke("neobot_doctor"); } catch { /* 忽略 */ } })();

// ─── 晶体：重载池子 + capabilities 特性小字（调不到隐藏整行，无声降级） ───
document.getElementById("s-reload")?.addEventListener("click", async () => {
  try {
    const msg = await ntInvoke<string>("neobot_core_reload");
    toast(typeof msg === "string" && msg ? msg.slice(0, 90) : "池子已重载");
  } catch (e) { toast(`重载失败：${String(e).slice(0, 80)}`, "err"); }
});
void (async () => {
  try {
    const caps = await ntInvoke<{ features?: Record<string, boolean> | string[] }>("neobot_core_capabilities");
    const feats = caps.features;
    let text = "";
    if (Array.isArray(feats)) text = feats.join(" · ");
    else if (feats && typeof feats === "object") {
      text = Object.entries(feats).filter(([, v]) => v).map(([k]) => k).join(" · ");
    }
    const el = document.getElementById("s-caps");
    if (el) el.textContent = text || "—";
  } catch {
    document.getElementById("s-crystal-card")?.classList.add("hidden");
    document.getElementById("s-crystal-label")?.classList.add("hidden");
  }
})();


// ─── IM 渠道（吸收 dsh-im 的多渠道接入；凭证只存环境变量名） ───
//
// 三条界律：
// 1. **前端永远不碰 token 值**。这里只有 `token_env`（变量名）；
// 2. 访问模式的 fail-closed 要**说给人听** —— 「白名单 + 空名单 = 全拒」
//    反直觉，界面上必须写明，否则用户会以为机器人对所有人开放；
// 3. 「收一轮」是手动动作，不在后台偷偷轮询。

interface ChannelItem {
  id: string; title: string; enabled: boolean;
  access_mode: string; poll_secs: number; available: boolean;
}
interface ChannelBotItem {
  channel: string; bot_id: string; alias: string; token_env: string;
  conversation_id: string | null; model: string; allow_list: string[];
  access_mode: string; last_seen: string | null;
}

// 本文件是独立窗口入口，没从 core 引入 `$`；自带一个带泛型的取值器。
const $ch = <T extends HTMLElement = HTMLElement>(id: string): T | null =>
  document.getElementById(id) as T | null;
let chSelected = "";

const MODE_TEXT: Record<string, string> = {
  open: "开放 · 谁都能用",
  allow: "白名单 · 只放行名单内（名单为空 = 谁都不放行）",
  dm_only: "仅私聊 · 群消息一律不理",
};

function paintChannels(rows: ChannelItem[]): void {
  const list = $ch("ch-list");
  if (!list) return;
  if (!chSelected && rows.length) chSelected = rows[0].id;
  list.innerHTML = rows.length === 0
    ? '<li class="muted">没有渠道</li>'
    : rows.map((row) => `<li class="rowline">
        <span class="k">${esc(row.title)}</span>
        <span class="muted">${esc(MODE_TEXT[row.access_mode] ?? row.access_mode)}</span>
        <button class="btn" data-ch="${esc(row.id)}">${chSelected === row.id ? "● " : ""}选</button>
        <button class="btn" data-ch-toggle="${esc(row.id)}" data-on="${row.enabled ? "1" : "0"}">${row.enabled ? "停用" : "启用"}</button>
      </li>`).join("");
  const current = rows.find((row) => row.id === chSelected);
  const hint = $ch("ch-mode-hint");
  if (hint && current) hint.textContent = MODE_TEXT[current.access_mode] ?? current.access_mode;
}

async function refreshChannels(): Promise<void> {
  try {
    paintChannels(await ntInvoke<ChannelItem[]>("neobot_channels"));
    await refreshBots();
  } catch (e) {
    const list = $ch("ch-list");
    if (list) list.innerHTML = `<li class="muted">读取失败：${esc(String(e).slice(0, 80))}</li>`;
  }
}

async function refreshBots(): Promise<void> {
  const list = $ch("ch-bot-list");
  if (!list) return;
  if (!chSelected) { list.innerHTML = '<li class="muted">先选一个渠道</li>'; return; }
  try {
    const rows = await ntInvoke<ChannelBotItem[]>("neobot_channel_bots", { channel: chSelected });
    list.innerHTML = rows.length === 0
      ? '<li class="muted">这个渠道下还没有机器人</li>'
      : rows.map((b) => `<li class="rowline">
          <span class="k">${esc(b.alias || b.bot_id)}</span>
          <span class="mono muted">${esc(b.bot_id)}</span>
          <span class="muted">${esc(b.token_env || "（未设 token 变量）")}</span>
          <span class="muted">${b.allow_list.length ? `白名单 ${b.allow_list.length} 人` : "名单空"}</span>
          <span class="muted">${b.last_seen ? `最近 ${esc(b.last_seen.slice(0, 19))}` : "从未收发"}</span>
          <button class="btn" data-alias="${esc(b.bot_id)}">改别名</button>
          <button class="btn danger" data-rm="${esc(b.bot_id)}">摘掉</button>
        </li>`).join("");
  } catch (e) {
    list.innerHTML = `<li class="muted">读取失败：${esc(String(e).slice(0, 80))}</li>`;
  }
}

function wireChannels(): void {
  $ch("ch-refresh")?.addEventListener("click", () => void refreshChannels());
  $ch("ch-bot-add")?.addEventListener("click", async () => {
    if (!chSelected) { toast("先选一个渠道", "err"); return; }
    const botId = $ch<HTMLInputElement>("ch-bot-id")?.value.trim() ?? "";
    if (!botId) { toast("填一下 bot id", "err"); return; }
    const tokenEnv = $ch<HTMLInputElement>("ch-token-env")?.value.trim() ?? "";
    try {
      await ntInvoke("neobot_channel_bot_upsert", {
        channel: chSelected,
        botId,
        tokenEnv,
        model: $ch<HTMLInputElement>("ch-model")?.value.trim() ?? "",
        allowList: $ch<HTMLInputElement>("ch-allow")?.value.trim() ?? "",
        conversationId: null,
      });
      toast("已保存绑定");
      await refreshBots();
    } catch (e) { toast(String(e), "err"); }
  });
  $ch("ch-probe")?.addEventListener("click", async () => {
    if (!chSelected) { toast("先选一个渠道", "err"); return; }
    const status = $ch("ch-status");
    if (status) status.textContent = "探活中…";
    try {
      const h = await ntInvoke<{ ok: boolean; detail: string; info: string; failures: number }>(
        "neobot_channel_probe", { channel: chSelected },
      );
      if (status) {
        status.textContent = h.ok
          ? `在线 ${h.info}`
          : `不通：${h.detail.slice(0, 90)}${h.failures >= 3 ? `（连续失败 ${h.failures} 次，多半是 token 或网络）` : ""}`;
      }
    } catch (e) { if (status) status.textContent = String(e).slice(0, 90); }
  });
  // 列表里的行内按钮（事件委托，因为列表是重绘的）
  $ch("ch-list")?.addEventListener("click", async (ev) => {
    const t = ev.target as HTMLElement;
    const sel = t.closest<HTMLElement>("[data-ch]");
    if (sel) { chSelected = sel.dataset["ch"] ?? ""; await refreshChannels(); return; }
    const tg = t.closest<HTMLElement>("[data-ch-toggle]");
    if (tg) {
      try {
        // `?? ""` 是纯类型收窄：`[data-ch-toggle]` 选择器已保证该属性存在，运行时不改。
        await ntInvoke("neobot_channel_toggle", { id: tg.dataset["chToggle"] ?? "", enabled: tg.dataset["on"] !== "1" });
        await refreshChannels();
      } catch (e) { toast(String(e), "err"); }
    }
  });
  $ch("ch-bot-list")?.addEventListener("click", async (ev) => {
    const t = ev.target as HTMLElement;
    const al = t.closest<HTMLElement>("[data-alias]");
    if (al) {
      const next = window.prompt("别名（留空 = 用平台原名）", "");
      if (next === null) return;
      try {
        await ntInvoke("neobot_channel_bot_alias", { channel: chSelected, botId: al.dataset["alias"] ?? "", alias: next });
        await refreshBots();
      } catch (e) { toast(String(e), "err"); }
      return;
    }
    const rm = t.closest<HTMLElement>("[data-rm]");
    if (rm) {
      if (!window.confirm("摘掉这个机器人？（它的会话与历史保留）")) return;
      try {
        await ntInvoke("neobot_channel_bot_remove", { channel: chSelected, botId: rm.dataset["rm"] ?? "" });
        await refreshBots();
      } catch (e) { toast(String(e), "err"); }
    }
  });
}

// ─── 端点代理提示（`neobot_web_proxy_for`）───
// 为什么挂在输入框上而不是保存时: 代理规则配错是"连不上但看不出为什么"的头号原因，
// 而这个判定是纯函数、零成本，等用户填完再问等于把一个能提前发现的错留到提交后。
{
  const base = $("s-prov-base") as HTMLInputElement | null;
  const out = $("s-prov-proxy");
  if (base && out) {
    const ask = async () => {
      const url = (base.value || "").trim();
      if (!url) { out.textContent = ""; return; }
      try {
        const via = await ntInvoke<string | null>("neobot_web_proxy_for", { url });
        // null = 不走代理（直连）。要显示出来而不是留空: "不显示"和"还没填"长得
        // 一件事，用户会以为功能没生效。
        out.textContent = via ? `经代理 ${via}` : "直连（不走代理）";
      } catch (e) {
        out.textContent = `代理判定失败：${String(e).slice(0, 80)}`;
      }
    };
    base.addEventListener("input", () => void ask());
    base.addEventListener("blur", () => void ask());
  }
}

wireChannels();
void refreshChannels();

// ─── 本地推理面板 ───
// 放在最后：它自带 4s 轮询，挂在别的 section 之后不影响其余部分的初始化顺序。
// 卸载函数留着（热重载时清定时器）；设置窗口是长驻的，正常生命周期里不会被调。
const unmountLlama = mountLlamaPanel();
window.addEventListener("beforeunload", () => unmountLlama());

/**
 * ⭐ 用量区 —— 读 `neobot_usage_summary`，⛔ 不猜价格。
 *
 * ⛔⛔ 后端只给 token 数，不给金额 ⇒ 界面**只显示 token**，不换算成钱。
 *   换算需要单价表，而单价随模型/时间变 —— 写死一个单价就是**编数字**。
 *   （openmuse 的 finance 面板有单价表才敢显示金额；我们没有，就不显示。）
 *
 * ⛔ 空账本（requests=0）显示「还没有用量」，⛔ 不显示一排 0 ——
 *   0 请求和「读失败」在视觉上一样，都会让用户以为坏了。
 */
async function refreshUsage(): Promise<void> {
  const body = document.querySelector<HTMLElement>("#usage-body");
  const note = document.querySelector<HTMLElement>("#usage-note");
  if (!body) return;
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    const r = await invoke<{
      days: number; input: number; cached: number; written: number;
      output: number; requests: number; tokens: number;
    }>("neobot_usage_summary", { days: 30 });
    if (!r || r.requests === 0) {
      body.innerHTML = `<div class="sline"><span class="k">状态</span><span class="v">还没有用量</span></div>`;
      if (note) note.textContent = "跑过一轮对话后，这里会显示 token 消耗。";
      return;
    }
    const fmt = (n: number): string => n >= 1000 ? `${(n / 1000).toFixed(1)}k` : `${n}`;
    body.innerHTML =
      `<div class="sline"><span class="k">近 ${r.days} 天请求</span><span class="v mono">${r.requests}</span></div>` +
      `<div class="sline"><span class="k">输入 token</span><span class="v mono" role="meter" aria-valuenow="${r.input}" aria-valuemin="0" aria-valuemax="${r.tokens || 1}" aria-label="输入 token">${fmt(r.input)}</span></div>` +
      `<div class="sline"><span class="k">输出 token</span><span class="v mono" role="meter" aria-valuenow="${r.output}" aria-valuemin="0" aria-valuemax="${r.tokens || 1}" aria-label="输出 token">${fmt(r.output)}</span></div>` +
      `<div class="sline"><span class="k">合计</span><span class="v mono">${fmt(r.tokens)}</span></div>`;
    if (note) note.textContent = "";
  } catch (e) {
    // ⛔ 读失败必须说出来：静默留「读取中…」等于撒谎（其实已经失败了）。
    body.innerHTML = `<div class="sline"><span class="k">状态</span><span class="v" style="color:var(--coral)">读不到用量数据</span></div>`;
    if (note) note.textContent = `原因：${String(e).slice(0, 80)}`;
  }
}
// 切到用量页时才拉（⛔ 不在启动时拉 —— 设置窗可能一次都不开，白白多一次 IPC）。
document.querySelector<HTMLButtonElement>('#setnav button[data-tab="usage"]')?.addEventListener("click", () => {
  void refreshUsage();
});

/**
 * ⭐ 免费模型插件安装按钮（⛔ 当前必失败 —— 后端无安装命令）。
 * ⛔ 但按钮必须在：用户要能看到"有这么个东西，但装不上"，
 *   而不是"根本不知道有"。点了明确告知原因 + 指向 Code Map。
 */
document.getElementById("plugin-freemodel-install")?.addEventListener("click", () => {
  toast("插件安装暂不支持：后端重构中（见 NEOBOT-UI-CODEMAP 缺口清单）", "err");
});
