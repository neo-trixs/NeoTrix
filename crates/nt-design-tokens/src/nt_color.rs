//! Primitive 色值（无语义原始值；语义引用见 [`crate::nt_theme`]）。
//!
//! 正典：Superbody Minimal · Light Gold（单色相约束 70 奶油 / 20 墨 / 8 浅金 / 2 深金）。
//! 每色给 hex（`&str`，CSS/前端直用）+ rgb（三元组，GPU/原生直用，两边同源，
//! 手工推导已用脚本核对，见 S0 落盘记录）。

/// 主金（accent/CTA/logo 核心）。
pub const GOLD_500: &str = "#D6AC58";
/// 主金 rgb。
pub const GOLD_500_RGB: (u8, u8, u8) = (214, 172, 88);
/// 深金（active/pressed/渐变深度）。
pub const GOLD_700: &str = "#C2933F";
/// 深金 rgb。
pub const GOLD_700_RGB: (u8, u8, u8) = (194, 147, 63);
/// 香槟（hairline/hover）。
pub const CHAMPAGNE_300: &str = "#F0E3C4";
/// 香槟 rgb。
pub const CHAMPAGNE_300_RGB: (u8, u8, u8) = (240, 227, 196);
/// 奶油底（light surface）。
pub const CREAM_50: &str = "#FCFAF3";
/// 奶油底 rgb。
pub const CREAM_50_RGB: (u8, u8, u8) = (252, 250, 243);
/// 墨（light primary text）。
pub const INK_900: &str = "#262419";
/// 墨 rgb。
pub const INK_900_RGB: (u8, u8, u8) = (38, 36, 25);
/// 光核浅（渐变起点）。
pub const NUCLEUS_200: &str = "#EBD7AC";
/// 光核浅 rgb。
pub const NUCLEUS_200_RGB: (u8, u8, u8) = (235, 215, 172);

// ── 深色档 primitive ──

/// 深色 canvas。
pub const DARK_CANVAS: &str = "#1B1813";
/// 深色 canvas rgb。
pub const DARK_CANVAS_RGB: (u8, u8, u8) = (27, 24, 19);
/// 深色 surface。
pub const DARK_SURFACE: &str = "#242018";
/// 深色 surface rgb。
pub const DARK_SURFACE_RGB: (u8, u8, u8) = (36, 32, 24);
/// 深色 hairline。
pub const DARK_HAIRLINE: &str = "#3A3324";
/// 深色 hairline rgb。
pub const DARK_HAIRLINE_RGB: (u8, u8, u8) = (58, 51, 36);
/// 深色 ink。
pub const DARK_INK: &str = "#F3EFE4";
/// 深色 ink rgb。
pub const DARK_INK_RGB: (u8, u8, u8) = (243, 239, 228);
/// 深色 gold（深色档强调）。
pub const DARK_GOLD: &str = "#E7D2A0";
/// 深色 gold rgb。
pub const DARK_GOLD_RGB: (u8, u8, u8) = (231, 210, 160);

/// Claude CDS 陶土橙（品牌强调/选中态；neobot 主金 GOLD_500 保留品牌核心，
/// 两者并存不互替：GOLD 走主品牌 CTA，CLAY 走 CDS 兼容的选中/模型矩阵强调）。
pub const CLAY_600: &str = "#D97757";
/// 陶土橙 rgb。
pub const CLAY_600_RGB: (u8, u8, u8) = (217, 119, 87);

/// CDS 四层表面阶梯（Surface 0..3，明度递增；浅色档 top-down，深色档 bottom-up，
/// 与主表面 CREAM_50/DARK_CANVAS 并存，供 CDS 风格面板/卡片消费）。
pub const SURFACE_0: &str = "#0B0B0A";
pub const SURFACE_0_RGB: (u8, u8, u8) = (11, 11, 10);
pub const SURFACE_1: &str = "#14130E";
pub const SURFACE_1_RGB: (u8, u8, u8) = (20, 19, 14);
pub const SURFACE_2: &str = "#1E1C16";
pub const SURFACE_2_RGB: (u8, u8, u8) = (30, 28, 22);
pub const SURFACE_3: &str = "#2A271F";
pub const SURFACE_3_RGB: (u8, u8, u8) = (42, 39, 31);

/// CDS 浅色档表面阶梯（与 SURFACE_0..3 镜像；LIGHT 档 surface 槽位沿用 CREAM_50，
/// SURFACE_0L..3L 仅做 CDS 风格卡片层级消费）。
pub const SURFACE_0L: &str = "#F5F5F3";
pub const SURFACE_0L_RGB: (u8, u8, u8) = (245, 245, 243);
pub const SURFACE_1L: &str = "#EDECE5";
pub const SURFACE_1L_RGB: (u8, u8, u8) = (237, 236, 229);
pub const SURFACE_2L: &str = "#E5E4DA";
pub const SURFACE_2L_RGB: (u8, u8, u8) = (229, 228, 218);
pub const SURFACE_3L: &str = "#D9D8CD";
pub const SURFACE_3L_RGB: (u8, u8, u8) = (217, 216, 205);


// ── rakazo 语义色（1:1 对标 elie222/rakazo, Apache-2.0；逐值取自 @rakazo/ui-tokens）──
// 语义槽位同 shadcn 约定。消费方：desktop-ui/prototype/index.html（S0 token 漂移门比对集）。

/// rakazo light background。
pub const RAKAZO_LIGHT_BACKGROUND: &str = "#FAFAF8";
/// rakazo light background rgb。
pub const RAKAZO_LIGHT_BACKGROUND_RGB: (u8, u8, u8) = (250, 250, 248);

/// rakazo light foreground（card/popover/secondary/sidebar/accent 前景与 primary 同值）。
pub const RAKAZO_LIGHT_FOREGROUND: &str = "#1A1A1A";
/// rakazo light foreground（card/popover/secondary/sidebar/accent 前景与 primary 同值） rgb。
pub const RAKAZO_LIGHT_FOREGROUND_RGB: (u8, u8, u8) = (26, 26, 26);

/// rakazo light card/popover/destructive-foreground/favicon-plate。
pub const RAKAZO_LIGHT_CARD: &str = "#FFFFFF";
/// rakazo light card/popover/destructive-foreground/favicon-plate rgb。
pub const RAKAZO_LIGHT_CARD_RGB: (u8, u8, u8) = (255, 255, 255);

