# 核心建议 TODO —— 外部吸收四批之后（2026-10-09）

> **入参**：4 个外部仓（`wanvfx/ProxyNodeHub` / `Human-Agent-Society/reef` /
> `superdesigndev/treg` / `google/adk-recipes`）→ NTS-B10 熔炼。
> **台账**：`docs/architecture/absorption/ABSORPTION-COMMIT-GATE-2026-10-09.md`（四批全记录）
> 本篇只回答一件事：**接下来先做什么、为什么、以及每条怎么判定做完了。**

---

## 0. 四批交付与验证状态（一句话一张表）

| 批 | 交付 | 验证 | 状态 |
|---|---|---|---|
| 1 | 目标循环**提交门**（三态决议 + 证据归属 + 回滚 + 幂等指纹） | check RC=0 · 全量 **13,718** 绿 | ✅ 已验证 |
| 2 | **共享量子态寄存器**（同源覆盖 + 冲突检测 + 去饱和 EMA）· **CI 影响面映射器** | check RC=0 · 全量 **13,734** 绿 | ✅ 已验证 |
| 3 | **检索面接通**（`/skills` 从桩变真）+ **未命中账本** | check RC=0 · 本模块 18/18 · 全量 **13,752** 绿 | ✅ 已验证 |
| 4 | **外部源多因子评分**（库 + `nt-source-score` 二进制 + 采集脚本） | `cargo check --lib --bins --tests` **RC=0**；⛔ **全量测试尚未观测到结果** | ⚠️ **待验证** |

⛔ **第 4 批是本清单第一优先级**，理由在 §1。**不要**把未跑通的批次当成已完成。

---

## 1. P0 — 把第 4 批验证完（不做别的之前先做这个）

**为什么排第一**：仓库里已有一个 `nt-evolution-exp` / `nt-source-score` 这类
「新增 `[[bin]]`」的先例，而 `Cargo.toml` 的改动会连带影响
`check-feature-gates.sh`（8 个非默认 feature）与 `check-license.sh`。
**第 4 批同时改了 `Cargo.toml`（新增 `[[bin]]`）**，这是四批里唯一触及构建清单的 ——
它的门账**必须重跑，不能沿用前三批的记录**（AGENTS.md §4.1 R-SCAN-3：改了什么就重跑什么）。

```sh
# 1) 全量 lib 测试（第 4 批的库测试尚未观测）
cargo test -p neotrix --lib
# 2) 二进制能真的跑（不只是能编译）—— 用真实四仓信号自测
cargo run -p neotrix --bin nt-source-score -- --explain - < signals.json
# 3) 因为改了 Cargo.toml，这道门必须重跑（8 次 cargo check）
bash plugins/scripts/check-feature-gates.sh
# 4) 其余常规门
python3 plugins/scripts/ops/nt_lock_audit.py neotrix-core/src
bash plugins/scripts/check-layer-deps.sh --strict
bash plugins/scripts/check-unwrap.sh            # 预期仍红（既有 exp_absorb 等），确认没有新增条目
```

**判定做完了**：`cargo test -p neotrix --lib` 绿（或仅剩已记录的既有 flaky），
且 `check-feature-gates.sh` rc=0，且 `nt-source-score` 对真实输入产出排名。

---

## 2. P1 — 把四批成果**提交**（现在全在未提交状态）

**为什么**：主树共 **68+ 处**未提交，本会话占 **13 个文件**。
按仓库 2026-09-28 实测，**850 处未提交改动事后大扫除误删过代码**。
混在其他窗口的改动里，风险随时间上升。

⛔ **绝不可** `git add -A`（共享 index，会把别人的 55 处扫进来）。

```sh
git commit --only \
  neotrix-core/src/l6_meta/nt_core_absorb/source_score.rs \
  neotrix-core/src/l6_meta/nt_core_absorb/mod.rs \
  neotrix-core/src/bin/nt_source_score.rs \
  plugins/scripts/ops/nt_absorption_ranked.py \
  neotrix-core/src/l5_cognition/nt_core_search_miss.rs \
  neotrix-core/src/entry/headless.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/nt_quantum_register.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_optimize_stages.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_core_stages.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/loop_impl/core.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/mod.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/commit_gate.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/loop_impl/pursue.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/mod.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/tracker.rs \
  plugins/scripts/ops/nt_affected_gates.py \
  neotrix-core/src/l5_cognition/mod.rs \
  neotrix-core/Cargo.toml \
  docs/architecture/absorption/ABSORPTION-COMMIT-GATE-2026-10-09.md \
  -m "feat(absorption): 提交门 + 共享量子态 + 检索未命中账本 + 源评分 + CI 影响面映射"
```

