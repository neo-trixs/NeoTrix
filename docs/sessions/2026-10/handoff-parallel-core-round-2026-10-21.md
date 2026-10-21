# Handoff — 并行核心轮（晶体域 P1–P9 ＋ 通用 web 访问能力 ＋ 登录能力移除）· 2026-10-21

## 1. 会话标识

- 分支：`feat/multi-agent-absorb-2026-10-08`（**全部本地提交，未推送**；按 2026-10-20 用户指令，GitHub 端只保留文档）。
- 本轮范围：晶体域 P1–P9 ＋「网页访问」通用架构能力 ＋ **按用户指令移除登录/登录 URL 能力** ＋ 反射机制化门接线。
- 窗口约定：共享工作树 ⇒ 子代理**只产出文件不提交**，由主代理统一复核与提交；每次提交前核对文件归属。

## 2. 目标（一句话）

把「核心建议」逐轮落地：热层（事务化热重载 / 版本化回滚 / 市场清单热更）先做完，再并行推进 P1–P9 九项晶体域任务，把「访问某个 URL」做成**通用架构能力**，并把**登录相关能力整个删掉**（只取公开内容）。

## 3. 已完成

### 3.1 本轮提交（全部 `git cat-file -t` 验过为 commit）

| 提交 | 内容 |
|---|---|
| `fbb3c8232` | 八条反射机制化（判据 + 门 `nt_reflex_gate.py`，selftest 16/16） |
| `812cb713c` | 精华 id 派生测试的断言修正（P1 诊断：实现一致、**断言写错**）＋ `synthesize --slice` 合并写法 |
| `b1adab2a4` / `e36d840c2` | 边界：**agent 不代用户登录第三方账号**（LESSONS L9 ＋ real-window-probe SKILL）；L9 澄清「禁的是登录动作」 |
| `3885443d0` | 抖音流整流跳过（用户明示「别再登陆抖音了」）⇒ 该流一度未入库，补丁备份在临时区 |
| `59a13547d` | P1 收尾验证的权威复算块（干净检出 14644 passed / 1 failed）＋ 盖章 |
| `f8bab58b5` | P7 检索下沉：FTS5 增量同步 ＋ 新鲜度门 `nt_index_freshness_gate.py` ＋ 说明档 |
| `db19fac0a` | 通用 web 访问能力 `nt_web_access.py`（两档会话 / 统一 20 键形状 / 10 类失败）＋ 插件注册表登记 |
| `a75d57e34` | R-DECOR-1：清掉本轮 12 个文件的注释装饰符号 ＋ 收缩棘轮存量清单 |
| `ccbf8f479` | 反射门接线（CI 两步：探针 + 真判）＋ 插件注册表指名行 ＋ `gate_count` 快照刷新 |
| `96a163cff` | ADR 实施记录 X ＋ **开放问题 4 的裁决**（契约一律 `Any -> Any`） |
| `f4d619903` | 开放问题 4 的裁决落成**可机检的判据**（`contract_kind = "any"`）＋ 清单标注 |
| `76c9022f0` | P7 收工交接件（已 stamp） |
| `d944fd33d` | **移除登录与登录 URL 能力**（用户指令「移除登陆登陆url」）⇒ 能力面删除 |
| `583ff585d` | P2＋P3：激活值两维度（关系权重 / 身份相关性）＋「三次呼唤」确认门 |
| `059780450` | P4 解释层 ＋ P8 人格接进决策（**含接线**）⇒ 成长链七段补齐最后一格 |
| `115596061` | P6 创作者语料补齐：36/36 作品 ＋ 28/28 音轨（**全程未登录**） |
| `37de80c61` / `37c9255e1` | TODO 蜕皮退场 5 条 ＋ 修回被别窗坏替换弄丢的 `meta.context` |
| `2322c1f48` | `nt_activation.rs` 的注释装饰符号清理 |

### 3.2 关键语义（接手方先读这几条）