/// rakazo light primary-foreground 之值，dark primary 同值。
pub const RAKAZO_PRIMARY_CONTRAST: &str = "#F1F1EF";
/// rakazo light primary-foreground 之值，dark primary 同值 rgb。
pub const RAKAZO_PRIMARY_CONTRAST_RGB: (u8, u8, u8) = (241, 241, 239);

/// rakazo light secondary/muted/border。
pub const RAKAZO_LIGHT_SECONDARY: &str = "#F0F0ED";
/// rakazo light secondary/muted/border rgb。
pub const RAKAZO_LIGHT_SECONDARY_RGB: (u8, u8, u8) = (240, 240, 237);

/// rakazo light chat-user。
pub const RAKAZO_LIGHT_CHAT_USER: &str = "#E2E2DC";
/// rakazo light chat-user rgb。
pub const RAKAZO_LIGHT_CHAT_USER_RGB: (u8, u8, u8) = (226, 226, 220);

/// rakazo light muted-foreground/ring。
pub const RAKAZO_LIGHT_MUTED_FOREGROUND: &str = "#6C6C70";
/// rakazo light muted-foreground/ring rgb。
pub const RAKAZO_LIGHT_MUTED_FOREGROUND_RGB: (u8, u8, u8) = (108, 108, 112);

/// rakazo light accent/input。
pub const RAKAZO_LIGHT_ACCENT: &str = "#EAEAE6";
/// rakazo light accent/input rgb。
pub const RAKAZO_LIGHT_ACCENT_RGB: (u8, u8, u8) = (234, 234, 230);

/// rakazo light destructive。
pub const RAKAZO_LIGHT_DESTRUCTIVE: &str = "#DC2626";
/// rakazo light destructive rgb。
pub const RAKAZO_LIGHT_DESTRUCTIVE_RGB: (u8, u8, u8) = (220, 38, 38);

/// rakazo light sidebar。
pub const RAKAZO_LIGHT_SIDEBAR: &str = "#ECECE9";
/// rakazo light sidebar rgb。
pub const RAKAZO_LIGHT_SIDEBAR_RGB: (u8, u8, u8) = (236, 236, 233);

/// rakazo light sidebar-border。
pub const RAKAZO_LIGHT_SIDEBAR_BORDER: &str = "#E8E8E4";
/// rakazo light sidebar-border rgb。
pub const RAKAZO_LIGHT_SIDEBAR_BORDER_RGB: (u8, u8, u8) = (232, 232, 228);

/// rakazo light link/status-working。
pub const RAKAZO_LIGHT_LINK: &str = "#2563EB";
/// rakazo light link/status-working rgb。
pub const RAKAZO_LIGHT_LINK_RGB: (u8, u8, u8) = (37, 99, 235);

/// rakazo light success。
pub const RAKAZO_LIGHT_SUCCESS: &str = "#228B3B";
/// rakazo light success rgb。
pub const RAKAZO_LIGHT_SUCCESS_RGB: (u8, u8, u8) = (34, 139, 59);

/// rakazo light warning。
pub const RAKAZO_LIGHT_WARNING: &str = "#B7791F";
/// rakazo light warning rgb。
pub const RAKAZO_LIGHT_WARNING_RGB: (u8, u8, u8) = (183, 121, 31);

/// rakazo 对话流事件标签：电脑/屏幕（明暗共用，桌面 UI flow-tag）。
pub const RAKAZO_EVENT_TAG_COMPUTER: &str = "#5b8fe0";
/// rakazo 对话流事件标签：电脑/屏幕 rgb。
pub const RAKAZO_EVENT_TAG_COMPUTER_RGB: (u8, u8, u8) = (91, 143, 224);

/// rakazo 对话流事件标签：记录（明暗共用，桌面 UI flow-tag）。
pub const RAKAZO_EVENT_TAG_RECORD: &str = "#d27a3f";
/// rakazo 对话流事件标签：记录 rgb。
pub const RAKAZO_EVENT_TAG_RECORD_RGB: (u8, u8, u8) = (210, 122, 63);

/// rakazo dark background（primary-foreground 同值）。
pub const RAKAZO_DARK_BACKGROUND: &str = "#0B0C0E";
/// rakazo dark background（primary-foreground 同值） rgb。
pub const RAKAZO_DARK_BACKGROUND_RGB: (u8, u8, u8) = (11, 12, 14);

/// rakazo dark foreground。
pub const RAKAZO_DARK_FOREGROUND: &str = "#ECECEE";
/// rakazo dark foreground rgb。
pub const RAKAZO_DARK_FOREGROUND_RGB: (u8, u8, u8) = (236, 236, 238);

/// rakazo dark card/muted/popover。
pub const RAKAZO_DARK_CARD: &str = "#141518";
/// rakazo dark card/muted/popover rgb。
pub const RAKAZO_DARK_CARD_RGB: (u8, u8, u8) = (20, 21, 24);

/// rakazo dark secondary/input。
pub const RAKAZO_DARK_SECONDARY: &str = "#18191E";
/// rakazo dark secondary/input rgb。
pub const RAKAZO_DARK_SECONDARY_RGB: (u8, u8, u8) = (24, 25, 30);

/// rakazo dark chat-user。
pub const RAKAZO_DARK_CHAT_USER: &str = "#22242B";
/// rakazo dark chat-user rgb。
pub const RAKAZO_DARK_CHAT_USER_RGB: (u8, u8, u8) = (34, 36, 43);

/// rakazo dark muted-foreground。
pub const RAKAZO_DARK_MUTED_FOREGROUND: &str = "#85858A";
/// rakazo dark muted-foreground rgb。
pub const RAKAZO_DARK_MUTED_FOREGROUND_RGB: (u8, u8, u8) = (133, 133, 138);

/// rakazo dark accent/sidebar-accent。
pub const RAKAZO_DARK_ACCENT: &str = "#1A1B20";
/// rakazo dark accent/sidebar-accent rgb。
pub const RAKAZO_DARK_ACCENT_RGB: (u8, u8, u8) = (26, 27, 32);

/// rakazo dark destructive。
pub const RAKAZO_DARK_DESTRUCTIVE: &str = "#EF4444";
/// rakazo dark destructive rgb。
pub const RAKAZO_DARK_DESTRUCTIVE_RGB: (u8, u8, u8) = (239, 68, 68);

