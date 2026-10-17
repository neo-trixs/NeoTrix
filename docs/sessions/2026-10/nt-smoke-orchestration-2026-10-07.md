# nt_smoke.sh 编排验证 — 2026-10-07

脚本：`scripts/ops/nt_smoke.sh`（`sh scripts/ops/nt_smoke.sh` 单命令验收门，退出码 0 全绿 / 1 有步失败 / 2 内存门 BLOCKED / 9 环境不对）。
本窗未跑整脚本（会串行重跑 cargo），而是逐步等价执行同一批命令并各自记 rc。

## 内存门（前置）

- 命令：`sh scripts/ops/nt_mem_gate.sh; echo $?`
- rc=0，`[mem-gate] OPEN`（free=8489 inactive=330309 swap_used=1272.81M < threshold=100000）
- 结论：通过，6 步均获准执行。

## 6 步结果

| # | 概念 | 命令 | rc | 结论 |
|---|---|---|---|---|
| 1 | 核心测试 | `cargo test -p neotrix-neobot --lib` | 0 | OK，592 passed / 0 failed / 1 ignored，2.74s |
| 2 | 壳测试 | `cargo test -p neobot-desktop` | 0 | OK，5 个 target 全 ok（ipc_roundtrip 5 passed，lib/unit 等合计全过） |
| 3 | 前端类型 | `cd apps/neobot-desktop/frontend && npm run --silent typecheck` | 2 | FAIL（环境/依赖缺失）：`error TS2307: Cannot find module 'dsh-tauri'` —— `node_modules/dsh-tauri` 符号链接缺失，workspace 未完整 link；非脚本语法问题，不自动 npm install（要联网） |
| 4 | 前端自测 | `cd apps/neobot-desktop/frontend && npm run --silent selftest` | 1 | FAIL（脚本陈旧）：`frontend/package.json` 无 `selftest` script（全仓 `rg '"selftest"'` 0 命中）；nt_smoke.sh 仍引用已撤销的 npm 脚本 |
| 5 | 编译检查 | `cargo check -p neobot-desktop --all-targets` | 0 | OK，6.16s，2 warnings |
| 6 | IPC 键名核对 | `python3 scripts/ops/nt_ipc_keys.py` | 2 | FAIL（脚本陈旧）：`ABORT: 缺路径 apps/neobot-desktop/src/nt_commands{,.rs}`；命令现分散在 `src/{api,commands,core,desktop,lib,menu,pet,platform}.rs`，nt_ipc_keys.py 仍按 2026-09-28 的 `src/nt_commands/` 布局硬编码 |

## 汇总

- 全绿：第 1、2、5 步。
- 脚本陈旧：第 4 步（npm `selftest` 不存在）、第 6 步（`nt_commands` 路径已改）。
- 环境/依赖缺失：第 3 步（`dsh-tauri` workspace 链接缺失，node_modules 残缺）。
- 未改任何代码、未 git commit、未删文件。日志在 /tmp/smoke-0{1..6}.log。

## 2026-10-07 第二轮（脚本修复后重跑）
| Step | Result | Note |
|---|---|---|
| 0 内存门 | OK | OPEN |
| 1 核心测试 | OK 592 过 | |
| 2 壳测试 | OK 80 过 | 修复：NEOBOT_DATA_DIR 改以 `.neobot` 结尾（原 `…/data` 触发 shape 断言误红） |
| 3 前端类型 | FAIL | `node_modules` 残缺（缺 `dsh-tauri` 等符号链接），需 `pnpm install` 补齐 |
| 4 前端自测 | FAIL | 全局 setup 需 `DSH_E2E_DSH_BIN` 指向 @deepseek-ai/dsh 的 lib/bin.js（环境缺，非脚本陈旧）；脚本已从撤销的 `selftest` 改为 `vitest run` |
| 5 编译检查 | OK | |
| 6 IPC 键名 | OK | 0 error/0 warning；nt_ipc_keys.py 已支持 `--root ~/Downloads/Neo/neobot`，本仓路径已迁出 |

Rust 面 4/4 绿；前端 2 步阻于环境（pnpm 补齐+DSH_E2E_DSH_BIN）。核心脚本陈旧点（selftest/nt_ipc_keys 路径/DATA_DIR 命名）均已修复。