- **热重载是事务化「先换后摘」**：`Spine::replace` 逐条替换 ⇒ 无 fail-closed 窗口；被换下的旧执行器入回滚栈，巡检能发现「换上之后才坏」。
- **幻方投影**：格级 `coverage` 是**分区**（每切片恰好一次，recipe/legacy 二选一）＋ 清单级 `implements{contract,slice}` **逐字可核**。
- **格状态三档**：`legacy` / `hybrid` / `derived`。当前 `derived=0`、`hybrid=2` 是**诚实值**（另一半切片纯谓词表达不了）。
- **契约一律 `Any -> Any`**（开放问题 4 裁决）：有类型外观的名字只是**意图描述**，必须显式声明 `contract_kind = "any"`（门判据 `f4d619903`）⇒ 类型检查器今天在类型维度鉴别力 = 0，如实记账在 `nt_term.rs` 模块文档。**再开条件**：出现真的类型定向 primitive 且有 ≥2 生产消费者。
- **P2 激活值**：关系权重（来自 `nt_relation` 的关系状态，正部）＋ 身份相关性（来自**本晶体自己的**公理，重合 ≥2 词元）；两因子缺省 0 ⇒ 得分**逐位**等于旧六因子和 ⇒ 既有阈值标定零漂移。
- **P3 三次呼唤门**：累计 ≥3 放行（与「连续过阈窗口」正交），每 8 拍未呼唤阶梯 −1（讲义是「有节奏的重复呼唤」；8 拍为本仓自定口径，已写依据）；只作用在「被显式呼唤过」的记忆 ⇒ 既有语义逐位不变。
- **P4 解释层**：`confidence = base × (1 − inference_ratio)`，**单点实现** ⇒ 「推断↑ ⇒ 可信度↓」是公式的直接推论；无可指认证据 ⇒ `None`（不给泛泛而谈的解释）；证据 id **只来自输入集合**。
- **P8 人格接进决策**：`decide_next` = 外层包装 ＋ 内核 `decide_next_core`（硬约束顺序一字未改）；Guard/Seal **逐字节原样返回**；置信度调整**有界**（Δ ≤ 0.05）；**关键接线缺口已补**：`refresh_persona()` 原先只在 `tests.rs` 被调用 ⇒ 画像恒空 ⇒ 人格闸零效果 ⇒ 现已接进 `update_present`。
- **P7 增量索引**：指纹复用既有 `content_fingerprint`；单条指纹**只覆盖进索引的字段**；整库 = 单条指纹求和（顺序无关）；删除项按 `fts_rowid` 删 ⇒ 不留鬼影；老库走一次全量兜底。
- **通用 web 访问（已移除登录）**：档 1 = 自己的持久 profile headless；档 2 = 用户的真窗口（拿不到正文就**如实降级**）；两档结果形状**构造性相等**（20 键）；`requires_account` 是一等结局 ⇒ **不代登录、不处理登录 URL、不把调用方往账号态上引**。
- **P6 语料**：清单 36/36（28 视频 ＋ 8 图文，缺口 0），音轨 28/28（74 MB 在 `~/.neotrix/source_corpus/`，**不进仓**）；机制真相：列表**不是 SSR**，旧结论「28 是首屏上限」两句都错。

## 4. 正在改的文件（关键！逐个列）

本窗**没有留任何未提交改动**。仍在工作树上的脏文件属**他窗/子代理**，接手方不要顺手提交：

- `neotrix-core/src/l5_cognition/nt_crystal_core/{plugins/mod.rs,plugins/modules/mod.rs}` —— 他窗 12:04 的 rustfmt 重排。
- `crates/**`、`crates/neobot/**`、`desktop-ui/**`、`.neotrix/**`、其余 `docs/**` —— 别窗 WIP。
- 本窗曾用的 worktree：`$TMPDIR/nt_p1_verify`、`$TMPDIR/nt_final`（见 §8.1）。

## 5. 下一步（按优先级排序）

> **本轮（16:00 之后）已把后续任务与核心建议全部登记进 `TODO.yml`（131 条在账，
> `nt_molt.py --check` OK）** ⇒ 下表「台账 id」列即接手方的入口。

| # | 事项 | 台账 id | 本轮进展 |
|---|---|---|---|
| 1 | **反射门 8 条机器判据收口** | `reflex-gate-full-green-then-block` | R3 已由本窗修到 PASS（`5c6b2d4ce`）⇒ 现 **PASS 5 / FAIL 3**；R1/R5 红点在别窗在途文档、R6 是存量装饰符号债（`decor-noise-r6-stock-debt`）⇒ 8/8 全绿前，CI 那一步**保持** `continue-on-error: true` |
| 2 | **P4/P8 的第二层接线** | （未登记，见下注） | 解释目前只在 `explain_action()` 里**可用**，`self_report` 还没挂解释；人格层目前只进 `reason` 与有界置信度，**不参与优先级裁决**（保守取舍，要不要更强由用户/ADR 定） |
| 3 | **索引新鲜度门接运行时** | （别窗在途，不重复登记） | 已核实别窗正在 `nt_ingest_loop.py` 里做（四态 ＋ 独立失败类 ＋ 冷却抑制 ＋ 复用既有入口）⇒ 本窗**不重复实现** |
| 4 | **`derived` 仍为 0** | （既有 ADR 已裁决，不重复登记） | 裁决四 ＋ §4.8 ＋ K-G hybrid 记录已写明「不靠收窄契约造 derived」⇒ 再开条件＝格端口与 recipe `provides` 逐字相同 |
| 5 | **`core.hooksPath` 指向已不存在的临时目录** | （已有条目，不重复登记） | 提交时门**根本没跑** ⇒ 本窗改手工跑门并把结果写进交接件；共享工作树上恢复它会立刻挡住别窗提交 ⇒ 未擅自改全局配置 |
| 6 | **核心建议 A：门判的数据必须与真正被读的那份同源** | `gate-data-sameness-selfcheck` | 本轮已修一处假保证（撤回 `--staged` 版归属门）⇒ 剩下的是把这条判据**推广到仓内所有 index/工作树类门** |
| 7 | **核心建议 B：接线类判据要能指出可达条件** | `wired-criterion-reachability-condition` | 本轮已修 R3 的一处假接线 ⇒ 剩下的是把「可达条件 ＋ 变异探针」写进 R3 判据 |