/// rakazo dark border/scrollbar。
pub const RAKAZO_DARK_BORDER: &str = "#1E2026";
/// rakazo dark border/scrollbar rgb。
pub const RAKAZO_DARK_BORDER_RGB: (u8, u8, u8) = (30, 32, 38);

/// rakazo dark sidebar。
pub const RAKAZO_DARK_SIDEBAR: &str = "#111215";
/// rakazo dark sidebar rgb。
pub const RAKAZO_DARK_SIDEBAR_RGB: (u8, u8, u8) = (17, 18, 21);

/// rakazo dark sidebar-border。
pub const RAKAZO_DARK_SIDEBAR_BORDER: &str = "#1C1D22";
/// rakazo dark sidebar-border rgb。
pub const RAKAZO_DARK_SIDEBAR_BORDER_RGB: (u8, u8, u8) = (28, 29, 34);

/// rakazo dark link/ring/status-working。
pub const RAKAZO_DARK_LINK: &str = "#3B82F6";
/// rakazo dark link/ring/status-working rgb。
pub const RAKAZO_DARK_LINK_RGB: (u8, u8, u8) = (59, 130, 246);

/// rakazo dark success。
pub const RAKAZO_DARK_SUCCESS: &str = "#4ECB71";
/// rakazo dark success rgb。
pub const RAKAZO_DARK_SUCCESS_RGB: (u8, u8, u8) = (78, 203, 113);

/// rakazo dark warning。
pub const RAKAZO_DARK_WARNING: &str = "#E9C46A";
/// rakazo dark warning rgb。
pub const RAKAZO_DARK_WARNING_RGB: (u8, u8, u8) = (233, 196, 106);

/// rakazo botColors[0]（neobot 单 bot 头像色）。
pub const RAKAZO_BOT_1: &str = "#3EC5A8";
/// rakazo botColors[0]（neobot 单 bot 头像色） rgb。
pub const RAKAZO_BOT_1_RGB: (u8, u8, u8) = (62, 197, 168);

/// rakazo botColors[1]（工作角标橙）。
pub const RAKAZO_BOT_WORKING: &str = "#F5A03C";
/// rakazo botColors[1]（工作角标橙） rgb。
pub const RAKAZO_BOT_WORKING_RGB: (u8, u8, u8) = (245, 160, 60);

/// rakazo BotAvatar 面罩黑。
pub const RAKAZO_VISOR: &str = "#0C0C0E";
/// rakazo BotAvatar 面罩黑 rgb。
pub const RAKAZO_VISOR_RGB: (u8, u8, u8) = (12, 12, 14);


// ── neobot 桌面壳（1:1 对标 rakazo.com 产品演示）。槽位名与
// desktop-ui/prototype/index.html 的 :root 槽位一一对应；暗色是正典，
// 浅色为派生（槽位名不变）。消费方：desktop-ui 壳 + S0 token 漂移门。 ──

/// 桌面壳三栏面板底（侧栏/主区；演示 --panel）。
pub const NEOBOT_SHELL_DARK_PANEL: &str = "#0B0B0C";
/// 桌面壳三栏面板底（侧栏/主区；演示 --panel） rgb。
pub const NEOBOT_SHELL_DARK_PANEL_RGB: (u8, u8, u8) = (11, 11, 12);

/// 桌面壳右栏底（演示右栏 #0a0a0b）。
pub const NEOBOT_SHELL_DARK_PANEL_2: &str = "#0A0A0B";
/// 桌面壳右栏底（演示右栏 #0a0a0b） rgb。
pub const NEOBOT_SHELL_DARK_PANEL_2_RGB: (u8, u8, u8) = (10, 10, 11);

/// 桌面壳右栏左边框。
pub const NEOBOT_SHELL_DARK_PANEL_EDGE: &str = "#141416";
/// 桌面壳右栏左边框 rgb。
pub const NEOBOT_SHELL_DARK_PANEL_EDGE_RGB: (u8, u8, u8) = (20, 20, 22);

/// 桌面壳面板分隔线。
pub const NEOBOT_SHELL_DARK_LINE: &str = "#1B1B1D";
/// 桌面壳面板分隔线 rgb。
pub const NEOBOT_SHELL_DARK_LINE_RGB: (u8, u8, u8) = (27, 27, 29);

/// 桌面壳控件边框（按钮/胶囊描边）。
pub const NEOBOT_SHELL_DARK_LINE_2: &str = "#232326";
/// 桌面壳控件边框（按钮/胶囊描边） rgb。
pub const NEOBOT_SHELL_DARK_LINE_2_RGB: (u8, u8, u8) = (35, 35, 38);

/// 桌面壳主文本。
pub const NEOBOT_SHELL_DARK_COPY: &str = "#DFDFE2";
/// 桌面壳主文本 rgb。
pub const NEOBOT_SHELL_DARK_COPY_RGB: (u8, u8, u8) = (223, 223, 226);

/// 桌面壳行悬停/选中底。
pub const NEOBOT_SHELL_DARK_ROW_HOVER: &str = "#151517";
/// 桌面壳行悬停/选中底 rgb。
pub const NEOBOT_SHELL_DARK_ROW_HOVER_RGB: (u8, u8, u8) = (21, 21, 23);

/// 桌面壳 composer 胶囊底。
pub const NEOBOT_SHELL_DARK_SHELL_BG: &str = "#131315";
/// 桌面壳 composer 胶囊底 rgb。
pub const NEOBOT_SHELL_DARK_SHELL_BG_RGB: (u8, u8, u8) = (19, 19, 21);

/// 桌面壳搜索框底。
pub const NEOBOT_SHELL_DARK_SEARCH_BG: &str = "#171719";
/// 桌面壳搜索框底 rgb。
pub const NEOBOT_SHELL_DARK_SEARCH_BG_RGB: (u8, u8, u8) = (23, 23, 25);

/// 桌面壳屏幕卡片底。
pub const NEOBOT_SHELL_DARK_SCREEN_BG: &str = "#0E0E10";
/// 桌面壳屏幕卡片底 rgb。
pub const NEOBOT_SHELL_DARK_SCREEN_BG_RGB: (u8, u8, u8) = (14, 14, 16);

