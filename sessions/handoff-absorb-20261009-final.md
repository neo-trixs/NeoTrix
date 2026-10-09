# 核心建议 TODO —— 2026-10-09 收工交接

> **本会话全记录**：`9e1a3efd`(吸收) · `19d88715`(handoff) · `fad58bed`(裁决) ·
> `51a4b2f4`(注释订正) · `ce08506a`(回填) · `1ac12960`(行号修正)。
> **裁决全文**：`docs/architecture/DEADCODE-ADJUDICATION-2026-10-09.md`。

---

## 一、核心建议（按优先级，含「为什么是这条」）

### P0 · 磁盘：worktree 已涨到 8 个 / 34.2G，target 33.6G

```
[worktree-gate] worktree=8 个 | 合计 34201M | target 占 33654M
主树 target 23593M | 主树 55 处未提交 | 磁盘 free 184Gi
```

**建议**：等 `pgrep -x cargo` 与 `pgrep -x rustc` **双双为 0** 后执行
```sh
sh scripts/ops/nt_worktree_gate.sh clean   # 仅删 target，脚本自带 R-DISK-4 保护
sh scripts/ops/nt_worktree_gate.sh prune  # ⚠️ 仅删「脏文件为空 且 branch -a --contains HEAD 非空」的
```

⛔ **我本会话未执行**：连续 40 次轮询（20 分钟）cargo 从未清空过。
**不要在 cargo 运行时硬删** —— 脚本会自行拒绝（exit 2），别绕过它。

⚠️ `prune` 前必须先 patch 兜底有脏文件的 worktree（2026-09-28 教训：
850 处未提交改动不在任何提交里）。

---

### P0 · `MemoryConsolidation` 5 个同名定义 —— 任何删除前必读

`sed -n` 逐条验证过的 5 处真实定义：

| file:line | 状态 |
|---|---|
| `l1_action/nt_core_bank/bank/rag_engine.rs:203` | **零外部消费**（本会话新证） |
| `l5_cognition/nt_mind/nt_mind/reason/sleep/consolidation.rs:38` | 待查 |
| `l5_cognition/nt_mind/mind_modules/knowledge/memory_consolidation.rs:13` | 待查 |
| `l5_cognition/nt_core/memory/consolidation.rs:13` | 待查 |
| `l4_emotion/nt_memory/nt_memory_kb/nt_memory_brain.rs:524` | 待查 |

**陷阱**：
- `l2_perception/.../rag_pipeline/rag_engine.rs:7` 也提到这名字，但**只在注释里**，不是第 6 个定义（我上一版写错过，已修正）。
- `l6_meta/coordination/self_improvement.rs:45` 命中**连类型都不是** —— 是 `ImprovementDimension` 枚举变体。
- `MergeStrategy` 另有 2 个无关定义（`workspace_isolator.rs:108`、`nt_file_ability/merge/nt_merge_collection.rs:16`）。

⇒ **任何「删/移 `MemoryConsolidation`」必须精确到 file，否则误伤活代码。**
历史上「导出 ≠ 调用」已错过 4 次。

---

### P1 · `rag_engine.rs` 三块能力该接到哪 —— 需产品决策，不是重构

`rag_engine.rs`（388 行，3 测试）零外部消费，但含 `bank/search.rs` **没有**的能力：
`TierPromotion::should_promote` / `MemoryConsolidation::find_duplicates` / `merge` / `MergeStrategy`。

而 `ReasoningBank` 是**活代码**（`entry/consciousness.rs:9`、`entry/brain.rs:7`、
`entry/daemon_common.rs:63`、`nt_io_web/server.rs:261` 等 8+ 消费方），
其真实检索在 `bank/search.rs:58-86`（3 信号 RRF：bm25 + embedding + Walsh 超图）。

**待决问题**：「记忆晋升/去重」现在该不该接？
- 接 ⇒ 先把 ~150 行上移到活代码，再删 `rag_engine.rs`（**会改变记忆分层行为**）
- 不接 ⇒ 在 `bank/mod.rs` 加显式标注后删整个文件（388 行 + 3 测试一次性销毁）

⛔ 我不擅自做：两种都会改变行为或销毁能力。

---

### P1 · `hybrid_retrieval/`（1,069 行 / 32 测试）—— 已标注，等需求

零生产消费（`use` 语句 0 条；22 处外部命中里 12 处是 capability tag 字符串字面量）。

**接线前置条件**（已写进 `hybrid_retrieval/mod.rs`）：
1. 先答「**为何 3 信号不够**」—— 接线会改变线上检索排序，属产品决策
2. L4→L1 是反向层依赖，须走「消费方自己那层」的 facade（AGENTS.md §4.2）
3. 保留理由：32 测试证明内部自洽；与活路径**信号重叠**（非重复实现）

---

### P2 · 吸收剩余 4 源（各需独立任务，不搭批次）