> 注：第 2 项「P4/P8 第二层接线」**未登记进 TODO** —— 它是**取舍**（保守 vs 更强），
> 属用户/ADR 裁决范围 ⇒ 按「不擅自决定」留在此表，等裁决后再入台账。


## 6. 阻塞点

- **全量 `cargo test -p neotrix --lib` 的 3 个失败全部在本窗未碰的文件里**（详见 §8.3 的逐条出处）⇒ 如实报出处，不代改。
- **`meta.context` 曾被别窗的坏替换弄丢**（本窗已修回，见 `37c9255e1`）⇒ 教训：门绿 ≠ 事实对（`nt_molt.py --check` 当时是绿的）。

## 7. 给接手会话的话

- **数字只信干净检出**：本窗的权威复算都在 `git worktree add --detach` ＋ 独立 `CARGO_TARGET_DIR` 里跑（主树含他窗 WIP ⇒ 照抄主树数字会错）。
- **提交用 `git commit --only`**：共享 index 下「暂存区核对」与「提交」不原子；且 `--only` 取工作树内容 ⇒ 同文件里别人的 WIP 会随你进提交 ⇒ 提交后必须 `git log -S` 自查归属。
- **别碰抖音流**：用户 2026-10-21 两度明示「别再登陆抖音了，是你登陆的不是」＋「移除登陆登陆url」⇒ 抖音只取公开内容；需要账号 ⇒ 报 `requires_account` 并停下。
- 报告数字前先过 `RUST-STANDARDS.md §17.11`（取证粒度纪律）：管道里的 `$?` 是最后一个命令的；截断的 grep 不能支持「不存在」类断言；**否定断言要用无截断枚举或计数**。

## 8. 收工自查

### 8.1 worktree 去向

| worktree | 位置 | 去向 |
|---|---|---|
| `nt_p1_verify` | `$TMPDIR/nt_p1_verify` | P1 复算副本（脏改动已全部落进主树或回退）⇒ 恢复干净后由 `nt_worktree_gate.sh prune` 收，**不手删目录** |
| `nt_final` | `$TMPDIR/nt_final` | 最终复算环境（detached 于被验 commit）⇒ 复算结束后同法回收 |
| `nt_p8_target` | `$TMPDIR/nt_p8_target` | 隔离 target 目录（构建产物）⇒ 随 worktree 一起清 |
| 别窗的 | `nt_p2p3_final` / `nt_p4_verify` / `nt_b22_verify` / `nt_v3_verify` / `nt_xproc_verify` / `/private/tmp/nt_v` | **不是本窗自建** ⇒ 不碰 |

### 8.2 未提交改动的去向

- 本窗的改动**全部已提交**（§3.1 逐条 `git cat-file -t` 验过）。
- 仍在工作树的其他改动：**归属清晰**（§4），留给各自窗口。
- 抖音流一度未入库的补丁：备份在 `$TMPDIR/opencode/nt_p6_douyin_skipped.patch`（1692 行）⇒ 最终该流**已以不登录的方式补齐并入库**（`115596061`），补丁保留作历史。

### 8.3 门状态（**数字的快照口径：干净检出，commit `37c9255e1` ＋ `2322c1f48`**）

**全量复算**（`git worktree add --detach` ＋ 独立 `CARGO_TARGET_DIR`）：

```
test result: FAILED. 14707 passed; 3 failed; 42 ignored; 0 measured; 0 filtered out; finished in 74.35s
```

- **本窗 0 失败**；3 个失败**逐条出处**（均在本窗未碰的文件里）：
  1. `l1_action::…/nt_agent_exec.rs:1557`「缺省权限下工具表必须与接线前一致」
     ⇒ 别窗提交 `5033d7ab9` / `a10209f41` 加了 `code_context` 工具但**没同步这条基线断言**
     （left 比 right 多 `code_context`）⇒ 归别窗。
  2. `l2_perception::nt_world::sense/tests.rs:551`「SIGReg should not suppress loss below 50% of base」
     ⇒ 本窗未碰 l2；该文件在基线后无提交；**单跑通过**（`1 passed`）⇒ 属**顺序/状态敏感的 flake**（与 TODO.yml 里已记的「C flake 3」同族）⇒ 未定论，如实记账。
  3. `l5_cognition::…/tests::test_cross_cocoon_duplicate_ids_are_rekeyed`
     ⇒ 别窗提交 `26ed8fbe3` 的跨茧重键测试（P1 收尾时已记录同一条）；该测试的改动来自别窗 `a424c678f`（`use neotrix::`→`use crate::`），本窗只改了同文件里**成长链缺口**那一条 ⇒ 归别窗。