/// 桌面壳成功绿（暗色；浅色另有 RAKAZO_LIGHT_SUCCESS）。
pub const NEOBOT_SHELL_DARK_SUCCESS: &str = "#30A24B";
/// 桌面壳成功绿（暗色；浅色另有 RAKAZO_LIGHT_SUCCESS） rgb。
pub const NEOBOT_SHELL_DARK_SUCCESS_RGB: (u8, u8, u8) = (48, 162, 75);

/// 桌面壳危险红（暗色）。
pub const NEOBOT_SHELL_DARK_DANGER: &str = "#E5484D";
/// 桌面壳危险红（暗色） rgb。
pub const NEOBOT_SHELL_DARK_DANGER_RGB: (u8, u8, u8) = (229, 72, 77);

// ── 状态前景色（diff / 状态标签 / 告警条专用；WCAG AA 合格）──
//
// ## 为什么需要独立的一组（不能复用上面的 SHELL_SUCCESS / RAKAZO_*_SUCCESS）
//
// 上面的成功绿是**装饰/图标**用途（按钮底、状态点），其对比度不达 AA：
//   - `RAKAZO_LIGHT_SUCCESS #228B3B` on `CREAM_50` = **4.17**（< 4.5）
//   - CSS 曾用的 `#10B981` on white = **2.54**（远低于 AA）
// 而 diff 视图的 `+` 行、状态标签的**正文**必须达 AA —— 那是要读的字，不是装饰。
// ⇒ 补一组实测达标的**前景**色，与装饰色并存不互替（同 CLAY/GOLD 的并存判据）。
//
// 实测对比度（本文件 `state_foreground_contrast_aa` 门锁定，不是手写声明）：
//   - `STATE_SUCCESS_FG` #1E7A34 on `CREAM_50` = **5.17**
//   - `STATE_DANGER_FG`  #B91C1C on `CREAM_50` = **6.20**
//   - `STATE_SUCCESS_FG_DARK` #4ECB71 on `DARK_CANVAS` = **8.52**
//   - `STATE_DANGER_FG_DARK`  #F87171 on `DARK_CANVAS` = **6.40**

/// 状态成功前景（明档；diff `+` 行、成功标签正文）。
pub const STATE_SUCCESS_FG: &str = "#1E7A34";
/// 状态成功前景（明档） rgb。
pub const STATE_SUCCESS_FG_RGB: (u8, u8, u8) = (30, 122, 52);

/// 状态危险前景（明档；diff `-` 行、错误标签正文）。
pub const STATE_DANGER_FG: &str = "#B91C1C";
/// 状态危险前景（明档） rgb。
pub const STATE_DANGER_FG_RGB: (u8, u8, u8) = (185, 28, 28);

/// 状态成功前景（暗档；diff `+` 行、成功标签正文）。
pub const STATE_SUCCESS_FG_DARK: &str = "#4ECB71";
/// 状态成功前景（暗档） rgb。
pub const STATE_SUCCESS_FG_DARK_RGB: (u8, u8, u8) = (78, 203, 113);

/// 状态危险前景（暗档；diff `-` 行、错误标签正文）。
pub const STATE_DANGER_FG_DARK: &str = "#F87171";
/// 状态危险前景（暗档） rgb。
pub const STATE_DANGER_FG_DARK_RGB: (u8, u8, u8) = (248, 113, 113);

/// 桌面壳壁纸兜底底色（暗色）。
pub const NEOBOT_SHELL_DARK_WALLPAPER: &str = "#1A1420";
/// 桌面壳壁纸兜底底色（暗色） rgb。
pub const NEOBOT_SHELL_DARK_WALLPAPER_RGB: (u8, u8, u8) = (26, 20, 32);

/// 桌面壳机器人气泡/卡片底（暗色）。
pub const NEOBOT_SHELL_DARK_BUBBLE_BOT: &str = "#1C1C1F";
/// 桌面壳机器人气泡/卡片底（暗色） rgb。
pub const NEOBOT_SHELL_DARK_BUBBLE_BOT_RGB: (u8, u8, u8) = (28, 28, 31);

/// 桌面壳面板底 2（浅色）。
pub const NEOBOT_SHELL_LIGHT_PANEL_2: &str = "#F5F5F2";
/// 桌面壳面板底 2（浅色） rgb。
pub const NEOBOT_SHELL_LIGHT_PANEL_2_RGB: (u8, u8, u8) = (245, 245, 242);

/// 桌面壳面板分隔线（浅色）。
pub const NEOBOT_SHELL_LIGHT_LINE: &str = "#EDEDEA";
/// 桌面壳面板分隔线（浅色） rgb。
pub const NEOBOT_SHELL_LIGHT_LINE_RGB: (u8, u8, u8) = (237, 237, 234);

/// 桌面壳控件边框（浅色）。
pub const NEOBOT_SHELL_LIGHT_LINE_2: &str = "#E3E3DE";
/// 桌面壳控件边框（浅色） rgb。
pub const NEOBOT_SHELL_LIGHT_LINE_2_RGB: (u8, u8, u8) = (227, 227, 222);

/// 桌面壳主文本（浅色）。
pub const NEOBOT_SHELL_LIGHT_COPY: &str = "#2A2A2E";
/// 桌面壳主文本（浅色） rgb。
pub const NEOBOT_SHELL_LIGHT_COPY_RGB: (u8, u8, u8) = (42, 42, 46);

/// 桌面壳次级弱文本（浅色）。
pub const NEOBOT_SHELL_LIGHT_MUTED_2: &str = "#9A9AA0";
/// 桌面壳次级弱文本（浅色） rgb。
pub const NEOBOT_SHELL_LIGHT_MUTED_2_RGB: (u8, u8, u8) = (154, 154, 160);

/// 桌面壳行悬停（浅色）。
pub const NEOBOT_SHELL_LIGHT_ROW_HOVER: &str = "#EFEFEC";
/// 桌面壳行悬停（浅色） rgb。
pub const NEOBOT_SHELL_LIGHT_ROW_HOVER_RGB: (u8, u8, u8) = (239, 239, 236);

/// 桌面壳壁纸兜底底色（浅色）。
pub const NEOBOT_SHELL_LIGHT_WALLPAPER: &str = "#EFE9F5";
/// 桌面壳壁纸兜底底色（浅色） rgb。
pub const NEOBOT_SHELL_LIGHT_WALLPAPER_RGB: (u8, u8, u8) = (239, 233, 245);

