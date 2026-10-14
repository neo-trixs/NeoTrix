# NeoTrix Architecture Decision Records

> Format: MADR 4.x + NeoTrix extensions (`sim-id`, `quality-attributes`, `requirements`,
> `supersedes`/`superseded-by`, `commits`). Template: [0000-template.md](0000-template.md).
> Rules: R-P244 (Spike-first-ADR-second), R-P249 (ADR lint standard), R-P268 (落地门).
> ADRs are immutable — only `status` changes; supersession is bidirectional.

## Index

| ADR | Title | Status | Date | SIM |
|-----|-------|--------|------|-----|
| [0000](0000-template.md) | Template (do not use directly, copy it) | — | — | — |
| [0001](0001-precommit-bypass-oom-preexisting.md) | Pre-commit Bypass (OOM) — Preexisting | accepted | 2026-09-21 | SIM-20 |
| [0002](0002-merge-unverified-tests-ci-backstop.md) | Merge Unverified Tests — CI Backstop | accepted | 2026-09-21 | SIM-27 |
| [0003](0003-retire-dead-fitness-guards.md) | Retire Dead Fitness Guards | accepted | 2026-09-21 | SIM-34 |
| [0004](0004-sdb-fail-closed-flip.md) | SDB-05 阻断翻转路径（分谓词三阶段） | proposed | 2026-09-22 | SIM-42 |
| [0005](0005-seal-threat-model-skeleton.md) | SEAL 威胁模型骨架 | proposed | 2026-09-22 | SIM-42 |
| [0006](0006-decision-landing-anchor.md) | 决策落地必须锚在可验产物上（ADR 落地面） | accepted | 2026-10-12 | SIM-54 |

> ⚠️ **索引是门的一部分**：`plugins/scripts/ops/check_adr_landing.py` 判定每篇 ADR 都必须在
> 上面出现（否则按索引找它的读者读不到它的状态）。新增 ADR 请同时加这一行。
>
> ⚠️ **本表不是落地证明**：`0004` / `0005` 仍是 `proposed` 且 `decision-makers`
> 为「L5 待签」。若下游文档把它们当既成事实在用（如
> `ABSORPTION-ROUND11.md:32` 称 ADR-0004 的 Stage 门为「生产形态」），
> **那是引用方的漂移，不是本表的漂移** —— 落地门只兜机械面，语义面需人判。

## Conventions

1. Numbering: sequential `NNNN-short-title.md`. Check this index before creating.
2. Status enum: `proposed | accepted | landed | declined | rejected | deprecated | superseded`.
   - **`declined` = 决定不做**（`canmi21/rfcs` `process/2026-1011-10` 的判据：
     「为什么没做」和「为什么做」同等重要）。它不是失败，是一条被留档的理由。
   - **`landed` 必须有 `commits:`**（见约定 6）—— 落地不能自称，要有可验到的产物。
3. Dates: ISO-8601 (`YYYY-MM-DD`).
4. Every ADR links its SIM-ID when a SIM trigger applied; every SIM-triggered ADR cites evidence, not preference.
5. Supersession must be bidirectional: A.supersedes=[B] ⟺ B.superseded-by=[A]. Stale pointers fail review.
6. **`commits`: `[<hash>, …]`, 一行，可空。** 仅 `landed` 强制非空，且**每个
   hash 都必须能在本仓验到**（`git cat-file -e <hash>^{commit}`）。
   熔炼自 `canmi21/rfcs` `process/2026-1011-12-planning-in-rfcs` 的
   「landed RFC names at least one commit, and each is checked to exist」——
   见 `docs/architecture/ABSORPTION-DREAM-2026-10-12.md` 的取材与许可记录。
   门：`bash plugins/scripts/ops/check_adr_landing.py`（自带 `--selftest`）。
7. **引用只走 ADR 号**（`ADR-0004`），不写文件路径 —— 文件改名/拆分会连带打断引用。
   同一原则见 `AGENTS.md`「按章节名引用，⛔不用行号」。