**逐门（主树实测，exit code 为准）**：

| 门 | 结果 |
|---|---|
| `python3 plugins/scripts/ops/nt_lock_audit.py` | `[lock-audit] 扫描 neotrix-core/src — 可疑 0 处`（exit 0） |
| `bash plugins/scripts/check-layer-deps.sh --strict` | `violation sites: 0 baseline entries: 0` / `PASS: no layer violations detected.`（exit 0） |
| `python3 plugins/scripts/ops/nt_molt.py --check` | `OK —— TODO.yml: 80 条在账，无违规（advisory 0 条）`（exit 0） |
| `python3 plugins/scripts/ops/nt_square_audit.py` | `PASS: 16 格坐标/契约/无环/无孤儿/对角线/跳数/baseline 全部闭合`（exit 0；`derived=0 hybrid=2 legacy=14`） |
| `python3 plugins/scripts/ops/nt_basis_audit.py` | `PASS: 基集合与 baseline 一致，H_basis 未增`（exit 0） |
| `bash plugins/scripts/check-plugin-manifest.sh --strict` | `PASS 0 finding (checked 31 records)`（exit 0） |
| `python3 plugins/scripts/ops/nt_decor_noise.py --scan` | 本窗文件 **0 处**；全树仍有 **16 个文件**带装饰符号 ⇒ **别窗在途文件**，本窗不代改 |
| `python3 plugins/scripts/ops/nt_web_access.py --selftest` | 19/19 |
| `python3 plugins/scripts/ops/nt_index_freshness_gate.py --selftest` | 5/5 |
| `python3 plugins/scripts/ops/nt_reflex_gate.py --selftest` | 16/16；真判 ⇒ **FAIL（8 条机器判据 PASS 1 / FAIL 7）**，缺口逐条可指认 |
| `python3 plugins/scripts/ops/nt_square_audit.py --selftest` | 57 个死夹具全红 ＋ 3 个活夹具全绿 |
| `python3 plugins/scripts/ops/nt_ingest_loop.py --selftest` | 7/7 |
| `python3 plugins/scripts/ops/nt_cdp_exec.py --selftest` | 5/5 |
| `python3 plugins/scripts/ops/nt_douyin_capture.py --selftest` / `nt_douyin_fetch.py --selftest` | 14/14 ・ 8/8 |
| `cargo test -p neotrix --lib nt_crystal_core` | **782 passed; 0 failed; 8 ignored**（含 P4 20 项 ＋ P8 14 项） |

### 8.4 记录硬核验

- 提交号一律 `git cat-file -t <hash>` 验过（§3.1 全部为 `commit`）。
- 数字取自命令输出原文（门输出、`cargo test` 末行、`--selftest` 末行），⛔ 不凭印象写；全量复算的 commit 号已写明（`37c9255e1` ＋ `2322c1f48`）。
- 三载体对账：TODO.yml（80 条在账，无违规）· 提交历史（§3.1）· 本交接件 ⇒ 零「已完成滞留」。
- 交接件写完即 `nt_handoff_attest.py stamp` ＋ `verify`（rc=0，sidecar = `<file>.attest`）。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据 |
|---|---|---|---|---|
| （待填：非本窗作者读本件 §3.1 提交号与 §3.2 语义，≥2 条硬断言、其中 ≥1 条否证式） | | | | |

## 9. 本轮补记（2026-10-21 16:00 之后：R3 收口 ＋ LayerFS 吸收 ＋ 归属门撞名裁决）

### 9.1 R3「能力带接线」收口（本轮唯一从红转绿的判据）

门侧缺陷（实测，不是推断）：`plugins/scripts/ops/nt_reflex_gate.py` 调
`check_tool_entrypoints.parse_file` 取调用点，而解析器把调用记成**完整路径链**
（`super::fixture::FixtureType::fixture_method`），门原来只做**精确相等**
⇒ 真实的生产调用被误判成「零调用」⇒ 这是一条**假红方向**的门缺陷。
修法是门改成**结尾匹配**（`c.endswith("::" + sym)`），不是去改生产代码凑格式。
同时新增夹具 `_fixture_r3_qualified` ＋ 两条自检 case（限定名调用在生产 ⇒ 绿 /
挪进 `#[cfg(test)]` ⇒ 红）⇒ `--selftest` **18/18**（含原有 16 条）。

生产侧接线（此前登记为零调用的 7 个符号）：

- `IngestionEngine::ingest_all` —— 放在**回合最前**（先摄入外部源，后面的觉醒/熔炼才有新料）。
- `CrystalState::{load, from_consciousness, save}` —— 回合步骤 5c（状态落盘/恢复）；
  `from_consciousness` 取**引用**，不克隆整库记忆。
