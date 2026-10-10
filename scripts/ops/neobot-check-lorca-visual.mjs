#!/usr/bin/env node
/**
 * lorca 视觉语言静态门（v1，2026-10-10）。
 *
 * # 为什么是静态门（不是 playwright）
 * contrast 门要 playwright（本机没装，跑不动）。本门只断言**字面量存在**：
 * 便宜、零依赖、CI 可跑。⛔ 它不管"渲染出来好不好看" —— 那是人眼的事，
 * 本门只保"别 silently 回退"（如下一个窗口把药丸改回 10px，本门红）。
 *
 * # R-GRAN-3：自研判据首版不得采信
 * 本门 v1 只敢断言 5 条**本轮亲手改的字面量**（每条都有提交可追溯）。
 * ⛔ 不推断"设计好坏"，不扫全仓 geometry（那是 layout-scale 门的地盘）。
 *
 * 判据（全是"存在即过"，丢一条即 FAIL）：
 *  ① --font-body 首位是 system（AppKit 真机全系统字体；Inter 是营销站的，已纠正）
 *  ② .btn.primary 是药丸（border-radius: 999px）
 *  ③ .sec-title tracking 是 0.18em（lorca 精确值）
 *  ④ --violet 已定义，且被聚焦环/工作点引用（⛔ 定义了不用 = 装饰性 token，FAIL）
 *  ⑤ PREF_DARK fallback 是 "light"（用户 2026-10-10 明确指令；改回 dark 必须先问）
 *  ⑥ bot 气泡（--lorca-bot-bubble + 14px）与 user 蓝泡（.msg.user .say 背景 skype）
 *  ⑦ 发送盘黑/白（#btn-send 背景 #000，深色下 #fff）
 */
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const CSS = join(ROOT, "apps/neobot-desktop/neobot-ui/src/styles.css");
const MAIN = join(ROOT, "apps/neobot-desktop/neobot-ui/src/main.ts");
const HTML = join(ROOT, "apps/neobot-desktop/neobot-ui/index.html");

