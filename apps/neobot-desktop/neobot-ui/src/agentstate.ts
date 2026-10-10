/**
 * Agent 状态 + 状态药丸。**这里没有形象插画。**
 *
 * # 为什么从 `moodball.ts` 拆出来（2026-09-29）
 *
 * 原来的 `moodball.ts` 是**两件不相干的事挤在一个文件**里：
 *   ① 170 行水母插画（`JELLY_FULL` / `JELLY_SMALL` / `BELL_*` / `DEFS`）；
 *   ② 一个 6 态状态机（idle/think/done/error/wait/offline）驱动头下那颗状态药丸。
 *
 * 形象改山海、水母从界面撤下后，① 整块作废；但 ② **还在用** ——
 * `setState` 有 10 处调用点（跑轮/收尾/出错/等待），`initStatusPill` 负责首帧。
 * 所以**不能整文件删**：删了会连带打掉一颗正在工作的药丸。
 *
 * 拆开之后文件里只剩状态机，名字也跟着改 —— 叫 `moodball` 却一个水母都没有，
 * 是比留着插画更糟的误导（同一个理由，`jelly-mono.svg` 也改名成了 `mark-mono.svg`）。
 *
 * 顺带删掉三个**零调用**的导出：`repaintMarks` / `currentState` / `currentStateLabel`
 * —— 「导出 ≠ 调用」这三个是真的没人用，不是留给以后的。
 */
export type AgentState = "idle" | "think" | "done" | "error" | "wait" | "offline";

/** 在线态 → 状态点（列表缩略用）。 */
export function stateForPresence(presence: string): "idle" | "offline" {
  return presence === "off" ? "offline" : "idle";
}

interface DotMeta { cls: string; label: string; }
const DOT: Record<AgentState, DotMeta> = {
  idle: { cls: "", label: "空闲" },
  think: { cls: "think", label: "思考中" },
  done: { cls: "done", label: "完成" },
  error: { cls: "error", label: "出错" },
  wait: { cls: "wait", label: "等待外部" },
  offline: { cls: "offline", label: "离线" },
};

let state: AgentState = "idle";
let doneTimer: ReturnType<typeof setTimeout> | null = null;

/** 状态药丸文案（头下那行 `Computer · take control ●` 的位置）。 */
const PILL_TEXT: Record<AgentState, string> = {
  idle: "空闲",
  think: "思考中",
  done: "完成",
  error: "出错",
  wait: "等待外部",
  offline: "离线",
};

/** 切换状态。`done` 3s 自动回 idle —— 完成提示不该常驻。 */
export function setState(next: AgentState): void {
  state = next;
  if (doneTimer) { clearTimeout(doneTimer); doneTimer = null; }
  if (next === "done") {
    doneTimer = setTimeout(() => { paint(); state = "idle"; paint(); }, 3000);
  }
  paint();
}

/**
 * 把当前状态刷到状态药丸上。
 *
 * 原来这里还顺带刷 `.mark` 容器里的状态点和 title —— 那是水母标记的一部分，
 * 标记撤下后 `.mark` 在界面上**一个宿主都没有**了，那半个函数已经是死代码。
 */
function paint(): void {
  const meta = DOT[state];
  const pill = document.getElementById("status-pill");
  if (pill) {
    pill.className = `status-pill${meta.cls ? " " + meta.cls : ""}`;
    const text = document.getElementById("status-text");
    if (text) text.textContent = PILL_TEXT[state];
  }
}

/** 药丸与圆点的初值（启动时调一次，避免首帧空白药丸）。 */
export function initStatusPill(): void { paint(); }