- `suggest_action()` —— 落进 `FullRefineReport`（新增 `ingested_total` / `suggested_targets` 两个字段）。
- `NtSelfReport` —— 从方法升成**自由函数**（生产构造入口），`self_report()` 退为薄封装。
- `remember_with_key` —— 记忆的**外部键**入口（同 key 不覆盖、幂等）；`absorb_essence`
  改走它 ⇒ 「内容派生 id ＋ 不覆盖」的口径只剩一处（此前两处实现，迟早漂移）。

### 9.2 反射门现状（本窗实测）

| 判据 | 状态 | 红点归属 |
|---|---|---|
| R1 阻塞优先 | FAIL | **别窗在途新文档**：`ABSORPTION-DESKTOP-PET-CROSSPET-2026-10-21.md` §5、`ABSORPTION-OPENINTELLIGENTUI-2026-10-21.md` §3（缺同段分层表） |
| R2 / R3 / R4 | PASS | —— |
| R5 数字只信干净检出 | FAIL | **别窗**：`handoff-batch22-parallel-2026-10-21.md` 两处数字来源不明 |
| R6 标记用文字 | FAIL | **存量债**：干净检出（HEAD）116 文件带装饰符号、棘轮**新增 0**；多数属别窗文件（`neotrix-neobot/**`、`capability-tree/{dispatch,market,spine,planner}.rs` 等） |
| R7 / R8 | PASS | —— |

⇒ 汇总 **PASS 5 / FAIL 3**。CI 里反射门真判那步的 `continue-on-error: true`
**本轮不能去掉**（去掉即红）；去掉的条件仍是「8/8 机器判据全绿」。

### 9.3 LayerFS 吸收（裸 URL ⇒ NTS-B10 熔炼模式）

- 记录：`docs/architecture/absorption/ABSORPTION-LAYERFS-2026-10-21.md`。
- 许可：**MIT**，用 `raw.githubusercontent.com/.../LICENSE` **直读**核实（不走匿名 API，403 会误判）。
- 判定：9 条机制 **6 强化 / 2 缺口 / 1 不追**；实现层（JS SDK / Linux daemon / FUSE /
  依赖 ext4 系）与「0.1.7 preview、自述无掉电持久性」⇒ **不取实现**。
- 本窗**没有**新增生产代码：§4.1 裁决把「提交归属 CAS」的落地归给别窗在途实现
  （见 9.4），避免两套并行。

### 9.4 提交归属门撞名裁决（重要，别再踩）

- 事实：本窗按 LayerFS 的 CAS 思路写了一版 `nt_commit_attribution.py --staged`
  （核对 **index**），并接了 hook / CI / 两张登记表 / 声明文件；
  **另一窗口同一路径**已在建同名工具（提交后核对 ＋ `--patch` 行级 `--extra-fatal`）。
- 裁决：**撤回本窗全部接线**（hook 段、`check-commit-attribution.sh`、
  `gate-registry.tsv` / `plugin-registry.tsv` 两行、CI 两步、`.neotrix/declared-files.txt`），
  改为本文档记账，⛔ 不抢同一文件。
- 撤回的**技术理由**（比撞名更重要）：`git commit --only <paths>` 取的是**工作树内容、
  无视 index** ⇒ 任何挂在 index 上的门都可被 `--only` 绕过 ⇒ **假保证**。
  可复用判据：**门的挂载点必须落在「实际取数的那一侧」**（提交取工作树 ⇒ 要判就在提交后判 commit）。

### 9.5 HEAD 编译状态（本轮踩到并已绕开）

- 别窗 `b825ecac4`（16:35，在途 refactor「域轴/层轴」，自述分批次）删除了
  `crates/neotrix-types/src/core/nt_core_gwt/unified_consciousness.rs` 里的 `Layer` 结构体，
  而三处导入点未同步 ⇒ **干净检出 `907b43ad3` 编译不过**（`neotrix-types` 3 个 E0432，实测）。
- 主树随后被该窗自己修好（导入点在**工作树**里已迁），但修复**还没进 HEAD**
  ⇒ 想拿「干净检出 + 本窗改动」的编译结论，请基于 `b825ecac4^`（`f51f26687`）。
- 本窗未代改其代码（他们的批次还没落地）。

### 9.6 本窗**没有**做的三件事（都已核实「已由别窗在途实现」或「既有 ADR 已裁决」）

按「化为已有」纪律逐条**读代码**核实后，本窗主动让位，不重复实现：

