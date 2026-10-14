# L5/L1 分域 phase-0 清单（2026-10-14 实测行数，仅盘点不动码）

> 原则：分域是结构性改动，必须干净树＋逐域 strangler＋双遍构建。
> 共享树当前 500+ 未提交改动 —— 本窗只出清单，不动手。

## 体量（`.rs` 文件数）

| 域 | 规模 | 候选边界（按目录天然接缝） |
|---|---|---|
| `l5_cognition/nt_mind` | 392 | foundation/background_loop/handlers 按子目录切；先立字（各簇职责一句话）再搬 |
| `l1_action/nt_act` | 211 | trade/geo_seo/code 等子域已成形；`nt_infra_*` 8 件与 `nt_act` 混居是第一刀 |
| `l1_action/nt_io` | 182 | messaging/model_routing/provider 系先立字分组；对照 `nt_io_provider` 重名先消歧 |
| `l5_cognition/nt_crystal_core` | 58（含 plugins 孵化位 30+） | 内核/插件边界已有门（check-crystal-plugins）守住；分域不动此线 |

## 执行前置（缺一不开工）

1. 工作树干净（`git status --porcelain` 空）或独立 worktree。
2. 每域先补 ` cargo test -p neotrix --lib <module>` 绿基线（7 天内）。
3. 搬一个子目录 → `cargo check` → 相关门（layer-deps/crystal-plugins/orphan）→ 提交，两遍 `cargo clean && cargo build` 收尾。
4. 改跨层引用只走消费方本层 facade（OWNERSHIP.md 唯一通道）。