| 源 | 待取 | 前置条件 |
|---|---|---|
| **litebox** | marker 聚合 trait（零方法）+ 独立可选能力 subtrait + 关联类型；「不支持」同时是默认方法体/错误变体/ABI catch-all | ⛔ 跨 L0/L1/L3 **接口面**改动，须独立任务 + 序列化兼容验证 |
| **ohmygame** | 开环批量 `act(actions[1..=20])`（中间零观察，末尾恰好一次快照）+ schema 落盘 + 两级校验 | 我方 `act` 批量入口与 data-only 状态投影**全仓 0 命中** |
| **envharness** | env-stack 装饰器（每层只覆盖一个轴）+ `get_env_state` 必须只含数据 + compile-before-boot | 我方 `RecipeStage` 已是同形状，但那是认知 stage 轴非 env 轴 |
| **Hyperagents** | 元层修改过程**本身可编辑**（metacognitive self-modification） | ⛔ 先裁决 `l6_meta/evolution/evolution_loop/` 死活 |

**⛔ LittleBit 永禁**：LICENSE = **CC BY-NC 4.0 非商用**，NTS-B10.4 硬停，不复制任何实现。

---

### P2 · 实验统计：三处已修，另两处待做

**已做**（`9e1a3efd`）：McNemar 精确配对检验 + 语义内容泄漏键（NFKC+casefold+词切分+sha256）。

**待做**：
1. `experiment_tracker.rs`（244 行）**零消费者**，其 Welch t-test 算的是**非配对聚合**，
   严格劣于已落地的 `judge_ab` + McNemar ⇒ **建议删**
2. `nt_evolution_eval.rs:521` 的 `delta_k = 3.0` **仍硬编码**；
   `estimate_required_repeats` 现已有调用方（`paired_evidence_requirement`），
   但 `judge_ab` 本身**未**用它做采样充分性闸门（有意为之，见该函数文档）

---

## 二、方法论：本会话产出的 5 条纪律（比代码更值钱）

1. **「零消费者」必须双查** —— 只搜 `X::new`/`mod::X` 会漏掉 `x: &X` 这类裸类型注解（Rust 最常见）。
   否则「零消费者」这个结论**由 grep 写法决定，而非由代码事实决定**。（我据此误判了 `Spine`。）

2. **注释里的计数/文件名与 grep 一样可能是错的** —— `rag_engine.rs:14` 自称「16 处引用」实为 0，
   且是**两侧都活**的错误前提 ⇒ 它是「把死代码当活路径」结论的唯一来源。引用其数字前必须独立复核。

3. **死代码裁决的默认答案应是「不是删除」** —— 三次裁决**三次**在取证阶段就翻转。
   删是**不可逆**动作，而「没找到消费者」是最容易取错证的断言。

4. **把 file:line 写进注释时，改动同文件会让自己的行号过期** —— 我写 `:199`，加了两行注释后实际是 `:203`；
   且「文件里出现过这名字」≠「这里有一个定义」。

5. **并发环境下单次测试结果不是证据** —— 本会话出现「4 绿 1 红」交替（第 5 次失败于他窗未跟踪文件）。
   须跑多次 + 用 `git stash` 做基线对照，才敢说「与我的改动无因果」。

---

## 三、收工自查

- **worktree**：本会话**未开任何**。开工时 4 个、收工时 8 个 —— 增长全部来自**其他窗口**，我未碰。
- **未提交改动去向**：本会话 6 笔提交（见文首），全部用 `git commit --only <显式路径>`，
  每笔都做了 `git log -1 --format='' --name-only` 归属自查，**未扫进任何他窗文件**。
- **他窗未提交改动**：主树 55 处**均非我造成**，我未 `git add` 任何不属于我的路径。
- **⚠️ 我曾移动过他人文件**：排查时把 `l5_cognition/nt_core_search_miss.rs`（他窗未跟踪）临时移走以排除干扰，
  随即 `mv` 还原并 `ls` 确认。**这个动作本身有风险** —— 下次应用非侵入方式
  （如 `git stash` 自己文件、或在独立 worktree 里验）。
- **最后一步未验证**：`1ac12960` 按用户要求**停止测试**。该改动经 `git diff` 过滤确认
  **仅注释行**（+14/-7 全为 `//!` 与 markdown），且 `51a4b2f4` 已验 13752 passed。
  ⚠️ **下个窗口首次构建时请留意**，尽管纯注释不应引入编译错误。

---

## 四、建议的下一步动作顺序

1. `pgrep -x cargo && pgrep -x rustc` 皆 0 → 执行 `gate clean`（P0，先降磁盘）
2. 起一个**独立 worktree**（避免再次撞上他窗），裁决 `l6_meta/evolution/evolution_loop/` 死活
3. 在同一 worktree 里做 P1 的两项产品决策（记忆晋升要不要接 / 检索要不要升 5 信号）
4. litebox 形态单独开任务（跨层接口面，勿搭批次）

⛔ 全程注意：`nt_mem_gate.sh` 本会话实测报 OPEN 时 `free` 一度只剩 7671 —— 
**判 OPEN 不代表余量充足**，起 `--all-targets` 前仍需看具体数字。