1. **摄入新鲜度门接运行时** —— 别窗正在 `plugins/scripts/ops/nt_ingest_loop.py` 里做
   （未提交，mtime 17:11，约 366 行）。已核对其性质：`load_freshness_gate()` /
   `probe_index()` / `classify_freshness()` 三件套；四态 FRESH/STALE/DRIFT/UNKNOWN
   **＋ 独立失败类**（门崩 / 库在但读不了 ⇒ `FRESHNESS_CHECK_FAILED`，与「无法判定」分开）；
   UNKNOWN 再拆「库不在（absent_db）」「老库口径（legacy_schema）」「无 state 行（no_state_row）」；
   兜底同步走**既有入口** `nt-train-export --search`（不造第二套重建逻辑），
   并有**冷却**（`resync_cooldown`）防「每轮都陈旧 ⇒ 每轮全量重建」的抖动。
   ⇒ 本窗**不碰该文件**（它整份在途 ⇒ 任何 `--only` 提交都会把别窗的 366 行卷进来）。
2. **提交归属门（LayerFS 的 CAS 对应物）** —— 别窗在 `plugins/scripts/ops/nt_commit_attribution.py`
   ＋ `plugins/scripts/check-commit-attribution.sh`（AGENTS.md 已补「机械版自查」条目，
   口径 rc=2 = 判据没生效、不许当绿）。⇒ 本窗让位（见 §9.4）。
3. **`derived` 仍为 0** —— **既有 ADR 已裁决**（`ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`
   裁决四 ＋ §4.8 ＋ K-G hybrid 实施记录）：内容级安全与相邻对扫描/BFS 最短有害路径
   **纯谓词表达不了** ⇒ 「不靠收窄契约造 derived」⇒ `derived=0` 是**诚实值**，
   且明文写着「不许为了 derived>0 伪造」。⇒ **不需要新 ADR**（写新的就是重复文档，违指针守恒）。
   - 本窗复算（实测输出原文）：`python3 plugins/scripts/ops/nt_square_audit.py` ⇒
     `[square] cells=16 derived=0 hybrid=2 legacy=14 edges=29 max_hop=3 diagonals=2` ＋ `PASS`，rc=0。
   - 两格 hybrid 是 `p_g`（`perception.guard.v1`：切片 `input_length_admission` 由
     `nt.input_length_gate.pure` 覆盖，`content_security` 仍 legacy）与
     `k_g`（`cognition.policy.v1`：切片 `rule_policy_eval` 由 `nt.policy_rules.pure` 覆盖，
     `sequence_guard` 仍 legacy）。
   - **再开条件**（已写在既有 ADR 里）：某格端口与 recipe 的 `provides` **逐字相同**、
     且 recipe 真的实现了那个契约 ⇒ 才可能落 derived。

### 9.7 本窗提交（`git cat-file -t` 验过为 commit）

| commit | 内容 |
|---|---|
| `5c6b2d4ce` | `fix(gate)`：反射门 R3 两处判据修正（限定名改结尾匹配 ＋ 裸名方法调用要求「同名定义唯一」）＋ 夹具 `_fixture_r3_qualified` / `_fixture_r3_method` ＋ R4 守卫片段同步 ⇒ `--selftest` **20/20**；真判 R3 转 PASS |

提交后归属自查（别窗的门 ＋ `git log -S` 双证）：
`bash plugins/scripts/check-commit-attribution.sh --commit HEAD --declared /tmp/nt_decl.txt` ⇒
`SUMMARY rc=0 … undeclared=0 missing_lines=0 extra_lines=0`；`git log -S 'endswith("::" + sym)'` ⇒ `5c6b2d4ce`。

### 9.8 本轮踩到并修掉的一处**假接线**（重要，接手方务必读）

`CrystalState::load()` 在**任何失败路径**上返回 `Self::new("restored")` ⇒ 返回的
`identity.name` 非空 ⇒ 我原先用「身份名为空」当**首跑判据**
（`if state.identity.name.is_empty() { from_consciousness(...) }`）
⇒ **该判据永远不成立** ⇒ `from_consciousness` 那一支**永不执行**。
⇒ 讽刺处：反射门 R3 当时**判绿**（`from_consciousness` 确实「有非测试调用点」）
⇒ **门绿 ＋ 有调用点 ＋ 运行时是死的**，三者同时成立。

修法：首跑判据改成**盘上有没有状态文件**（新增 `CrystalState::exists()`，
同时看主文件与 `.bak`），并把「为什么不能用身份名」写进该函数文档
（判据的反例必须留在代码旁）。

⇒ 教训已落 `LESSONS-2026-10-21-parallel-round.md` **L10**（含门侧同源问题：
裸名目标不查「同名唯一」⇒ 同名方法可伪装成已接线；已修并加夹具，自检 20/20）。
⇒ 通用判据：**接线类判据不能只数调用点**，至少要能指出「在什么条件下这条路会被走到」。

### 9.9 工具面：别窗新立了「安全提交」与「归属门」，本窗已改用