/// 桌面壳机器人气泡/卡片底（浅色）。
pub const NEOBOT_SHELL_LIGHT_BUBBLE_BOT: &str = "#F2F2EF";
/// 桌面壳机器人气泡/卡片底（浅色） rgb。
pub const NEOBOT_SHELL_LIGHT_BUBBLE_BOT_RGB: (u8, u8, u8) = (242, 242, 239);

/// 接管层底（演示 takeover）。
pub const NEOBOT_STAGE_BG: &str = "#050506";
/// 接管层底（演示 takeover） rgb。
pub const NEOBOT_STAGE_BG_RGB: (u8, u8, u8) = (5, 5, 6);

/// 接管层条按钮悬停底。
pub const NEOBOT_STAGE_BTN_HOVER: &str = "#17171A";
/// 接管层条按钮悬停底 rgb。
pub const NEOBOT_STAGE_BTN_HOVER_RGB: (u8, u8, u8) = (23, 23, 26);

/// 迷你桌面窗口底。
pub const NEOBOT_WINDOW_BG: &str = "#111113";
/// 迷你桌面窗口底 rgb。
pub const NEOBOT_WINDOW_BG_RGB: (u8, u8, u8) = (17, 17, 19);

/// 迷你桌面窗口边框/标题分隔。
pub const NEOBOT_WINDOW_LINE: &str = "#1D1D20";
/// 迷你桌面窗口边框/标题分隔 rgb。
pub const NEOBOT_WINDOW_LINE_RGB: (u8, u8, u8) = (29, 29, 32);

/// 迷你桌面窗口行分隔。
pub const NEOBOT_WINDOW_DIVIDER: &str = "#1A1A1D";
/// 迷你桌面窗口行分隔 rgb。
pub const NEOBOT_WINDOW_DIVIDER_RGB: (u8, u8, u8) = (26, 26, 29);

/// 迷你桌面骨架条。
pub const NEOBOT_WINDOW_SKELETON: &str = "#26262A";
/// 迷你桌面骨架条 rgb。
pub const NEOBOT_WINDOW_SKELETON_RGB: (u8, u8, u8) = (38, 38, 42);

/// 迷你桌面窗口灯/空勾圈。
pub const NEOBOT_WINDOW_DOT: &str = "#3A3A3E";
/// 迷你桌面窗口灯/空勾圈 rgb。
pub const NEOBOT_WINDOW_DOT_RGB: (u8, u8, u8) = (58, 58, 62);

/// 迷你桌面窗口标题栏文字。
pub const NEOBOT_WINDOW_BAR_TEXT: &str = "#5C5C62";
/// 迷你桌面窗口标题栏文字 rgb。
pub const NEOBOT_WINDOW_BAR_TEXT_RGB: (u8, u8, u8) = (92, 92, 98);

/// 迷你桌面窗口行文字。
pub const NEOBOT_WINDOW_TEXT: &str = "#C9C9CE";
/// 迷你桌面窗口行文字 rgb。
pub const NEOBOT_WINDOW_TEXT_RGB: (u8, u8, u8) = (201, 201, 206);

/// 迷你桌面已完成勾圈边（绿）。
pub const NEOBOT_WINDOW_CHECK_LINE: &str = "#2F8F5B";
/// 迷你桌面已完成勾圈边（绿） rgb。
pub const NEOBOT_WINDOW_CHECK_LINE_RGB: (u8, u8, u8) = (47, 143, 91);

/// dock 应用图标渐变起。
pub const NEOBOT_DOCK_APP_TOP: &str = "#5B8CFF";
/// dock 应用图标渐变起 rgb。
pub const NEOBOT_DOCK_APP_TOP_RGB: (u8, u8, u8) = (91, 140, 255);

/// dock 应用图标渐变止。
pub const NEOBOT_DOCK_APP_BOTTOM: &str = "#3558D6";
/// dock 应用图标渐变止 rgb。
pub const NEOBOT_DOCK_APP_BOTTOM_RGB: (u8, u8, u8) = (53, 88, 214);

/// dock 清单图标渐变起。
pub const NEOBOT_DOCK_LIST_TOP: &str = "#4B4B55";
/// dock 清单图标渐变起 rgb。
pub const NEOBOT_DOCK_LIST_TOP_RGB: (u8, u8, u8) = (75, 75, 85);

/// dock 清单图标渐变止。
pub const NEOBOT_DOCK_LIST_BOTTOM: &str = "#2D2D34";
/// dock 清单图标渐变止 rgb。
pub const NEOBOT_DOCK_LIST_BOTTOM_RGB: (u8, u8, u8) = (45, 45, 52);

/// 例行段时钟图标橙。
pub const NEOBOT_ROUTINE_ICON: &str = "#E65707";
/// 例行段时钟图标橙 rgb。
pub const NEOBOT_ROUTINE_ICON_RGB: (u8, u8, u8) = (230, 87, 7);

/// rakazo botColors[2]（头像调色板第 3 色）。
pub const RAKAZO_BOT_3: &str = "#6A6BF5";
/// rakazo botColors[2]（头像调色板第 3 色） rgb。
pub const RAKAZO_BOT_3_RGB: (u8, u8, u8) = (106, 107, 245);

/// rakazo botColors[3]（头像调色板第 4 色）。
pub const RAKAZO_BOT_4: &str = "#9B5CF6";
/// rakazo botColors[3]（头像调色板第 4 色） rgb。
pub const RAKAZO_BOT_4_RGB: (u8, u8, u8) = (155, 92, 246);

/// rakazo botColors[5]（头像调色板第 6 色）。
pub const RAKAZO_BOT_6: &str = "#F2622A";
/// rakazo botColors[5]（头像调色板第 6 色） rgb。
pub const RAKAZO_BOT_6_RGB: (u8, u8, u8) = (242, 98, 42);

/// rakazo botColors[6]（头像调色板第 7 色）。
pub const RAKAZO_BOT_7: &str = "#D9508A";
/// rakazo botColors[6]（头像调色板第 7 色） rgb。
pub const RAKAZO_BOT_7_RGB: (u8, u8, u8) = (217, 80, 138);

