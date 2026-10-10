/**
 * NeoBot 主题单一源（TS 侧）。
 *
 * 架构：`styles.css :root` 是 CSS 侧 token 表；本文件是 TS 侧 token 表，
 * 两边取值一一对应（改色只改这两处，且值必须同步）。JS 直接画的
 * 东西（表情球 SVG、头像渐变）从这里取色，不再散落硬编码。
 *
 * 当前主题：极简雪域（冰蓝品牌 + 雪青底 + Mac 系统状态色；gold 只做置顶/高亮）。
 */
export const THEME = {
  brand: "#1473C8",
  brandDeep: "#0F5A9E",
  brandInk: "#11191C",
  coral: "#AA4A45",
  coralDeep: "#8C3A36",
  gold: "#B8892B",
  goldDeep: "#8F6A1F",
  whisper: "#6E63A8",
  whisperLight: "#b8a9e0",
  avail: "#1F8A4C",
  working: "#ff9f0a",
  resting: "#d1d1d6",
  ink900: "#101c2c",
  ink700: "#2c4258",
  ink500: "#64788d",
} as const;

/** 表情球主题（果球纳入整体主题架构：体色=品牌蓝，眼色=纸白，腮红=珊瑚浅）。 */

/** 主题 token（品牌色七件套；设置窗口模板/导入导出与主窗口事件同构）。 */
export type ThemeTokens = {
  skype: string; deep: string; ink: string; coral: string;
  gold: string; whisper: string; avail: string;
};

/** 内置主题（值与 THEME 默认一致；改色先改这里，settings 只消费）。 */
export const BUILTIN_THEMES: Record<string, { label: string; tokens: ThemeTokens }> = {
  default: { label: "雪域", tokens: { skype: "#1473C8", deep: "#0F5A9E", ink: "#11191C", coral: "#AA4A45", gold: "#B8892B", whisper: "#6E63A8", avail: "#1F8A4C" } },
  ink: { label: "墨青", tokens: { skype: "#0F7A6E", deep: "#0A5A51", ink: "#10201E", coral: "#A85450", gold: "#9A8340", whisper: "#5F7A93", avail: "#2A7D63" } },
  sun: { label: "暖阳", tokens: { skype: "#A85A2B", deep: "#83451F", ink: "#241710", coral: "#A85450", gold: "#8F6A1F", whisper: "#8A6E4F", avail: "#4F7A3A" } },
  sakura: { label: "樱粉", tokens: { skype: "#9E4A5E", deep: "#7C3949", ink: "#241016", coral: "#A85450", gold: "#96762F", whisper: "#8A5A6B", avail: "#5A7A4A" } },
  violet: { label: "雾紫", tokens: { skype: "#5E5490", deep: "#484070", ink: "#171428", coral: "#9E4A50", gold: "#8F7533", whisper: "#6E63A8", avail: "#4A7A5C" } },
  night: { label: "夜蓝", tokens: { skype: "#2E6BB8", deep: "#21508C", ink: "#0D1726", coral: "#8E4340", gold: "#8A6E2E", whisper: "#4A5F8A", avail: "#2A6B45" } },
  matcha: { label: "抹茶", tokens: { skype: "#3F7048", deep: "#2F5637", ink: "#111A12", coral: "#9E4A3E", gold: "#8A7534", whisper: "#5C7350", avail: "#2F7A4A" } },
};

/** 字体（id/label/CSS 栈；设置窗口选，主窗口 dataset 应用）。 */
export const FONT_FACES: ReadonlyArray<{ id: string; label: string; stack: string }> = [
  { id: "system", label: "系统", stack: `"Manrope", system-ui, -apple-system, "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", sans-serif` },
  { id: "pingfang", label: "黑体", stack: `"PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", system-ui, sans-serif` },
  { id: "song", label: "宋体", stack: `"Songti SC", "STSong", "SimSun", serif` },
  { id: "round", label: "圆体", stack: `"Hiragino Maru Gothic ProN", "PingFang SC", "Microsoft YaHei", system-ui, sans-serif` },
];

/** 头像渐变（按名哈希取； hues 全部来自 THEME）。 */
export const AVATAR_BG: readonly string[] = [
  `linear-gradient(135deg,${THEME.coral},${THEME.gold})`,
  `linear-gradient(135deg,${THEME.brand},${THEME.whisper})`,
  `linear-gradient(135deg,${THEME.whisper},${THEME.whisperLight})`,
  `linear-gradient(135deg,${THEME.avail},${THEME.brand})`,
];

/** 按名取头像背景（稳定哈希）。 */
export function avatarBg(name: string): string {
  let h = 0;
  for (const c of name) h = (h * 31 + (c.codePointAt(0) ?? 0)) >>> 0;
  return AVATAR_BG[h % AVATAR_BG.length];
}