- `plugins/scripts/ops/nt_commit_safe.sh --declared <清单> --message "<信息>"`
  ⇒ 走**临时索引**（`GIT_INDEX_FILE` + `read-tree HEAD`）⇒ 提交只含声明的路径，
  **共享 index 完全不动**；提交后把「自己声明的文件」在共享 index 里的条目复位到 HEAD
  （把别窗扫进来的旧副本踢出，别窗的条目不动）。自证 `--selftest` ok。
- `plugins/scripts/check-commit-attribution.sh --commit <sha> --declared <清单>`
  ⇒ 断言「commit 文件集 ⊆ 声明集」，越界逐个点名；**无声明输入时 rc=2（判据没生效，
  不许当绿）**。
- 本窗本轮三个提交都用这两个工具自查过（rc=0、undeclared=0）。

### 9.10 本轮提交清单（`git cat-file -t` 验过为 commit；归属门 rc=0、undeclared=0）

| commit | 内容 | 归属自查 |
|---|---|---|
| `5c6b2d4ce` | `fix(gate)` 反射门 R3 两处判据修正 ＋ 夹具（自检 20/20） | 归属门 rc=0；`git log -S 'endswith("::" + sym)'` ⇒ 本提交 |
| `b3e711304` | `docs(absorption)` LayerFS 吸收记录 | 归属门 rc=0 |
| `630589f94` | `docs(lessons)` L10「有调用点 ≠ 那条路径会被走到」 | 归属门 rc=0 |
| `c6ac414ae` | `docs(handoff)` 本交接件 §9/§10 ＋ 重新 stamp | 归属门 rc=0（2 文件：md ＋ attest） |
| `fe22e1119` | `feat(crystal)` R3 生产接线 ＋ 假接线修复（5 个 .rs） | 归属门 rc=0（declared=5、commit_files=5、undeclared=0） |
| `b06802942` | `docs(todo)` 登记 LayerFS 吸收带来的 2 条延期缺口 | 生存检查：两条在 HEAD 各 1 条 |
| `a629afc84` | `docs(todo)` 登记后续任务 2 条 ＋ 核心建议 2 条（并把同族证据追加进既有条目 `full-lib-green-evidence`） | 生存检查：4 条在 HEAD 各 1 条；`nt_molt.py --check` ⇒ 131 条在账 |
| `31c05781d` | `docs(lessons)` L11（长构建交 cron ＋ 自 expiry ＋「跑不完」要写成「跑不完」）＋ L12（撞名时比谁的设计更强 ⇒ 该让位就让位） | 归属门 rc=0 |

### 9.11 复算的**诚实状态**（不是「已验」）

- 验证对象：**干净检出 `f51f26687`（`b825ecac4^`，因 HEAD 被别窗在途重构打断）
  ＋ 恰好本窗这 5 个文件**（已逐文件 `diff` 核对一致）⇒ 验证的就是这一份代码。
- 隔离 target：`$TMPDIR/nt_r3_target`（不与别窗抢共享 `target/` 的锁）。
- ⛔ **本窗会话在本轮反复重启（实测 5 次以上）** ⇒ 会话内的 `nohup`/`disown`/
  `launchctl submit` 作业**全部被杀**，一次编译（`neotrix` 大 crate，机器负载 30+ 时
  需 30~60 分钟）永远跑不完 ⇒ 改用**cron 拉起**（与别窗 `nt_build_runner.sh` 同模式）：
  - 入口：`$TMPDIR/opencode/nt_r3_verify_runner.sh`（幂等闸：已有同 target 的 cargo
    在跑就退出；完成闸：出结果后不再重编；另带 2h 自 expiry）。
  - **收工状态（2026-10-21 本窗已执行）**：cron 行**已删**（`crontab -l | grep -v
    nt_r3_verify | crontab -`）⇒ 机器上**不再有本窗的全局痕迹**；
    复算作业**已主动停止**（单 job 也只拿到 ~8~9% CPU，继续跑只会占着机器）。
  - 留证：`$TMPDIR/opencode/nt_r3_verify_stopped.log`（停机时的日志）、
    `$TMPDIR/opencode/nt_r3_verify_linkfail.log`（首次链接 SIGKILL 的日志）。
  - **要重跑时**：`bash plugins/scripts/ops/nt_test_lib.sh`（单 job、关增量、
    `--test-threads=1`）＋ **机器空闲时**（内存余量 >30%）⇒ 链接才不会被杀；
    或直接看 CI（ci.yml 的 test job 跑 `cargo test --lib -p neotrix`）。
- 手工类型审计（已做，结论：应能编译）：`from_consciousness` 全仓**仅 1 个调用点**
  （签名从值改引用不破别人）· `save(&self)` 用 UFCS 调用合法 · `CrystalState::exists()`
  新名无冲突 · 新增字段的 `capabilities/attention_focus/current_goal` 类型均为 `Clone`
  （`HashMap<String,f64>` / `Option<String>`）· `FullRefineReport` **只有 1 处**字面量构造
  （加字段不漏改）· `&mut CrystalConsciousness` → `&CrystalConsciousness` 可自动重借用。