**判定做完了**：`git show --stat HEAD` 里的文件数与路径**逐条**对得上，
无多无少；且 `git status --porcelain` 中本会话文件全部消失。

---

## 3. P2 — 三件「机制有了、规模效应还没显现」的事

这三件都不是 bug，是**刚接通、还没被真实负载压过**。列出来是为了避免
下一个 agent 把「没出问题」读成「设计已被验证」。

### 3.1 提交门只在目标循环生效，SEAL 路径仍走 champion/challenger
- 现状：`CommitGate` 接在 `GoalLoop::pursue_iteration`；SEAL 路径的
  `delivery_promise`（`stage_contracts.rs:275-357`）是**另一套**判据。
- 该做的：比对两套判据是否一致（尤其 D-16「双输恒退」在 SEAL 侧是否成立）。
  ⛔ 不要急着合并 —— 两套并存是有意的（不同语义：一个是「单轮迭代准入」，
  一个是「交付承诺校验」）。
- 判定：写出一份**差异清单**即可，不要求合并。

### 3.2 共享量子态目前只有 4 个源、2 个读者
- 现状：`champion` / `prm` / `capability` / `entropy`。
- 该做的：等真实负载观察 `conflict` 触发频率。若 `conflict` 长期为 0，
  说明源之间天然一致 ⇒ **冲突检测可能是死代码**，那时该讨论的是删还是换源。
- ⛔ **不要**在没有观测数据前加更多源（那是「多写以显得有用」）。

### 3.3 未命中账本只挂在 CLI，未接 DB
- 现状：`SearchMissLedger` 是内存环形；`persist`/`top_gaps_persisted` 已实现并测过
  （内存 sqlite + `schema_initialize`），但**无调用方**。
- 阻塞点：`entry/` 没有标准 KB 连接获取入口。
- 该做的：给 CLI 开一个 KB 连接（或加一个 `neotrix` 子命令读 kv_store）。
  分类逻辑无需改动，只换存储后端。
- 判定：`/skills gaps` 在**重启后**仍能看到历史需求。

---

## 4. P3 — 三个「已定位、故意不做」的缺口（附重做条件）

这三项在台账里都写了**不做的理由**。重做需要先改变前提，否则会变成投机实现。

| 缺口 | 不做的理由 | **重做条件** |
|---|---|---|
| 检索面仍有一半未接线：`route_entity_aware` 两份同名且都只有自测调用 | 账本已在 `/skills` 落地，这条从「阻塞项」降级 | 出现**真实调用方**要三层路由时，再裁决保留哪一份同名实现 |
| 外部源评分的**许可核验**未自动化 | 许可判定主路径是 `raw.githubusercontent.com` 而非 API，且属 NTS-B10 独立一步 | 有人愿意为「许可未确认」单独付代价时，再做 |
| `nt_affected_gates.py` 未接 CI | 接线前应先观察一两个 PR 的实际产出是否有用 | 确定要在 CI 用 ⇒ **必须带 `--strict`**，否则该保证结构上不可能失败 |

---

## 5. 一条**元**建议：这四批暴露的重复模式

四次里有三次，正确的动作是**拒绝交付**，不是「实现它」：

| 批次 | 一度要交付的东西 | 为什么收回 |
|---|---|---|
| 1 | 接到 `l6_meta::evolution::EvolutionLoop` | **同名、零生产消费者** |
| 2 | 独立的「量子态共享」抽象 | 找到真实现状（手写融合）才动手，否则是零消费者的岛 |
| 3 | 未命中账本 | 三个候选检索面**全部未接线** ⇒ 先修面 |
| 4 | 评分器本体 | 先确认「形状已落地、缺的只是信号接入」才做 |

⇒ **下一窗口的第一动作应该是「取证接线点」，不是「写模块」。**
仓库里 `ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 记的 3 条 P0 里
有 2 条是「报 PASS 却结构上不可能失败」—— 同一个陷阱的两面：
**造一个没人用的能力，和造一个不会红的门，是同一类错误。**

---

## 6. 磁盘（与代码无关，但每次收工都会看到）

`nt_worktree_gate.sh` 报 `.worktrees/*` 合计 **26.6G**（target 占 26.2G）：

```sh
sh plugins/scripts/ops/nt_worktree_gate.sh clean   # 只删 target/，零风险
# ⛔ prune 前必须确认那 2 个带未提交改动的 worktree 不是他窗在用
sh plugins/scripts/ops/nt_worktree_gate.sh prune
```