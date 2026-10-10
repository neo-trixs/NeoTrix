/**
 * `llamacpp.ts` — 本地推理控制面板（设置页的「本地模型」section）。
 *
 * ## 为什么单列一个模块而不是塞进 settings.ts
 *
 * settings.ts 已 610 行、七八个 section，各自有刷新/事件/错误处理。加这一块
 * 之前先看它长什么样：`refreshX()` + `$("s-xxx")` + `chip-btn` + `toast`。照抄那个
 * 形状能少一轮「为什么这个文件风格和别处不一样」的心智负担 —— 但它会再涨 150 行，
 * 而本块有独立的状态机（可达性 → 模型列表 → 启停 → 换模，四态互相牵制），
 * 和别的 section 没什么共享。拆出来让 settings.ts 只留一个 `mountLlamaPanel()` 调用。
 *
 * ## 三个状态，不是两个
 *
 * 常见的写法只有「运行中 / 未运行」两态。这里是三态，少了中间那态 UI 就会说谎：
 *
 *   running      端点可达，且报得出当前模型
 *   up-no-model  端点可达，但读不到当前模型（服务刚起、还没加载完）
 *   down         端点不可达
 *
 * ## 换模型是破坏性操作
 *
 * `neobot_llamacpp_swap` 内部是「停 → 重启」。服务在跑时点它，当前会话会断。
 * 所以走 `askConfirm` 而不是直接调 —— settings.ts 里 `neobot_control_release`
 * 也是这么处理的。
 */

import { ntInvoke } from "./invoke";

// ── 与后端 DTO 对齐 ────────────────────────────────────────────
// 字段名逐个抄自 `nt_commands/nt_cmd_llamacpp.rs`，改那边要改这里。
// 不用 `any`：DTO 字段拼错在 tsc 就该红，而不是运行时拿到 undefined。

interface LlamaHealth {
  reachable: boolean;
  base_url: string;
  port: number;
  model: string | null;
  ctx_size: number;
  reasoning: string;
}

interface LlamaModel {
  name: string;
  path: string;
  size_gb: number;
  param_b: number | null;
  selected: boolean;
}

interface LlamaState {
  running: boolean;
  base_url: string;
  port: number;
  ctx_size: number;
  model: string | null;
  models: LlamaModel[];
  search_dirs: string[];
}

/** 三态，不是四态。 */
type Status = "running" | "up-no-model" | "down";

const $ = (id: string) => document.getElementById(id) as HTMLElement;