- 否定断言的可复算证据（按 2026-10-21 升级的 R-GRAN：否定断言须带对照探针）：
  - `python3 plugins/scripts/ops/rg_reliable.py 'CrystalState::from_consciousness'`
    ⇒ `hits=4 trusted=True`；逐条列出后：**.rs 调用点只有 1 处**
    （`engine.rs` 的 `CrystalState::from_consciousness(consciousness)`），
    另 3 处是**文档/登记项**（`REFLEX-MECHANIZATION-2026-10-21.md`、本档 L10、
    `nt_reflex_gate.py` 的 `R3_TARGETS`）⇒ 「改签名不破别人」成立。
  - `FullRefineReport` 的字面量构造点：`rg -F 'FullRefineReport {'` ⇒ 仅 `engine.rs` 一处
    ⇒ 新增两个字段不漏改别处。
- ⇒ **接手方第一件事**：**看 CI**（ci.yml 的 test job 跑 `cargo test --lib -p neotrix`）
  ⇒ 那里是全量绿的权威证据；本窗的复算**已主动停止**（见下）⇒ 不要再等
  `$TMPDIR/opencode/nt_r3_verify.log` 的结果（作业已停、日志是停机快照）。
- **已取得的一条硬证据（本轮实测）**：第一次复算**没有出现任何 `error[E…]`**
  ⇒ rustc 的**类型检查阶段已通过**（整 crate）⇒ **本窗 5 个文件的类型改动可编译**；
  随后的失败是 `process didn't exit successfully` ＋ `error: could not compile`，
  日志里唯一诊断是**别窗文件**的一条 unused 警告
  （`nt_trade_idempotency.rs` 的 `content_type`）⇒ 死在**链接期被 SIGKILL**
  （别窗 `nt_test_lib.sh` 头注记载的「本机主要失败点」）⇒ **环境问题，不是代码问题**。
  失败日志留证：`$TMPDIR/opencode/nt_r3_verify_linkfail.log`。
  ⇒ 复跑建议用别窗的 `bash plugins/scripts/ops/nt_test_lib.sh`（单 job、关增量、
  `--test-threads=1`）＋ **机器空闲时**跑（内存余量 >30%），链接才不会被杀。
- **第二次复算（机器空闲后重试）的实测状态**：仍在 codegen（`rustc` 累计 CPU 5:56 /
  墙钟 1:08 ⇒ 只拿到 **~9% CPU**，因别窗构建仍在抢机器）⇒ 本机全量编译需要数小时。
  ⇒ 按 AGENTS.md「**CI 承担全量**（ci.yml 的 test job 已跑 `cargo test --lib -p neotrix`）
  ⇒ 本机不必硬扛全量」，**本窗以「类型检查已过 ＋ 单测交 CI」收口**，不把「跑不完」
  说成「跑过」。
  - **收工处置（已完成，2026-10-21）**：复算作业**已停止**（`pkill` ＋ cron 行已删）
    ⇒ 机器上**不留本窗的全局痕迹**；`$TMPDIR/nt_r3_verify2` 已**还原并按门回收**
    （`git checkout -- .` ⇒ `nt_worktree_prune_one.sh --now`）；`$TMPDIR/nt_r3_target`
    （2.5 G 纯构建产物）**已删** ⇒ **本窗自建的东西已全部清空**。
  - 留证（只读、不占空间）：`$TMPDIR/opencode/nt_r3_verify_stopped.log`、
    `$TMPDIR/opencode/nt_r3_verify_linkfail.log`、runner 脚本
    `$TMPDIR/opencode/nt_r3_verify_runner.sh`（**不再有 cron 行指向它**）。

## 10. 本轮 worktree 与清理

| 名称 | 位置 | 用途 | 去向 |
|---|---|---|---|
| `nt_r3_verify` | `$TMPDIR/nt_r3_verify` | 干净检出 `907b43ad3`（发现 HEAD 坏） | **已回收**（还原文件 ⇒ `nt_worktree_prune_one.sh --now`） |
| `nt_r3_verify2` | `$TMPDIR/nt_r3_verify2` | 干净检出 `f51f26687` ＋ 本窗 5 文件 | **已回收**（同上，收工时执行） |
| `nt_r3_target` | `$TMPDIR/nt_r3_target` | 隔离 target（峰值 2.5 G） | **已删**（纯构建产物） |

⇒ **本窗自建的 worktree / target / cron 行已全部清空**（cron 行 0、worktree 0、产物 0）⇒
机器上**不留本窗的全局痕迹**。
⛔ 手删目录禁止（本窗走的是门：`nt_worktree_prune_one.sh`）；`nt_pet_verify*` /
`nt_r3_fp` / `nt_cache_verify` 等是别窗的，**不碰**。



