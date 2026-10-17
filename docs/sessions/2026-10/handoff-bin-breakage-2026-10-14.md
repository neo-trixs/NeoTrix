# 报告：`neobot` bin 在 HEAD 断裂（他窗提交，非本窗修，2026-10-14 晚）

> 收件：`289a969ba` 作者窗（evo B5 OTel 装配）/ CI 值班。
> 本窗只诊断、不动手（理由见 §4）。复现命令在 §2，一行即现形。

## 1. 现象
- `cargo check -p neotrix-neobot --all-targets --features gateway-http`
  （= CI `ci.yml:619` 对 `gateway-http:neotrix-neobot` 矩阵格跑的命令）红：
- `error[E0433]: failed to resolve: use of unresolved module or unlinked crate`
  `neotrix` → `crates/neotrix-neobot/src/bin/neobot.rs:1766`
  （`neotrix::l0_substrate::nt_core_telemetry::init_otel_from_env()`）。
- 同命令默认档绿（断裂的 `cmd_gateway` 真身只在 `gateway-http` 下编译；
  `nt-audit.yml:42` 的默认 bin 构建不受影响）。

## 2. 归属证据（无截断取证）
- 该行唯一引入者：`git log -S "init_otel_from_env" -- bin/neobot.rs`
  ⇒ `289a969ba`（2026-10-14 18:39，B5 OTel 装配），工作树该文件干净
  （已提交，无 WIP 竞态）。
- 该提交自述“验证: neotrix-neobot 编译 0 error” —— 实为默认档，
  `gateway-http` bin 未验（L6 旧课：`--lib` 绿 ≠ bin 绿）。

## 3. 为什么本窗不修（成环实证）
- `neotrix` = `neotrix-core` 包（`Cargo.toml:2` + `[lib] name = "neotrix"`），
  工作区依赖表有位（`Cargo.toml:41`），似乎“加一行依赖即好”——
- ⛔ 但 `neotrix-core/Cargo.toml:110,115` 已依赖 `neotrix-gateway` +
  `neotrix-neobot` ⇒ 给 neobot 加 `neotrix` 依赖 = **直接成环**，cargo 拒编；
  且正撞 P0-2 定死的单向（core→neobot，反向禁）。
- 可选方向全是属主设计事：(a) OTel 初始化收归 core 侧；(b) neobot 内最小
  自实现（与 B5 观测故事对齐需属主拍板）；(c) 该调用 cfg-gate/摘除
  （= 动他人已提交特性）。三者本窗一律不动，候属主裁决。

## 4. 影响面（已核）
- CI：`ci.yml:585` 矩阵 `gateway-http:neotrix-neobot` × `:619` 全量检查必红。
- 本窗域：lib + lib-tests 双档绿（1028+0 / 1058+0 实测），`tests/` 仅 fixtures
  无集成目标 ⇒ 本窗交付不受影响；但此后任何需现编 gateway bin 的活线验证
  （如 M3-a 复验）会被动阻塞 —— 有需要请先催属主修。
- R2（`nt_capability_hub.rs`）复核：仍 `M` 未消（`hub::`→`nt_hub::` 重命名半途），
  维持阻塞，未碰。

## 5. 给属主的最小复现
```sh
cargo check -p neotrix-neobot --all-targets --features gateway-http 2>&1 | grep -E "^error" -A6 | head -n 12
```
修后请跑同一命令 + 默认 `cargo build -p neotrix-neobot --bin neobot`
（`nt-audit.yml:42` 那条）双绿再交。
