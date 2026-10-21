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

1. **反射门 8 条机器判据收口**：当前 PASS 1 / FAIL 7 ⇒ 逐条修；缺口落在别窗在途文件上的，**只报不代改**。修完把 CI 那一步的 `continue-on-error: true` 去掉改成阻断。
2. **P4/P8 的第二层接线**：解释目前只在 `explain_action()` 里**可用**，`self_report` 还没挂解释；人格层目前只进 `reason` 与有界置信度，**不参与优先级裁决**（保守取舍，要不要更强由用户/ADR 定）。
3. **索引新鲜度门接运行时**：目前只在本地跑；应挂到摄入调度面（`nt_ingest_loop.py`）每轮末尾，陈旧时触发一次全量兜底。
4. **`derived` 仍为 0**：K-G 的另一半（内容级安全 / 家族分类）**纯谓词表达不了** ⇒ 需新 recipe 族或新闭集动词 ⇒ ADR 级议题，未擅自决定。
5. **`core.hooksPath` 指向已不存在的临时目录** ⇒ 提交时门**根本没跑**（已知问题，见 `handoff-2026-10-05-authorization-audit-and-inert-defenses.md`）⇒ 本窗改为**手工跑门并把结果写进交接件**；共享工作树上恢复 `core.hooksPath` 会立刻挡住别窗提交 ⇒ 未擅自改全局配置。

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