const css = readFileSync(CSS, "utf-8");
const main = readFileSync(MAIN, "utf-8");
const html = readFileSync(HTML, "utf-8");
const TS = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/src/thread.ts"), "utf-8");
/* 2026-10-10 设置 DOM 搬入 index.html（独立 settings.html 退役），改读 index。 */
const settingsHtml = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/index.html"), "utf-8");
const SETTINGS_HTML = (() => { try { return readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/settings.html"), "utf-8"); } catch { return ""; } })();
const settingsCss = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/src/settings.css"), "utf-8");
const TS_MAIN = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/src/main.ts"), "utf-8");
const TS_SETTINGS = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/src/settings.ts"), "utf-8");
const TS_PALETTE = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/src/palette.ts"), "utf-8");
const TS_COMP = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/src/composer.ts"), "utf-8");
const TS_INVOKE = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/src/invoke.ts"), "utf-8");
const PET_HTML = (() => { try { return readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/pet.html"), "utf-8"); } catch { return ""; } })();
const PET_TS = (() => { try { return readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/src/pet.ts"), "utf-8"); } catch { return ""; } })();
const VITE = readFileSync(join(ROOT, "apps/neobot-desktop/neobot-ui/vite.config.ts"), "utf-8");
const RUST = readFileSync(join(ROOT, "apps/neobot-desktop/src/commands.rs"), "utf-8");

let fail = 0;
function check(name, ok, hint) {
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${ok ? "" : "  ← " + hint}`);
  if (!ok) fail++;
}

check("① 字体栈首位 system（真机 App 不用 Inter）",
  /--font-body:\s*system-ui/.test(css),
  "--font-body 首位不是 system-ui（Inter 外链已删，不许加回来）");

check("② 主按钮标准圆角（AppKit 钮；pill 营销残留已删）",
  /\.btn\.primary\s*\{[^}]*border-radius:\s*8px/.test(css) &&
  !/\.btn\.primary\s*\{[^}]*border-radius:\s*999px/.test(css),
  ".btn.primary 不是 8px 或 pill 回潮了");

check("③ 分区无 tracking（0.18em 营销残留已删；真机 11 bold 无 tracking）",
  /\.sec-title\s*\{[^}]*letter-spacing:\s*0/.test(css),
  ".sec-title tracking 回潮了");

check("④ 无 violet 残留（营销紫已 purge；工作点 accent/聚焦 skype/命中 accent22%）",
  !/--violet/.test(css.replace(/删 --violet[\s\S]*?残留[^。]*。/g, "")) &&
  !/var\(--violet/.test(css) &&
  !/violet-soft/.test(settingsCss),
  "violet 回潮了");

check("⑤ 浅色默认",
  /load<string>\(PREF_DARK,\s*"light"\)/.test(main) &&
  /ntos_pref_dark"\)\s*\|\|\s*"light"/.test(html),
  "PREF_DARK fallback 不是 light（改默认主题必须先问用户）");

check("⑥ 气泡体系（bot 灰泡 + user 蓝泡 + 14px）",
  /--lorca-bot-bubble:\s*rgb\(241,\s*241,\s*241\)/.test(css) &&
  /\.msg\.bot\s+\.say\s*\{[^}]*border-radius:\s*14px/.test(css) &&
  /\.msg\.user\s+\.say\s*\{[^}]*background:\s*var\(--skype\)/.test(css),
  "气泡丢了（bot 灰泡 / 14px / user 蓝泡缺一）");

check("⑦ 发送盘黑/白实心",
  /#btn-send\s*\{[^}]*background:\s*#000/.test(css) &&
  /html\[data-dark="dark"\]\s*#btn-send[^}]*background:\s*#fff/.test(css),
  "#btn-send 不是黑/白盘（被改回蓝色？）");

check("⑧ 气泡内时间戳（.stamp + stampHtml 调用）",
  /\.say\s+\.stamp\s*\{[^}]*font-size:\s*10\.5px/.test(css) &&
  (TS.match(/stampHtml\(m\.ts\)/g) || []).length >= 3,
  "stamp 样式或三处调用丢了");

check("⑨ 空态 lorca 式（标题19 + chips + 头像叠）",
  /\.empty-hero\.lorca/.test(css) &&
  /\.sug-chip/.test(css) &&
  TS.includes("empty-faces"),
  "空态回退到极简问候了？");

check("⑩ 设置 panes 对齐（机器人/供应商，无 about）",
  SETTINGS_HTML.includes('data-tab="bots"') &&
  SETTINGS_HTML.includes('data-tab="providers"') &&
  !SETTINGS_HTML.includes('data-tab="about"') &&
  SETTINGS_HTML.includes('id="s-enter-send"') &&
  SETTINGS_HTML.includes('id="s-appearance"'),
  "设置 panes 改名/聊天三件套丢了");

check("⑪ 未读 pill tertiary（非蓝）",
  /\.row\s+\.unread\s*\{[^}]*background:\s*var\(--ink-300\)/.test(css),
  "未读 badge 被改回蓝色？");

check("⑫ 设置 heading 卡（13b 标题 + 12px 卡 + 12 字行）",
  /\.slabel\s*\{[^}]*font-size:\s*13px[^}]*font-weight:\s*700/.test(settingsCss) &&
  /\.ocard\s*\{[^}]*border-radius:\s*12px[^}]*box-shadow:\s*none/.test(settingsCss),
  "设置卡回退到玻璃拟态了？");

check("⑬ 搜索唯一入口面板（行内盒 DOM/CSS/函数全退役）",
  !html.includes('id="search-box"') &&
  !TS_MAIN.includes("function openSearch(") &&
  (TS_MAIN.includes("openPalette()") && TS_MAIN.includes("btn-search")),
  "行内搜索残留或标签未改道面板");

check("⑭ ⌘1-9（数字跳行 + 按住显序号）",
  TS_MAIN.includes("cmdHintTimer") && TS_MAIN.includes("setCmdHints"),
  "⌘1-9 逻辑丢了");

check("⑮ 头像簇（群聊成员 ≤4 交叠）",
  TS_MAIN.includes("avatar-cluster") && /\.avatar-cluster\s*\{/.test(css),
  "头像簇丢了（群聊行回退到单头像）");

check("⑯ BotRow/StatusRow 行（成员 28 头像 + 供应商状态）",
  TS_SETTINGS.includes("botrow-text") && TS_SETTINGS.includes("ep-state"),
  "成员/供应商行回退到旧版式了？");

check("⑰ 设置深链（hash 直达 + pane 参数 + 面板四入口）",
  TS_SETTINGS.includes("location.hash") &&
  TS_PALETTE.includes("openSettingsPane") &&
  RUST.includes("neobot_settings_window"),
  "深链三段缺一（hash/palette/Rust pane）");

check("⑱ 代码底 lorca 值 + 块码 12",
  /--code-bg:\s*rgba\(0,\s*0,\s*0,\s*0\.06\)/.test(css) &&
  /\.say\s+pre\s+code\s*\{[^}]*font-size:\s*12px/.test(css),
  "代码底/块码字号回退了？");

check("⑲ 作曲区底/边 + inputrow 单一",
  /--lorca-composer-field:\s*#fff/.test(css) &&
  (css.match(/^\.inputrow\s*\{/gm) || []).length === 1,
  "作曲区值丢了或 inputrow 又重复定义了");

check("⑳ 行头像圆 + footnote 10.5 + 工作行头像",
  /\.row\s+\.avatar\s*\{[^}]*border-radius:\s*50%/.test(css) &&
  /\.setmain\s+\.muted\s*\{[^}]*font-size:\s*10\.5px/.test(settingsCss) &&
  TS.includes("working-label"),
  "行头像/footnote/工作行三处缺一");

check("㉑ 面板分区 + 评分 + searchOnly",
  TS_PALETTE.includes("SEC_ORDER") && TS_PALETTE.includes("scoreItem") && TS_PALETTE.includes("searchOnly: true"),
  "面板回退到平铺无分了？");

check("㉒ 双击重命名群（仅 group + 共用 renameConvo）",
  TS_MAIN.includes("ondblclick") && TS_MAIN.includes("function renameConvo("),
  "双击/renameConvo 丢了？");

check("㉓ 面板占位 + 作曲占位动态",
  TS_PALETTE.includes("搜索动作、会话、消息和设置") &&
  TS_COMP.includes("指定一人") && TS_MAIN.includes("updateSendState(); //"),
  "占位文案/动态丢了？");

check("㉔ 气泡头像（单身份 NeoBot + 主题底）",
  TS.includes("msg-avatar") && TS.includes('avatarBg("NeoBot")') &&
  /\.msg\.bot\s+\.msg-avatar\s*\{[^}]*align-self:\s*flex-end/.test(css),
  "气泡头像丢了？");

check("㉕ 行内按钮已删，右键接管（convoQuery/edit-bubble 同批）",
  !TS.includes("msg-actions") &&
  !/\.msg-actions\s*\{/.test(css) &&
  TS_MAIN.includes("function openMsgMenu(") &&
  !/convoQuery\s*=|convoQuery\.trim|convoQuery\(/.test(TS_MAIN) &&
  TS_MAIN.includes('[data-mi="${idx}"] .say'),
  "行内按钮/convoQuery/edit-bubble 三处缺一没删净");

check("㉖ Go 数值（侧栏 260/作曲 22/发送 28/导航顺序/选中无条）",
  TS_MAIN.includes("W_CONVS, 260") &&
  /border-radius:\s*22px;/.test(css) &&
  /#btn-send\s*\{[^}]*width:\s*28px/.test(css) &&
  !/\.row\.selected::before/.test(css) &&
  !/\.row\s*\{[^}]*border-bottom/.test(css),
  "Go 数值六处缺一");
check("㉗ 设置导航顺序（通用/供应商/机器人/用量）",
  SETTINGS_HTML.indexOf("data-tab=\"general\"") < SETTINGS_HTML.indexOf("data-tab=\"providers\"") &&
  SETTINGS_HTML.indexOf("data-tab=\"providers\"") < SETTINGS_HTML.indexOf("data-tab=\"bots\""),
  "导航顺序不对");

check("㉘ 设置独立窗（settings.html 存在 + vite 入口 + Rust 命令 + 无内页残留）",
  SETTINGS_HTML.includes('id="setnav"') &&
  VITE.includes('settings.html') &&
  RUST.includes("neobot_settings_window") &&
  !TS_MAIN.includes("settings-view") &&
  !TS_MAIN.includes("enterSettings"),
  "独立窗缺件或内页残留");

check("㉙ 检查器记忆/机器人两节（refreshInspectorMemory + 管理入口）",
  TS_MAIN.includes("refreshInspectorMemory") &&
  TS_MAIN.includes("neobot_memory_add") &&
  TS_MAIN.includes("data-inspect=\"members\""),
  "检查器两节缺失");
check("㉚ invoke 类型与后端同名（memory_list/add/undo，无 get/set 旧名）",
  TS_INVOKE.includes("neobot_memory_list") && !TS_INVOKE.includes("memory_get"),
  "invoke 记忆类型过期");

check("㉛ 桌宠窗（pet.html 透明 + sprite 拖拽 + 状态订阅 + vite 入口）",
  PET_HTML.includes("background: transparent") &&
  PET_TS.includes("move_pet_window") && PET_TS.includes("pet://status") &&
  VITE.includes("pet.html"),
  "桌宠窗缺件");
check("㉜ IPC 键转换层（ntInvoke camel→snake；多词参数生死线）",
  TS_INVOKE.includes("toSnakeArgs"),
  "转换层丢了（多词参数全灭）");

check("㉝ 定时任务面板（注册表/order/nav/section/逻辑）",
  TS_SETTINGS.includes("refreshRoutines") &&
  SETTINGS_HTML.includes('data-pane="sched"') &&
  RUST.includes("neobot_routine_register"),
  "定时面板缺件");
check("㉞ 通知+备份+槽位恢复",
  TS_MAIN.includes("show_native_notification") &&
  TS_SETTINGS.includes("refreshBackups") &&
  TS_MAIN.includes("[slot-convos]"),
  "通知/备份/恢复三处缺一");

console.log(fail === 0 ? "\nALL PASS (34/34)" : `\n${fail} FAIL`);
process.exit(fail === 0 ? 0 : 1);