function esc(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/** 与 settings.ts 同名同签名 —— 那边的 toast 是设置窗口内的，跨模块复用会耦合。 */
function toast(text: string, kind: "ok" | "err" = "ok"): void {
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.textContent = text;
  document.body.appendChild(el);
  setTimeout(() => el.remove(), 3200);
}

/**
 * 按钮禁用时给的解释。**必须说清为什么**，不能只把按钮变灰 ——
 * 一个不给理由的灰按钮是 UI 里最招人烦的东西之一。
 */
function whyDisabled(s: Status): string {
  switch (s) {
    case "running": return "服务在跑，换模型会先停后启（会断当前会话）";
    case "up-no-model": return "服务在跑但还没报出当前模型，稍等一下再试";
    case "down": return "服务没起，点「启动」；若报找不到 llama-server，装一个：brew install llama.cpp";
  }
}

/**
 * 三态判定。
 *
 * **没有**「没装 llama-server」这一态 —— health 只报端点可达性，扫到模型也只说明
 * 盘上有货，两者都区分不出「二进制不存在」和「服务没起」。我起初写了第四态并
 * 靠"扫得到模型"来推断，那是错的：盘上有模型、服务没起是**最常见**的情形，
 * 把它误标成"没装二进制"会对着一个装得好好的机器说"请安装 llama.cpp"。
 *
 * 真正的判据在 `neobot_llamacpp_start` 的错误里（它已经带 brew 提示），
 * 让那条错误直接显示给用户，比在这里猜一个假状态诚实。
 */
function deriveStatus(h: LlamaHealth | null): Status {
  if (!h || !h.reachable) return "down";
  return h.model ? "running" : "up-no-model";
}

const STATUS_TEXT: Record<Status, string> = {
  running: "运行中",
  "up-no-model": "已启动，尚无模型",
  down: "未运行",
};

/**
 * 状态点颜色 —— 改版前「运行中」和「未运行」是两段**同样灰**的文字，
 * 只能逐字读。点色是第二通道：扫一眼就知道服务在不在，且色盲用户读文字不丢信息。
 */
const STATUS_DOT: Record<Status, string> = {
  running: "sdot on",
  "up-no-model": "sdot busy",
  down: "sdot",
};

/** 挂载。返回卸载函数，便于热重载时清掉定时器。 */
export function mountLlamaPanel(): () => void {
  let busy = false;
  let poll: number | undefined;

  async function refresh(): Promise<void> {
    // health 和 state 各自探活；并发发起，别串行等。
    // 三个命令各司其职, 不拿一个命令的返回值顶替另一个:
    //   health → 端点可达性 / ctx / reasoning
    //   state  → 运行态 + 搜索目录
    //   models → 模型列表 + selected 标记
    // 早先图省事用 `state.models` 当列表, 结果 `neobot_llamacpp_models` 注册着、
    // 类型表有条目、前端却零调用 —— `every_llamacpp_command_has_a_ui_entry_point`
    // 那道门当场把它抓了出来。专用命令存在的理由就是它比 state 多了 `selected`。
    const [hRes, sRes, mRes] = await Promise.all([
      ntInvoke<LlamaHealth>("neobot_llamacpp_health").catch(() => null),
      ntInvoke<LlamaState>("neobot_llamacpp_state").catch(() => null),
      ntInvoke<LlamaModel[]>("neobot_llamacpp_models").catch(() => null),
    ]);
    const health = hRes;
    const state = sRes;
    const models = mRes ?? state?.models ?? [];
    const status = deriveStatus(health);

    // ── 状态行：分行展示，不再是一整串 · 连接 ──
    //
    // 原来是一行 `运行中 · <模型> · ctx · reasoning · base_url`，模型名一长
    // （Qwen3.5-9B-The-Defiant-Fable-…）就把整行撑爆，后面全被挤出可视区。
    // 改成三行结构化：状态 / 模型 / 参数。每行独立，超长自己省略。
    const statusEl = $("llama-status");
    if (status === "running" && health) {
      statusEl.innerHTML =
        `<div class="llama-row"><span class="dot on"></span><b>运行中</b>` +
        `<span class="muted">${esc(health.base_url)}</span></div>` +
        `<div class="llama-row llama-model"><b title="${esc(health.model ?? "")}">${esc(shortModelName(health.model ?? ""))}</b></div>` +
        `<div class="llama-row muted">ctx ${health.ctx_size} · reasoning ${esc(health.reasoning)}</div>`;
    } else {
      statusEl.innerHTML =
        `<span class="${STATUS_DOT[status]}"></span> ${STATUS_TEXT[status]}`;
    }

    // ── 模型列表 ──
    const box = $("llama-models");
    box.innerHTML = models.length === 0
      ? `<li class="empty-note">没有扫描到权重。${esc(NO_MODEL_HINT)}</li>`
      : "";
    // 计数徽标：三块列表里这块原本最没有存在感（改版前连标题都没有）
    box.classList.add("已入场");   // 入场动画只演一次，见 settings.css
    const cnt = $("llama-count");
    if (cnt) cnt.textContent = models.length === 0 ? "无" : `${models.length} 个`;
    // 同名模型计数：同名出现 ≥2 次才显示目录后缀，避免每个都挂路径。
    const nameCount = new Map<string, number>();
    for (const m of models) nameCount.set(m.name, (nameCount.get(m.name) ?? 0) + 1);
    for (const m of models) {
      const li = document.createElement("li");
      const running = status === "running" && health?.model === m.name;
      const isMmproj = isVisionEncoder(m.name);
      // mmproj 是视觉编码器不是 LLM：给"换用"等于让用户点一个必炸的按钮。
      // 显示为"视觉编码器"徽标，无 swap 入口（后端 scan 照样扫到它，前端负责降级展示）。
      // 命名约定 `mmproj-*` 是 llama.cpp 生态通用前缀，不是本仓自创，见注释。
      const disabled = busy || (running && status === "running") || isMmproj;
      // 同名多份（真两份拷贝，后端已按 inode 去重，同名即不同文件）才挂目录后缀。
      const dirSuffix =
        (nameCount.get(m.name) ?? 0) > 1 ? ` <span class="muted">(${esc(shortDir(m.path))})</span>` : "";
      li.innerHTML =
        `<b title="${esc(m.name)}">${esc(shortModelName(m.name))}</b>${dirSuffix} ` +
        `<span class="muted">${formatSize(m.size_gb)}${m.param_b ? ` · ${m.param_b}B` : ""}` +
        `${isMmproj ? ` · <span class="llama-badge">视觉编码器</span>` : ""}` +
        `${m.selected ? " · 当前" : ""}${running ? " · 在服务" : ""}</span>` +
        (isMmproj
          ? ` <span class="muted" title="mmproj 是视觉编码器，随主模型自动加载，不可单独换用">不可单独换用</span>`
          : ` <button class="chip-btn" data-swap="${esc(m.name)}"${disabled ? " disabled" : ""}>` +
            `${running ? "在服务中" : "换用"}</button>`);
      box.appendChild(li);
    }

    // ── 按钮可用性 ──
    const startBtn = $("llama-start") as HTMLButtonElement;
    const stopBtn = $("llama-stop") as HTMLButtonElement;
    // 端点已通时「启动」没意义（点了只会回一句"已在运行"），但**不禁用**它 ——
    // 幂等命令重复点无害，而一个忽然变灰的按钮会让人怀疑自己刚才点错了什么。
    startBtn.disabled = busy || status === "running";
    stopBtn.disabled = busy || status !== "running";
    $("llama-hint").textContent = whyDisabled(status);
  }

  async function run<T>(label: string, fn: () => Promise<T>): Promise<void> {
    if (busy) return;
    busy = true;
    $("llama-hint").textContent = `${label}中…`;
    try {
      const msg = await fn();
      if (typeof msg === "string" && msg) toast(msg);
    } catch (e) {
      toast(`${label}失败：${String(e).slice(0, 120)}`, "err");
    } finally {
      busy = false;
      await refresh();
    }
  }

  $("llama-start").addEventListener("click", () => {
    void run("启动", () => ntInvoke<string>("neobot_llamacpp_start", { model: null }));
  });
  $("llama-stop").addEventListener("click", () => {
    // stop 会杀掉服务。可能是别的窗口起的，所以确认一次。
    if (!confirm("停止本地推理服务？当前用它的会话会断。")) return;
    void run("停止", () => ntInvoke<string>("neobot_llamacpp_stop"));
  });
  $("llama-refresh").addEventListener("click", () => void refresh());
  $("llama-models").addEventListener("click", (ev) => {
    const name = (ev.target as HTMLElement).closest<HTMLElement>("[data-swap]")?.dataset.swap;
    if (!name) return;
    if (!confirm(`换用 ${name}？服务会先停后启，当前会话会断。`)) return;
    void run("换模型", () => ntInvoke<string>("neobot_llamacpp_swap", { model: name }));
  });
  void refresh();
  // 轮询而不是只在点击后刷：模型加载要几十秒，用户在这期间干等着最难受。
  // 4s 一次，且只在窗口可见时跑 —— 设置页被切到后台就没必要继续问。
  poll = window.setInterval(() => {
    if (!document.hidden) void refresh();
  }, 4000);

  return () => {
    if (poll !== undefined) window.clearInterval(poll);
  };
}

const NO_MODEL_HINT =
  "把 .gguf 放进 models/ 或设置 NEOTRIX_MODEL_DIRS 指向的目录，再点刷新。";

/**
 * 是否视觉编码器（mmproj）。
 *
 * 判定依据是 `mmproj-` 前缀：这是 llama.cpp 生态通用命名
 * （`--mmproj` 参数只认这种文件），不是本仓自创约定。
 * 误判代价低（大不了把真模型标成不可换，用户会报），漏判代价高
 * （点"换用"后 swap 去加载编码器，服务起不来）。
 * 大小写不敏感：见过 `MMPROJ-*.gguf` 变体。
 */
function isVisionEncoder(name: string): boolean {
  const n = name.toLowerCase();
  return n.startsWith("mmproj-") || n.startsWith("mmproj_");
}

/** 超长模型名截断显示（title 保留全名，hover 可见）。调用方负责加 title。 */
function shortModelName(name: string, max = 52): string {
  return name.length > max ? name.slice(0, max - 1) + "…" : name;
}

/** 目录短名：取末两级，同名区分够用。 */
function shortDir(path: string): string {
  const parts = path.replace(/\/+$/, "").split("/");
  if (parts.length <= 2) return path;
  return parts.slice(-2).join("/");
}

/** 体积格式化：<1GB 显示 MB（0.02GB 看着像坏数据，26MB 才是人话）。 */
function formatSize(gb: number): string {
  if (gb < 0.095) return `${Math.max(1, Math.round(gb * 1024))} MB`;
  if (gb < 1) return `${(gb * 1024).toFixed(0)} MB`;
  return `${gb.toFixed(2)} GB`;
}
