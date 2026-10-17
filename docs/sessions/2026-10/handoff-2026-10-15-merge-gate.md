# Handoff — P0-1 透传证明 + P0-2 分支合并门（2026-10-15 第二窗）

承接 `handoff-2026-10-15-verifier-p2p3.md`（E3-P2/P3 已闭）。本窗做「剩余项」里的
P0-1 与 P0-2，中途挖出一整类**搬迁遗留失效引用**，一并修了其中已证实的部分。

## 1. 提交

| 提交 | 内容 |
|---|---|
| `b7a3048d4` | P0-1：`--verify` 三级透传的中间级 + 顶层补测试（含变异自证） |
| `537e7ecdf` | P0-2：`check-merge-ready.sh` + 搬迁遗留引用修复 |
| `bf5f25520` | 台账回填 E4/E3-P2/E3-P3 关闭 |

## 2. P0-1：R-P79 透传证明

**缺口**：`with_verifier` 三级链里只有叶子级有 4 条测试，中间级（`NtInnerLoop`）
与顶层（`NtSmelter`）**各 0 条**。打错任一 `.clone()` ⇒ 全绿而校验器静默失效。

**新增 3 条 + 共享桩**：`CountingVerifier`（`#[cfg(test)] pub(crate)`，与 trait 同源）

| 测试 | 守哪一环 | 判据 |
|---|---|---|
| `test_inner_loop_passes_verifier_down_to_engine` | 中间级 | ① 注入⇒count>0 且 (lang,code)==围栏；② 无围栏⇒count==0 |
| `test_smelter_passes_verifier_down_to_inner_loop` | 顶层 | 同 ①② |
| `test_smelter_verifier_failure_blocks_success_record` | 顶层消费侧 | pass vs fail 配对：successes 1→0、reflux_queued 0→3 |

**变异自证**（探针已还原，`rg MUTATION` 零残留）：
- MUTATION-1 剪中间级 ⇒ **3 红**
- MUTATION-2 剪顶层 ⇒ **2 红，中间级测试仍绿** ⇒ 两级各守自己那一环，无重叠充数

## 3. 本窗抓到的假象（⑤⑥⑦）

### ⑤ 判据踩坑：`converged` 不是校验失败的信号

最初断言「校验失败 ⇒ `converged == 0`」，实测 **fail 轮也是 1**。根因：
`ApproveHuman` 把 `RetryFailed` 需求单**全批准** → `resolved` 非空 → `audited=true`
→ 内需清空即收敛（`nt_crystal_dialogue.rs` drive 的 ② 条款）。
**收敛 ≠ 完成**。真正的失败信号是 `successes` 不记 + 失败需求单进回流队列。

⇒ 教训：**红测先分清是断言错还是实现错**。配对比较（同输入同 LLM，只换校验器
成败）是唯一可证伪的写法；单值断言容易挑到"看起来对"的观测口。

### ⑥ 特性分支从无 CI 覆盖（假象④的结构性根因）

```
ci.yml  on.push.branches: [main]
git ls-remote origin main → 210a91f57 (2026-08-28)
当前分支领先 2769 commits / 5443 文件 / +1,148,486 −351,892
```

⇒ CI **从未看过**这个分支的任何提交。假象④（`full_pipeline.rs` stale import）
不是偶发，是结构必然。且 CI 的 `feature-matrix` 用的是 `--all-targets`（含
`--tests`），**本来就会抓到它**，只是没在这个分支上跑过。

### ⑦ 搬迁提交 `399812d27` 留下一整类失效引用

那次把 `scripts/` → `plugins/scripts/`（深 2 → 深 3），漏改了三处：

| 受损 | 修前 | 修后 |
|---|---|---|
| 3 道 wrapper 的 `$ROOT/scripts/ops/X.py` | **exit=2**（模块不存在） | exit=0，开始真正判定 |
| 其中 `check-cli-plugin-descriptors.sh` | **ci.yml:489 调用 ⇒ CI 该 job 是红的** | exit=0 |
| 6 个 python 门 REPO 少剥一层 dirname | 落到 `plugins/` | 仓库根 |

最刺眼的一个：`nt_scan_surface.py` 修前 **exit=1 且只扫到 0 个面** ——
「路径不存在 ≠ 该面为空」，门在输出**看似正常的 0**。这正是
LESSONS L8「绿色≠有效」的极端形态：**恒红的门 = 没有门**。

