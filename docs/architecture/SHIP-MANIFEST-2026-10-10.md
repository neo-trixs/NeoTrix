# SHIP MANIFEST — 可独立发布清单（2026-10-10 实测）

> 口径：SMzhi能独立装到干净机器并跑起来的才算 ship；能编译不算。
> 本文件是**现状记录**，改动发布面时同步改这里（R-SCAN-3 同理）。

## Tier 1：在发布流水线里（`.github/workflows/release.yml`）

| bin | features | targets | 前置 |
|---|---|---|---|
| `neotrix` | `self-update` | macos_x64/arm64, linux_x64, windows_x64 | `external-inputs.json` 已入库 ✅（fail-closed 门已满足） |

## Tier 2：有发布通道但不在统一流水线

| bin | 通道 | 备注 |
|---|---|---|
| `neobot-desktop` | Tauri (`apps/neobot-desktop`) | 需先 `npm run build`（`dist/` gitignored）；版本三元问题见发布审计 |
| `neobot` | 无 | ❌ 缺口：无 release job，有 `gateway-http` 特性门（默认 stub） |
| `ntcode` | 无 | ❌ 缺口：主对话终端，无 release job |
| `nt-crystal-serve` | 无 | ❌ 缺口： sorrow 配对端，无 release job |

## Tier 3：dev-only（不装运，CI 保证可编译即可）

`nt-evolution-exp` · `neotrix-shanhai-*`（6）· `neotrix-experience` · `neotrix-geoint`（已删）
`model-download`（已删）· `neotrix-douyin`（已删）· `neotrix-hf-catalog`（已删）
`nt-train-export` · `nt-source-score` · `nt_keywords` · `nt_pack_bench` · `nt_arch_debt`
`neotrix-trade-kb-{build,query}` · `uniffi-bindgen`（ios-bridge 门控）· `neobot-desktop`（见 Tier 2）

## 已知发布阻塞（审计结论，不在本轮改）

- `neotrix update` 默认构建是 stub（要真升级需 `--features self-update`，CI 已如此）
- 版本三元（0.23.0/0.24.0/0.21.0）+ `panic=abort` + keyring 默认：产品决策项
- `homebrew/neotrix.rb` 停在 v0.18.0（sha 占位）：发版时同步
