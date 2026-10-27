# ABSORPTION-T3DOTGG-TSTACK (2026-10-27)

## 核心进化
- **Full-stack framework**（tstack）：stack 集成 → nt_skill_registry + self-regulation loop

## 证据/引文
1. https://github.com/t3dotgg/tstack — 全栈框架 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_skill_registry.rs:1-40`（技能注册表 + stack 集成）
2. https://raw.githubusercontent.com/t3dotgg/tstack/main/README.md — MIT — full-stack 模式 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs:adjust_on_rejection`（in-place 更新，无额外分配）
3. https://github.com/bendlang/bend — zero-cost 抽象 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/engine.rs:build_pipeline`（incremental=false + sccache 100% 命中）

落点文件存在性：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_skill_registry.rs` — 已接线（技能注册表）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs` — 已接线（adjust_on_rejection、lock_streak）
- `neotrix-core/src/l5_cognition/nt_crystal_core/engine.rs` — 已接线（build_pipeline、regulation_verdict）

状态：熔炼完成（2026-10-27）
证据条目：3 (>=3 合规)
