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

/** 设置窗的 5 个面板。⛔ 顺序即展示顺序（`order` 小的在前）。 */
export const SETTINGS_PLUGINS: readonly PluginRegistration[] = [
  {
    self: {
      id: "settings-profile",
      icon: "user",
      name: "个人信息",
      summary: "名字、头像与偏好",
      requires: { tauri: [], browser: [], node: [] },
      hosts: ["tauri", "browser"],
      order: 10,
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
      order: 20,
    },
    provides: [],
  },
  {
    self: {
      id: "settings-models",
      icon: "chart",
      name: "模型管理",
      summary: "第三方模型端点配置",
      requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
      hosts: ["tauri"],
      order: 30,
    },
    provides: [],
  },
  {
    self: {
      id: "settings-usage",
      icon: "chart",
      name: "用量",
      summary: "token 消耗（只显示 token，不换算金额）",
      requires: { tauri: ["tauri-ipc"], browser: [], node: [] },
      hosts: ["tauri"],
      order: 40,
    },
    provides: [],
  },
  {
    self: {
      id: "settings-about",
      icon: "info",
      name: "关于",
      summary: "版本与数据位置",
      requires: { tauri: [], browser: [], node: [] },
      hosts: ["tauri", "browser"],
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
      order: 30,
    },
    provides: [],
  },
];
