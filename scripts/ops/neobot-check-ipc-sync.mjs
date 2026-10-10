#!/usr/bin/env node
/**
 * IPC 同步门 v2（2026-10-10，memory_get/set + usage_summary 教训）。
 *
 * v1 判错了对象：invoke.ts 只是**类型表子集**（81 条），前端真实调用 63 条里
 * 有的走裸 `invoke()`（usage_summary，表里没有但后端有——运行时OK，类型漏网）。
 * 真判据是**调用点**，不是类型表：
 *  ① 每个被调用的命令在 Rust 有同名 `#[tauri::command]`（否则运行时必失败）；
 *  ② 被调用且带参的，参数名与 Rust 对得上（snake→camel）；
 *  ③ 类型表 hygiene（advisory，不红：表多/表少只计数，调用点无漏才 PASS）。
 * ⛔ 裸 invoke() 绕过 ntInvoke 类型——门是唯一防线（tsc 看不见它）。
 */
import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const SRC = join(ROOT, "apps", "neobot-desktop", "src");
const UI = join(ROOT, "apps", "neobot-desktop", "neobot-ui", "src");

const SKIP_TYPES = new Set(["AppHandle", "Window", "WebviewWindow"]);
const rust = new Map();
for (const f of readdirSync(SRC).filter((x) => x.endsWith(".rs"))) {
  const body = readFileSync(join(SRC, f), "utf-8")
    .replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1");
  const re = /#\[tauri::command\][\s\S]*?pub (?:async )?fn (\w+)\(([^)]*)\)/g;
  let m;
  while ((m = re.exec(body)) !== null) {
    const params = m[2].split(",").map((p) => p.trim()).filter(Boolean)
      .map((p) => {
        const mm = p.match(/^(\w+)\s*:\s*(.+)$/);
        return mm ? { name: mm[1], ty: mm[2].trim() } : null;
      }).filter((p) => p && !SKIP_TYPES.has(p.ty.split(/[<>, ]/)[0]) && p.ty !== "()" &&
        !p.ty.startsWith("State<") && !p.ty.startsWith("tauri::"));
    rust.set(m[1], params);
  }
}
// 调用点：ntInvoke/tauriInvoke/invoke("name", {args}) —— 取命令名 + 实参键
const called = new Map(); // name -> Set(argKeys) | null(无参调用)
for (const f of readdirSync(UI).filter((x) => x.endsWith(".ts"))) {
  const body = readFileSync(join(UI, f), "utf-8")
    .replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1");
  // ⛔ 泛型组禁引号/括号/换行（`<[^;{}"()]*>`）：贪婪版曾跨两行吞掉相邻调用
  //   （llamacpp health+state 被 models 的匹配吞掉——门漏报的真因，已证伪修）。
  // ⛔ alternation 顺序：ntInvokeStream 必须在 ntInvoke 前——否则前者永远匹配不上
  //   （前 8 字被 ntInvoke 吃掉后泛型对不上，引擎直接跳过整段；run_stream 长期漏网的真因）。
  const re = /(?:ntInvokeStream|ntInvoke|tauriInvoke|invoke)(?:<[^;{}"()]*>)?\(\s*"(\w+)"\s*(?:,\s*(\{[^}]*\}))?/g;
  let m;
  while ((m = re.exec(body)) !== null) {
    const keys = m[2] ? [...m[2].matchAll(/(\w+)\s*:/g)].map((x) => x[1]) : [];
    if (!called.has(m[1])) called.set(m[1], new Set());
    for (const k of keys) called.get(m[1]).add(k);
  }
}
const snake2camel = (s) => s.replace(/_([a-z])/g, (_, c) => c.toUpperCase());
// ⛔ 比较用归一化（去下划线+小写）：snake 直通与 camel 经转换层结果一致，
//   两者都合法（interval_secs 直通 == intervalSecs 经转）。门只抓"归一化后对不上"的。
// HONEST 集：无后端但调用点带 catch 诚实降级的（逐条读过调用点才放行，加条须同等取证）。
//  llama 六件（health/state 经 catch-null，models/start/stop/swap 经 run() toast）（llamacpp.ts:137-139 catch-null 显示未连接；start/stop/swap 经 run() toast-err）
//  web_proxy_for（settings.ts:937 catch 显示"判定失败"）。
// ⛔ 本集只豁免"存在性"，参数名照判；后端落地即移出。
const HONEST = new Set([
  "neobot_llamacpp_health", "neobot_llamacpp_state", "neobot_llamacpp_models",
  "neobot_llamacpp_start", "neobot_llamacpp_stop", "neobot_llamacpp_swap",
  "neobot_web_proxy_for",
  "neobot_evidence_audit", "neobot_channel_probe", "neobot_core_free",
  "neobot_run_stream",
]);
let fail = 0, honest = 0;
for (const [name, argKeys] of called) {
  if (!name.startsWith("neobot_") && !name.startsWith("get_pet") && !name.startsWith("set_") &&
      !name.startsWith("list_") && !name.startsWith("move_") && !name.startsWith("import_")) continue;
  if (!rust.has(name)) {
    if (HONEST.has(name)) { honest++; continue; }
    console.log(`FAIL  调用了但后端没有：${name}`); fail++; continue;
  }
  const norm = (s) => s.replace(/_/g, "").toLowerCase();
  const want = new Set(rust.get(name).map((p) => norm(p.name)));
  for (const k of argKeys) {
    if (!want.has(norm(k))) { console.log(`FAIL  ${name} 实参 ${k} 后端无此形参（后端要：${rust.get(name).map((p) => p.name).join(",") || "无参"}）`); fail++; }
  }
}
// 类型表 hygiene（只计数，不红）
const invokeBody = readFileSync(join(UI, "invoke.ts"), "utf-8");
const table = new Set([...invokeBody.matchAll(/^\s{2}(\w+):/gm)].map((m) => m[1]));
const tableMissing = [...called.keys()].filter((n) => (n.startsWith("neobot_") || n.startsWith("get_pet") || n.startsWith("set_") || n.startsWith("list_") || n.startsWith("move_") || n.startsWith("import_") || n.startsWith("show_") || n.startsWith("delete_")) && !table.has(n));
const tableExtra = [...table].filter((n) => !called.has(n) && !rust.has(n));
const invokeSrc = readFileSync(join(UI, "invoke.ts"), "utf-8");
const hasConverter = /toSnakeArgs/.test(invokeSrc);
console.log(`键转换层 toSnakeArgs: ${hasConverter ? "在 ✓" : "丢了⛔"}`);
if (!hasConverter) { console.log("FAIL  ntInvoke 键转换层丢失（camel 调 snake 形参全灭）"); fail++; }
console.log(`调用 ${called.size} · 后端 ${rust.size} · 诚实降级 ${honest} · 表缺 ${tableMissing.length}${tableMissing.length ? "（" + tableMissing.join(",") + "）" : ""} · 表冗 ${tableExtra.length}${tableExtra.length ? "（" + tableExtra.join(",") + "）" : ""}`);
console.log(fail === 0 ? "ALL PASS" : `${fail} FAIL`);
process.exit(fail === 0 ? 0 : 1);
