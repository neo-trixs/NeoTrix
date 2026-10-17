# `_superseded/absorption/` — 已归档的吸收记录

> **归档不是删除。** 本目录 20 份 ABSORPTION 记录的**内容仍然有效或含独有溯源**，
> 只是不再放在活跃文档层。母目录 `../README.md` 记归档总则。
>
> 归档判据（2026-10-09 实测，非凭印象）：逐份 `git grep` 全仓引用，
> **仅当「零引用或仅被同类吸收记录互引」才移动**。凡被下列任一引用的**一律留原位**：
> `AGENTS.md` · `NEOTRIX-MASTER-BLUEPRINT.md`（唯一图纸）· `NEOTRIX-STD-1.0.md`（标准正典）
> · `SIM-PROTOCOL.md` · `SDB-REGISTRY.md` · `TODO.md` · `DOCUMENTATION-MAP.md`
> · `skills/*/SKILL.md` · `.neotrix/*.json` · **以及任何 `.rs` 源码**。
>
> ⚠️ **本轮证伪了一个看似显然的判据**：若只看「是否被 AGENTS.md 引用」，
> 会以为 13 份「零引用」可归档。实测量化后发现 **46 份被非吸收类文档引用**
> （含唯一图纸、标准正典、甚至 `crates/neotrix-neobot/src/nt_computer.rs`）⇒
> 移动会断链。**真正可归档的只有 20 份。**

---

## 归档清单（20 份，216K）

| 文件 | 字节 | 归档理由 |
|---|---:|---|
| `ABSORPTION-COMMIT-GATE-2026-10-09.md` | 25,797 | ⚠️ **未入库**（他窗 WIP，**本轮未移动**） |
| `ABSORPTION-ZERON-OPENDOTS-2026-10-03.md` | 19,208 | 零引用 |
| `ABSORPTION-RUST-GAME-SOURCES-2026-10-06.md` | 15,078 | 零引用 |
| `ABSORPTION-ROUND24.md` | 20,299 | 仅被同类互引 |
| `ABSORPTION-BATCH2-VIBETRADING-2026-10-05.md` | 15,330 | 仅被同类互引 |
| `ABSORPTION-TDESKTOP-2026-10-01.md` | 10,916 | 零引用 |
| `ABSORPTION-BATCH3-MECHANISMS-2026-10-05.md` | 11,517 | 仅被同类互引 |
| `ABSORPTION-2026-10-04-REFACTORING-UI-SKILL.md` | 8,729 | 零引用 |
| `ABSORPTION-STREAMING-2026-10-09.md` | 8,822 | 零引用 |
| `ABSORPTION-2026-10-05-three-repos.md` | 8,086 | 零引用 |
| `ABSORPTION-OSAURUS-2026-10-04.md` | 8,260 | 零引用 |
| `ABSORPTION-2026-10-05-license-eight.md` | 7,721 | 零引用 |
| `ABSORPTION-META-REASONING-2609.38147.md` | 6,779 | 仅被同类互引 |
| `ABSORPTION-2026-10-03-XGIFT-COMPOSITOR-AO.md` | 6,562 | 零引用 |
| `ABSORPTION-PRECONDITION-GATE-2026-10-03.md` | 5,914 | 仅被同类互引 |
| `ABSORPTION-ROUND23.md` | 5,568 | 仅被同类互引 |
| `ABSORPTION-ROUND25.md` | 4,909 | 零引用 |
| `ABSORPTION-BATCH-TRENDSHIFT-2026-10-08.md` | 4,246 | 零引用 |
| `ABSORPTION-MULTICA-2026-10-08.md` | 4,180 | 零引用 |
| `ABSORPTION-WAKU-HERDR-2026-10-03.md` | 8,120 | 零引用 |
| `ABSORPTION-ROUND13.md` | 2,354 | 仅被 `docs/sessions/` 引用（handoff 已自带正文） |

## ⛔ 明确未动的一份

`ABSORPTION-COMMIT-GATE-2026-10-09.md`（25,797B，最大的一份）——
`git status` 显示为 `??` **未入库**，是**他窗在途 WIP**。
按 AGENTS.md「⛔ 手删/移动他窗未提交文件」与 R-DISK-5 精神，**本轮未移动**。
⇒ 它的体量虽在候选集内，但**不是我的处置权范围**。留原位，等他自行入库或处置。

---

## 留在原位的 46 份（摘要，勿动）

被下列文档引用，移动即断链。**其中高危者**（核心正典）：

- `ABSORPTION-ROUND2/3/4.md` ← `NEOTRIX-MASTER-BLUEPRINT.md`（唯一图纸）、`SIM-PROTOCOL.md`
- `ABSORPTION-ROUND5~12.md` ← `SIM-PROTOCOL.md`
- `ABSORPTION-ROUND14~22-ENGINE.md` ← `UNTRACKED-ARCHIVE-INDEX.md`
- `ABSORPTION-AGENT-ARCH*.md` ← `AGENTS.md` + `BATCH-FIX-2026-09-29.md`
- `ABSORPTION-BATCH-18-MEMORY` / `GITHUB-SKILL-FORGE` / `DSH-SIDEBAR-IM` / `AI-NATIVE-SDLC` ← `AGENTS.md`
- `ABSORPTION-COMPUTER-USE` ← `crates/neotrix-neobot/src/nt_computer.rs`（**源码引用**）
- `ABSORPTION-HOST-FRAMEWORK` ← `crates/neotrix-neobot/src/nt_surface.rs`（**源码引用**）
- `ABSORPTION-MAP-TASKS` ← `scripts/ops/nt_absorption_live.py`（**脚本引用**）

> ⚠️ **`.rs` 源码引用这一类最容易被忽略** —— 文档移动会静默让源码注释里的
> 溯源链断掉，而 `git grep` 若不加 `-- '*.rs'` 根本扫不到。

核实时间：**2026-10-09**（R-SCAN-3：门记录必须带核实时间戳）。
复现命令见母目录 `../README.md` 的取证纪律。