/// 全部 primitive hex（L1 门的比对全集；加色必须同步进此表，否则门即红）。
pub const ALL_PRIMITIVES: &[&str] = &[
    GOLD_500,
    GOLD_700,
    CHAMPAGNE_300,
    CREAM_50,
    INK_900,
    NUCLEUS_200,
    DARK_CANVAS,
    DARK_SURFACE,
    DARK_HAIRLINE,
    DARK_INK,
    DARK_GOLD,
    CLAY_600,
    SURFACE_0,
    SURFACE_1,
    SURFACE_2,
    SURFACE_3,
    SURFACE_0L,
    SURFACE_1L,
    SURFACE_2L,
    SURFACE_3L,
    RAKAZO_LIGHT_BACKGROUND,
    RAKAZO_LIGHT_FOREGROUND,
    RAKAZO_LIGHT_CARD,
    RAKAZO_PRIMARY_CONTRAST,
    RAKAZO_LIGHT_SECONDARY,
    RAKAZO_LIGHT_CHAT_USER,
    RAKAZO_LIGHT_MUTED_FOREGROUND,
    RAKAZO_LIGHT_ACCENT,
    RAKAZO_LIGHT_DESTRUCTIVE,
    RAKAZO_LIGHT_SIDEBAR,
    RAKAZO_LIGHT_SIDEBAR_BORDER,
    RAKAZO_LIGHT_LINK,
    RAKAZO_LIGHT_SUCCESS,
    RAKAZO_LIGHT_WARNING,
    RAKAZO_EVENT_TAG_COMPUTER,
    RAKAZO_EVENT_TAG_RECORD,
    RAKAZO_DARK_BACKGROUND,
    RAKAZO_DARK_FOREGROUND,
    RAKAZO_DARK_CARD,
    RAKAZO_DARK_SECONDARY,
    RAKAZO_DARK_CHAT_USER,
    RAKAZO_DARK_MUTED_FOREGROUND,
    RAKAZO_DARK_ACCENT,
    RAKAZO_DARK_DESTRUCTIVE,
    RAKAZO_DARK_BORDER,
    RAKAZO_DARK_SIDEBAR,
    RAKAZO_DARK_SIDEBAR_BORDER,
    RAKAZO_DARK_LINK,
    RAKAZO_DARK_SUCCESS,
    RAKAZO_DARK_WARNING,
    RAKAZO_BOT_1,
    RAKAZO_BOT_WORKING,
    RAKAZO_VISOR,
    NEOBOT_SHELL_DARK_PANEL,
    NEOBOT_SHELL_DARK_PANEL_2,
    NEOBOT_SHELL_DARK_PANEL_EDGE,
    NEOBOT_SHELL_DARK_LINE,
    NEOBOT_SHELL_DARK_LINE_2,
    NEOBOT_SHELL_DARK_COPY,
    NEOBOT_SHELL_DARK_ROW_HOVER,
    NEOBOT_SHELL_DARK_SHELL_BG,
    NEOBOT_SHELL_DARK_SEARCH_BG,
    NEOBOT_SHELL_DARK_SCREEN_BG,
    NEOBOT_SHELL_DARK_SUCCESS,
    NEOBOT_SHELL_DARK_DANGER,
    STATE_SUCCESS_FG,
    STATE_DANGER_FG,
    STATE_SUCCESS_FG_DARK,
    STATE_DANGER_FG_DARK,
    NEOBOT_SHELL_DARK_WALLPAPER,
    NEOBOT_SHELL_DARK_BUBBLE_BOT,
    NEOBOT_SHELL_LIGHT_PANEL_2,
    NEOBOT_SHELL_LIGHT_LINE,
    NEOBOT_SHELL_LIGHT_LINE_2,
    NEOBOT_SHELL_LIGHT_COPY,
    NEOBOT_SHELL_LIGHT_MUTED_2,
    NEOBOT_SHELL_LIGHT_ROW_HOVER,
    NEOBOT_SHELL_LIGHT_WALLPAPER,
    NEOBOT_SHELL_LIGHT_BUBBLE_BOT,
    NEOBOT_STAGE_BG,
    NEOBOT_STAGE_BTN_HOVER,
    NEOBOT_WINDOW_BG,
    NEOBOT_WINDOW_LINE,
    NEOBOT_WINDOW_DIVIDER,
    NEOBOT_WINDOW_SKELETON,
    NEOBOT_WINDOW_DOT,
    NEOBOT_WINDOW_BAR_TEXT,
    NEOBOT_WINDOW_TEXT,
    NEOBOT_WINDOW_CHECK_LINE,
    NEOBOT_DOCK_APP_TOP,
    NEOBOT_DOCK_APP_BOTTOM,
    NEOBOT_DOCK_LIST_TOP,
    NEOBOT_DOCK_LIST_BOTTOM,
    NEOBOT_ROUTINE_ICON,
    RAKAZO_BOT_3,
    RAKAZO_BOT_4,
    RAKAZO_BOT_6,
    RAKAZO_BOT_7,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// hex↔rgb 同源（手写三元组错一位即静默错色；逐项锁死）。
    #[test]
    fn hex_rgb_pairs_agree() {
        for (hex, rgb) in [
            (GOLD_500, GOLD_500_RGB),
            (GOLD_700, GOLD_700_RGB),
            (CHAMPAGNE_300, CHAMPAGNE_300_RGB),
            (CREAM_50, CREAM_50_RGB),
            (INK_900, INK_900_RGB),
            (NUCLEUS_200, NUCLEUS_200_RGB),
            (DARK_CANVAS, DARK_CANVAS_RGB),
            (DARK_SURFACE, DARK_SURFACE_RGB),
            (DARK_HAIRLINE, DARK_HAIRLINE_RGB),
            (DARK_INK, DARK_INK_RGB),
            (DARK_GOLD, DARK_GOLD_RGB),
            (CLAY_600, CLAY_600_RGB),
            (SURFACE_0, SURFACE_0_RGB),
            (SURFACE_1, SURFACE_1_RGB),
            (SURFACE_2, SURFACE_2_RGB),
            (SURFACE_3, SURFACE_3_RGB),
            (SURFACE_0L, SURFACE_0L_RGB),
            (SURFACE_1L, SURFACE_1L_RGB),
            (SURFACE_2L, SURFACE_2L_RGB),
            (SURFACE_3L, SURFACE_3L_RGB),
            (RAKAZO_LIGHT_BACKGROUND, RAKAZO_LIGHT_BACKGROUND_RGB),
            (RAKAZO_LIGHT_FOREGROUND, RAKAZO_LIGHT_FOREGROUND_RGB),
            (RAKAZO_LIGHT_CARD, RAKAZO_LIGHT_CARD_RGB),
            (RAKAZO_PRIMARY_CONTRAST, RAKAZO_PRIMARY_CONTRAST_RGB),
            (RAKAZO_LIGHT_SECONDARY, RAKAZO_LIGHT_SECONDARY_RGB),
            (RAKAZO_LIGHT_CHAT_USER, RAKAZO_LIGHT_CHAT_USER_RGB),
            (RAKAZO_LIGHT_MUTED_FOREGROUND, RAKAZO_LIGHT_MUTED_FOREGROUND_RGB),
            (RAKAZO_LIGHT_ACCENT, RAKAZO_LIGHT_ACCENT_RGB),
            (RAKAZO_LIGHT_DESTRUCTIVE, RAKAZO_LIGHT_DESTRUCTIVE_RGB),
            (RAKAZO_LIGHT_SIDEBAR, RAKAZO_LIGHT_SIDEBAR_RGB),
            (RAKAZO_LIGHT_SIDEBAR_BORDER, RAKAZO_LIGHT_SIDEBAR_BORDER_RGB),
            (RAKAZO_LIGHT_LINK, RAKAZO_LIGHT_LINK_RGB),
            (RAKAZO_LIGHT_SUCCESS, RAKAZO_LIGHT_SUCCESS_RGB),
            (RAKAZO_LIGHT_WARNING, RAKAZO_LIGHT_WARNING_RGB),
            (RAKAZO_DARK_BACKGROUND, RAKAZO_DARK_BACKGROUND_RGB),
            (RAKAZO_DARK_FOREGROUND, RAKAZO_DARK_FOREGROUND_RGB),
            (RAKAZO_DARK_CARD, RAKAZO_DARK_CARD_RGB),
            (RAKAZO_DARK_SECONDARY, RAKAZO_DARK_SECONDARY_RGB),
            (RAKAZO_DARK_CHAT_USER, RAKAZO_DARK_CHAT_USER_RGB),
            (RAKAZO_DARK_MUTED_FOREGROUND, RAKAZO_DARK_MUTED_FOREGROUND_RGB),
            (RAKAZO_DARK_ACCENT, RAKAZO_DARK_ACCENT_RGB),
            (RAKAZO_DARK_DESTRUCTIVE, RAKAZO_DARK_DESTRUCTIVE_RGB),
            (RAKAZO_DARK_BORDER, RAKAZO_DARK_BORDER_RGB),
            (RAKAZO_DARK_SIDEBAR, RAKAZO_DARK_SIDEBAR_RGB),
            (RAKAZO_DARK_SIDEBAR_BORDER, RAKAZO_DARK_SIDEBAR_BORDER_RGB),
            (RAKAZO_DARK_LINK, RAKAZO_DARK_LINK_RGB),
            (RAKAZO_DARK_SUCCESS, RAKAZO_DARK_SUCCESS_RGB),
            (RAKAZO_DARK_WARNING, RAKAZO_DARK_WARNING_RGB),
            (RAKAZO_BOT_1, RAKAZO_BOT_1_RGB),
            (RAKAZO_BOT_WORKING, RAKAZO_BOT_WORKING_RGB),
            (RAKAZO_VISOR, RAKAZO_VISOR_RGB),
            (NEOBOT_SHELL_DARK_PANEL, NEOBOT_SHELL_DARK_PANEL_RGB),
            (NEOBOT_SHELL_DARK_PANEL_2, NEOBOT_SHELL_DARK_PANEL_2_RGB),
            (NEOBOT_SHELL_DARK_PANEL_EDGE, NEOBOT_SHELL_DARK_PANEL_EDGE_RGB),
            (NEOBOT_SHELL_DARK_LINE, NEOBOT_SHELL_DARK_LINE_RGB),
            (NEOBOT_SHELL_DARK_LINE_2, NEOBOT_SHELL_DARK_LINE_2_RGB),
            (NEOBOT_SHELL_DARK_COPY, NEOBOT_SHELL_DARK_COPY_RGB),
            (NEOBOT_SHELL_DARK_ROW_HOVER, NEOBOT_SHELL_DARK_ROW_HOVER_RGB),
            (NEOBOT_SHELL_DARK_SHELL_BG, NEOBOT_SHELL_DARK_SHELL_BG_RGB),
            (NEOBOT_SHELL_DARK_SEARCH_BG, NEOBOT_SHELL_DARK_SEARCH_BG_RGB),
            (NEOBOT_SHELL_DARK_SCREEN_BG, NEOBOT_SHELL_DARK_SCREEN_BG_RGB),
            (NEOBOT_SHELL_DARK_SUCCESS, NEOBOT_SHELL_DARK_SUCCESS_RGB),
            (NEOBOT_SHELL_DARK_DANGER, NEOBOT_SHELL_DARK_DANGER_RGB),
            (STATE_SUCCESS_FG, STATE_SUCCESS_FG_RGB),
            (STATE_DANGER_FG, STATE_DANGER_FG_RGB),
            (STATE_SUCCESS_FG_DARK, STATE_SUCCESS_FG_DARK_RGB),
            (STATE_DANGER_FG_DARK, STATE_DANGER_FG_DARK_RGB),
            (NEOBOT_SHELL_DARK_WALLPAPER, NEOBOT_SHELL_DARK_WALLPAPER_RGB),
            (NEOBOT_SHELL_DARK_BUBBLE_BOT, NEOBOT_SHELL_DARK_BUBBLE_BOT_RGB),
            (NEOBOT_SHELL_LIGHT_PANEL_2, NEOBOT_SHELL_LIGHT_PANEL_2_RGB),
            (NEOBOT_SHELL_LIGHT_LINE, NEOBOT_SHELL_LIGHT_LINE_RGB),
            (NEOBOT_SHELL_LIGHT_LINE_2, NEOBOT_SHELL_LIGHT_LINE_2_RGB),
            (NEOBOT_SHELL_LIGHT_COPY, NEOBOT_SHELL_LIGHT_COPY_RGB),
            (NEOBOT_SHELL_LIGHT_MUTED_2, NEOBOT_SHELL_LIGHT_MUTED_2_RGB),
            (NEOBOT_SHELL_LIGHT_ROW_HOVER, NEOBOT_SHELL_LIGHT_ROW_HOVER_RGB),
            (NEOBOT_SHELL_LIGHT_WALLPAPER, NEOBOT_SHELL_LIGHT_WALLPAPER_RGB),
            (NEOBOT_SHELL_LIGHT_BUBBLE_BOT, NEOBOT_SHELL_LIGHT_BUBBLE_BOT_RGB),
            (NEOBOT_STAGE_BG, NEOBOT_STAGE_BG_RGB),
            (NEOBOT_STAGE_BTN_HOVER, NEOBOT_STAGE_BTN_HOVER_RGB),
            (NEOBOT_WINDOW_BG, NEOBOT_WINDOW_BG_RGB),
            (NEOBOT_WINDOW_LINE, NEOBOT_WINDOW_LINE_RGB),
            (NEOBOT_WINDOW_DIVIDER, NEOBOT_WINDOW_DIVIDER_RGB),
            (NEOBOT_WINDOW_SKELETON, NEOBOT_WINDOW_SKELETON_RGB),
            (NEOBOT_WINDOW_DOT, NEOBOT_WINDOW_DOT_RGB),
            (NEOBOT_WINDOW_BAR_TEXT, NEOBOT_WINDOW_BAR_TEXT_RGB),
            (NEOBOT_WINDOW_TEXT, NEOBOT_WINDOW_TEXT_RGB),
            (NEOBOT_WINDOW_CHECK_LINE, NEOBOT_WINDOW_CHECK_LINE_RGB),
            (NEOBOT_DOCK_APP_TOP, NEOBOT_DOCK_APP_TOP_RGB),
            (NEOBOT_DOCK_APP_BOTTOM, NEOBOT_DOCK_APP_BOTTOM_RGB),
            (NEOBOT_DOCK_LIST_TOP, NEOBOT_DOCK_LIST_TOP_RGB),
            (NEOBOT_DOCK_LIST_BOTTOM, NEOBOT_DOCK_LIST_BOTTOM_RGB),
            (NEOBOT_ROUTINE_ICON, NEOBOT_ROUTINE_ICON_RGB),
            (RAKAZO_BOT_3, RAKAZO_BOT_3_RGB),
            (RAKAZO_BOT_4, RAKAZO_BOT_4_RGB),
            (RAKAZO_BOT_6, RAKAZO_BOT_6_RGB),
            (RAKAZO_BOT_7, RAKAZO_BOT_7_RGB),
            (RAKAZO_EVENT_TAG_COMPUTER, RAKAZO_EVENT_TAG_COMPUTER_RGB),
            (RAKAZO_EVENT_TAG_RECORD, RAKAZO_EVENT_TAG_RECORD_RGB),
        ] {
            let h = hex.strip_prefix('#').expect("hex 形");
            let (r, g, b) = (
                u8::from_str_radix(&h[0..2], 16).expect("r"),
                u8::from_str_radix(&h[2..4], 16).expect("g"),
                u8::from_str_radix(&h[4..6], 16).expect("b"),
            );
            assert_eq!((r, g, b), rgb, "hex↔rgb 失配：{hex}");
        }
        assert_eq!(ALL_PRIMITIVES.len(), 98, "加色必须同步此数");
    }

    /// 状态前景色必须**实测**达 WCAG AA（4.5），不是注释里写个数字。
    ///
    /// ## 为什么这条门必须存在
    ///
    /// 2026-10-27 实测：CSS 的 diff `+` 行用 `#10B981`，在奶油底上对比度只有
    /// **2.54** —— 而本 crate 里最接近的成功绿 `RAKAZO_LIGHT_SUCCESS #228B3B`
    /// 也只有 **4.17**，同样不达 AA。两处都不是「差不多的绿」，是**读不清的字**。
    /// 若不立门，下一次换色又会凭手感挑一个「看着挺好」的绿。
    ///
    /// 变异探针：把任一 `STATE_*_FG` 换成 `#10B981` / `#228B3B` ⇒ 本测红。
    #[test]
    fn state_foreground_contrast_aa() {
        use crate::nt_theme::contrast_ratio;
        // (前景, 背景, 用途) —— 背景取该档的**主表面**。
        let cases = [
            (STATE_SUCCESS_FG, CREAM_50, "明档成功前景 on CREAM_50"),
            (STATE_DANGER_FG, CREAM_50, "明档危险前景 on CREAM_50"),
            (STATE_SUCCESS_FG_DARK, DARK_CANVAS, "暗档成功前景 on DARK_CANVAS"),
            (STATE_DANGER_FG_DARK, DARK_CANVAS, "暗档危险前景 on DARK_CANVAS"),
        ];
        for (fg, bg, label) in cases {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 4.5,
                "{label} 对比度 {ratio:.2} 低于 WCAG AA 4.5（前景 {fg} / 背景 {bg}）"
            );
        }
    }

    /// 对照：证明上面那条门**不是恒真** —— 已知不合格的两个绿必须被判红。
    ///
    /// 这是「新门先证明自己会失败」的机器版：不靠人记，靠一条断言把
    /// 「门的判据真能分辨好坏」钉住。删掉 `state_foreground_contrast_aa` 的
    /// `assert!` 时本测仍绿（它测的是同一个 `contrast_ratio`），但那时
    /// **两条门一起失效** —— 所以这里同时断言合格色的比值确实 ≥4.5。
    #[test]
    fn state_contrast_gate_rejects_known_bad_greens() {
        use crate::nt_theme::contrast_ratio;
        // 两个实测不合格的绿（CSS 曾用 / crate 曾有的装饰绿）。
        for bad in ["#10B981", RAKAZO_LIGHT_SUCCESS] {
            let ratio = contrast_ratio(bad, CREAM_50);
            assert!(
                ratio < 4.5,
                "对照组失效：{bad} 竟达 AA（{ratio:.2}）⇒ 说明本测已不能分辨好坏，                 须重挑对照组"
            );
        }
        // 合格色必须真的合格（防「两条都是恒假」）。
        assert!(contrast_ratio(STATE_SUCCESS_FG, CREAM_50) >= 4.5);

    }
}
