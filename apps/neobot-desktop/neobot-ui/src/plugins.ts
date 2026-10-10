/**
 * 插件注册 —— 「万物皆插件」的**清单**。
 *
 * ⭐ 为什么要有这个文件（而不是各处散落 `if (isTauri)`）：
 *   界面要什么、宿主给什么，两边**各说各的**，由注册表配对。
 *   ⇒ 加一个面板 = 在这里加一条；禁一个面板 = 把它的 `enabled` 置 false；
 *   换宿主 = 换 `hosts` 数组。⛔ 都不需要改组件代码。
 *
 * ⛔ `requires` 必须都是真实存在的能力 id —— 注册表会校验，
 *   凭空要求会导致「因未知原因不可用」的幽灵开关。
 */
import type { PluginRegistration } from "@neobot/src/plugin/contract.ts";

/** 设置窗的 4 个面板（顺序对齐 Go SettingsPanes：General/Providers/…/Bots；用量自留殿后）。
 * ⛔ 关于并入通用（lorca 版本在 General>Updates）；用量无 lorca 对应物，自留并注明。
 * ⛔ 顺序即展示顺序（`order` 小的在前）。 */
export const SETTINGS_PLUGINS: readonly PluginRegistration[] = [
  {
    self: {
      id: "settings-bots",
      icon: "user",
      name: "机器人",
      summary: "名字、成员与接管",
      requires: { tauri: [], browser: [], node: [] },
      hosts: ["tauri", "browser"],
      version: "builtin",
      order: 30,
    },
    provides: [],
  },
  {
    self: {
      id: "settings-general",
      icon: "sliders",
      name: "通用",
      summary: "密度、字号、动效与输入偏好",
      requires: { tauri: [], browser: [], node: [] },
      hosts: ["tauri", "browser"],
      version: "builtin",
      order: 10,
    },
    provides: [],
  },
  {
    self: {
      id: "settings-providers",
      icon: "key",
      name: "供应商",
      summary: "第三方模型端点配置",
      requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
      hosts: ["tauri"],
      version: "builtin",
      order: 20,
    },
    provides: [],
  },
  {
    self: {
      id: "settings-usage",
      icon: "chart",
      name: "用量",
      summary: "token 消耗（只显示 token，不换算金额；无 lorca 对应物，自留）",
      requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
      hosts: ["tauri"],
      version: "builtin",
      order: 40,
    },
    provides: [],
  },
  {
    self: {
      id: "settings-sched",
      icon: "clock",
      name: "定时任务",
      summary: "到点跑轮的定时任务（DSH scheduler 对标）",
      requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
      hosts: ["tauri"],
      version: "builtin",
      order: 50,
    },
    provides: [],
  },
];

/** 主界面的面板。⛔ 目前主界面仍是硬编码容器渲染 ——
 *  下面是清单先行，渲染迁移逐个面板进行（先 settings，后主界面）。
 *  ⛔ 清单与渲染**必须**最终一致，否则就是「纸面插件」。 */
export const APP_PLUGINS: readonly PluginRegistration[] = [
  {
    self: {
      id: "pane-convos",
      name: "会话",
      summary: "会话列表（分组/搜索/新建）",
      requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
      hosts: ["tauri"],
      version: "builtin",
      order: 10,
    },
    provides: [],
  },
  {
    self: {
      id: "pane-thread",
      name: "对话",
      summary: "转录流 + 作曲区",
      requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
      hosts: ["tauri"],
      version: "builtin",
      order: 20,
    },
    provides: [],
  },
  {
    self: {
      id: "pane-memory",
      name: "记忆库",
      summary: "记忆读/增/撤",
      requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
      hosts: ["tauri"],
      version: "builtin",
      order: 30,
    },
    provides: [],
  },
];

/**
 * ⭐ 免费模型插件（Ebony-Vinyl/dsh-our-free-model，MIT，v2.0.0）。
 *
 * ⛔ 状态是 **"未安装"** —— 后端没有插件安装命令（`neobot_skill_install`
 *   装的是 skill，不是 DSH 插件），⛔ 所以界面**不得**显示"已启用"，
 *   只能显示"可安装" + 来源 + 版本。点了安装按钮 = 明确告知"后端暂不支持"，
 *   ⛔ 不是静默失败，也不是假装装上了。
 * 构建标签三件套（version + revision + repository）照抄其 catalog，
 * ⛔ 缺一件都不给过（见 contract.ts 注释）。
 */
export const FREEMODEL_PLUGIN: PluginRegistration = {
  self: {
    id: "dev.ebony-vinyl.dsh-our-free-model",
    name: "免费模型",
    summary: "DeepSeek V4.1 Flash / Kimi K3，免登录免 Key（需后端插件安装支持）",
    requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
    hosts: ["tauri"],
    order: 60,
    icon: "puzzle",
    version: "2.0.0",
    revision: "33feb0be81b21dd8b4d969e0aa666f37d8e76e17",
    repository: "https://github.com/Ebony-Vinyl/dsh-our-free-model",
  },
  provides: [],
};

/**
 * ⭐ 侧栏节（2026-10-10）：侧栏的四个区，每个都是一个插件节。
 *
 * ⛔ `section` 键必须等于 HTML 里 `data-plugin-section` 的值 ——
 *   两边各写一套名字必漂（改了 HTML 忘了改这里，节就"消失"了）。
 * ⛔ 禁用某个节 = 整个区 `hidden`，⛔ 不是把里面的按钮一个个藏 ——
 *   后者会漏（新加的按钮没人记得藏）。
 */
export interface SidebarSection {
  readonly section: "search" | "tasks-badge" | "convos" | "footer";
  readonly enabled: boolean;
}

export const SIDEBAR_SECTIONS: readonly SidebarSection[] = [
  { section: "search", enabled: true },
  { section: "tasks-badge", enabled: true },
  { section: "convos", enabled: true },
  { section: "footer", enabled: true },
];