⚠️ `map-check.sh` 的 `$ROOT` 是 `plugins/` 而非仓库根，其路径**本来就对**，未改。
⇒ 教训：**「同一个失效模式」不等于「同一批文件都中招」**，逐个实测 `$ROOT` 语义
再动手，否则会「修」对的东西。

## 4. check-merge-ready.sh

```
tier1（秒级，无 cargo）: 晶体边界 / 层门 / 命名 / 锁审计
tier2（cargo）         : cargo check -p neotrix --lib --tests
用法: --list / --light / --selftest
```

⛔ tier2 用 `--lib --tests` 而非 `--lib`：`--lib` 编不到 `#[cfg(test)]` 与
`tests/` 目标，而该类缺陷恰好只住在那里（门注释里的三个 `prefer_free` 先例）。

**变异自证**：给子门加管道 `| tail`（LESSONS L11 事故复现）⇒ selftest 立刻红并报
「退 1 的假门被判绿 ⇒ 本门结构上不可能失败」。

写这个门时踩的三个坑（已修，注释留痕）：
1. 函数外用 `local`（bash 3.2 报错并让后续行失准）
2. `set -u` 下未赋值即读 `missing`
3. **全角括号吃字节**：`$MODE）` 被解析成变量名 `MODE）` ⇒ `unbound variable`
   （AGENTS.md 已记的坑，实测复现）

## 5. 验证证据

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib nt_crystal` | **399 passed / 0 failed**（396 +3） |
| 变异-1 / 变异-2 | 分别 3 红 / 2 红，且分离干净 |
| `check-merge-ready.sh --selftest` | PASS；管道变异下 FAIL |
| `check-merge-ready.sh`（full） | **exit 0**（tier1+tier2 全过，21s 热态） |
| `check-cli-plugin-descriptors.sh` | exit 2 → **exit 0**，并首次报出 C6「空门」 |
| 6 个 python 门 REPO（执行法验证） | 全部 → `/Users/neo/Downloads/neotrix` |
| `nt_scan_surface.py` | 0 面 → **21 面**，已核实修前也是 exit=1（非本次带红） |
| `check-layer-deps.sh --strict` | PASS 0 sites |
| `check-naming.sh` | 无回归（1533 == baseline） |
| 变异探针残留 | `rg MUTATION` **0 命中** |

## 6. 未闭（如实记，不假装绿）

| 项 | 状态 | 复跑 |
|---|---|---|
| `nt_gate_coverage.py` | **exit=1**（修好后暴露 5 条真实缺陷） | `python3 plugins/scripts/ops/nt_gate_coverage.py` |
| ├ 主项：`.neotrix/task-index.json` **49 条索引仍指 `scripts/...`** | ⛔ **建议下一窗做** | 同上，P3 会逐条点名 |
| ├ P1：15 道门未接 CI 且未登记豁免 | 需人裁决 | |
| ├ P2：11 条死豁免（脚本不存在） | 需人裁决 | |
| └ P4：`apps/neobot-desktop/neobot-ui/package.json` 读不到 | 需人确认是否已删 | |
| `nt_scan_surface.py` | **exit=1**，剩 3 面缺失（`scripts` / `skills` / 一条自引用） | 门自身给了修法 |
| **E2 续** | 建议**改判关闭**（LangGraph 已零缺口，第二源边际收益≈0） | — |
| P1 真机拦码样本 | 未做（单测已覆盖逻辑） | — |
| P2 naming 存量 1533 | 门已棘轮，只报不失败 | — |

## 7. 下一窗建议顺序

1. **task-index 49 条**（收益最高，根因同 ⑦，元门已逐条点名）
2. `nt_scan_surface` 剩 3 面
3. `nt_gate_coverage` P1/P2/P4 三条需人裁决的
4. 真机拦码样本（可选）

## 8. 收工自查

- [x] 改 `.rs`（P0-1）后 `nt_lock_audit.py` 已跑（0 可疑，非沿用）
- [x] 变异探针零残留，且还原后立刻提交
- [x] 每个"修好了"都附**修前/修后**对照，不只报修后
- [x] 核过「是不是本次带红」：`nt_scan_surface` 修前已 exit=1（实测旧版文件）
- [x] 发现 `map-check.sh` 属误判（`$ROOT` 语义不同）⇒ **未改**，并写入本文档
- [x] 他窗 WIP（check-doc-drift/fanout/layout 等）零改动、未纳入提交
- [x] `git log -S` 自查归属，两次提交均只含本人文件