# Runbook — 从零跑一轮 harness 实验

> 目标：跑完能回答三个问题——**改了没有 / 是不是真的更好 / 下次同类任务能复用什么**。
> 所有命令都在仓根执行。`H` 是执行体别名。

```sh
H="python3 plugins/scripts/ops/nt_harness.py"
S=".neotrix/harness/neotrix-surface.json"
R=".neotrix/harness/runs/<task>-$(date +%Y%m%d)"
```

## 0. 跑之前：仓面自洽

```sh
$H scan --tree . --surface "$S" --mode repo --strict
```

期望：`"status": "PASS"`，并记录实测的 `always_on_chars` 与 `editable_files`。

失败时按报错修**面**，不要放宽判据：

| 报错 | 含义 | 修法 |
|---|---|---|
| `editable glob matched no file` | 面写错了 / 文件被删 | 改 glob 或补文件；⛔ 不要删这条 glob |
| `editable match is also frozen` | 同一路径既让改又不让改 | 二选一；评测器/语料必须留在 frozen |
| `forbidden marker '<marker>' in …` | 评分结论写进了模型能读的文件 | 把分数移进 `candidates.json` / `selection.json` |
| `always-on content N chars > cap` | 常驻上下文超帽 | 删冗余；⛔ 不要只调大 cap（cap 是预算，不是装饰） |
| `skill … not named in always-on text` | skill 永远不会被触发 | 在 `AGENTS.md` 路由表加一行 |
| `skill … name … != dir` | frontmatter 与目录漂移 | 改 frontmatter（引号可有可无） |

## 1. 建 run

```sh
$H init --run "$R" --task <task-id> --domain security-audit \
        --surface "$S" --k 1 --mode agg --baseline <当前基线>
```

`init` 会：

- 把 `frozen` glob 展开成 `frozen.json`（逐文件 sha256）；
- 校验 `editable` 与 `always_on` 非空；
- **冻结 glob 零命中直接失败**（防「空冻结集」假门）。

`--baseline` 是棘轮：`select` 时 `score < baseline` 会被拒绝。取**当前系统在同一评测上的实测值**，
不是目标值。

## 2. 记账：R=4k / P=3k

k=1 时正好 4 条 rollout + 3 条 session：

```sh
# 基线
$H record --run "$R" --kind rollout --label base0 --usd 0
$H record --run "$R" --kind session --label inv0 --attempts 1
$H record --run "$R" --kind session --label dom0 --attempts 1

# 候选（INV / DOM）
$H record --run "$R" --kind rollout --label cand-inv0 --usd 0
$H record --run "$R" --kind rollout --label cand-dom0 --usd 0

# 组合阶段 + 终稿
$H record --run "$R" --kind session --label agg0 --attempts 1
$H record --run "$R" --kind rollout --label final0 --usd 0
```

规则：

- `label` 全局唯一（同 kind 内）。重复立刻被拒——**不要改 label 重记**，那是掩盖覆盖。
- 失败重试：`--attempts 2`，重试**不**增加 rollout 计数。
- 没跑就写 `delivered:false` 进 `candidates.json`，⛔ 不要记一笔假账。

## 3. 校验

```sh
$H verify --run "$R" --strict
$H status --run "$R"
```

`verify` 会重算冻结文件的 sha256。实验中语料/评测器被任何窗口改动都会红——
这是**正确行为**，不是 flake。

## 4. 打分与选择

`candidates.json`：

```json
{
  "candidates": [
    {"label": "base0",  "score": 0.714, "cost_usd": 0.0, "delivered": true},
    {"label": "final0", "score": 0.857, "cost_usd": 0.0, "delivered": true},
    {"label": "cand-dom0", "score": 0.571, "delivered": false, "error": "stage failed twice"}
  ]
}
```

- `score` 必须是**同一评测、同一语料**上的数字；不同口径的数字不可比。
- `delivered:false` 或无 `score` ⇒ 进 `dropped`，保留原因。
- 排序：`score` 降序 → `cost_usd` 升序 → `label`。

```sh
$H select --run "$R" --candidates candidates.json
```

- 成功：`[OK] selected …`，写 `selection.json`（`ratchet_ok: true`）。
- 棘轮拒绝：返回 1，**但仍写** `selection.json`（`ratchet_ok: false`）作为拒绝记录。
  ⛔ 不要拿它去 `adopt`；换更好的候选重跑。

## 5. 采纳与沉淀

候选树必须**镜像仓内相对路径**，并且**必须完整**（带上所有 always-on 文件 ——
模型常读的那些；只带「你改的那个文件」会被判 `always-on file missing`）：

```
<candidate-tree>/
├── AGENTS.md                                    # 必须（always-on）
└── plugins/skills/root/<name>/SKILL.md
```

> 为什么不让「只交改动」：库里的条目要能被下一个任务**直接当完整 harness 读**，
> 而且候选树的常驻字符数必须能重算（半棵树验不了常驻预算）。

```sh
$H adopt --run "$R" --task <task-id> --domain security-audit \
        --tree <candidate-tree> \
        --cue "同域任务 + 隐藏载荷评测" \
        --lesson "先冻结语料再改规则；分数只进 selection" \
        --evidence "cargo test -p nt-jailbreak-detect --test heldout_eval 复跑 rc=0；语料 sha256 见 frozen.json" \
        --confidence high
```

- 三字段任一为空 ⇒ 拒绝。
- `evidence` **不得**含评分结论标记（字面量清单以 `.neotrix/harness/neotrix-surface.json` 为唯一源；库会被下一个任务读）。
- 生成 `library/<domain>/harnesses/<task>/{harness/,EXPERIENCE.md,experience.json}` 并重建 `INDEX.md`。
- `experience.json` 是**自我循环桥**：`schema=1`、`session_id=harness_<run>_<task>`、`domain∈NT-*`、entries 含 content+evidence。`adopt` 自动生成；手工塞进 library 的旧条目会在 `audit` 报红。

## 6. 下一个任务前：剪枝

```sh
$H prune --run "$R" --domain security-audit --keep <task-id>
```

只保留**当前及更早**的任务条目，防「未来任务」的经验泄漏进当前任务。

## 6.5 全链条审计 + 接进自我循环

```sh
# 一次重算：surface 静态面 + 每个 run 的账本/棘轮 + 最新完成 run 的冻结哈希 + 经验桥
$H audit --root . --strict --require-run

# 经验桥 → KB experience 命名空间（Rust `neotrix-experience absorb -` 是唯一写入源）
$H publish --run "$R" --dry-run     # 先看会写什么（不碰 KB）
$H publish --run "$R"               # 真写；重复 publish 由 session_id 幂等拒绝
```

然后：

```sh
# MCP：看 recursive_harness.surface_ok / runs / completed_runs / adopted / failures
# consciousness_status -> 下一次 consciousness_tick 会把采纳能力同步进 NT-META 分支
```

Rust 侧（`nt_core_recursive_harness.rs`）**每个 tick** 都会独立重算同一组不变量，
红则压低 NT-META 健康、且**不内化**。⛔ 不要为了让自检变绿去改 `frozen.json`；
正确修法是重跑一轮。

## 7. 真实评测怎么接

域 `security-audit`（已有可复跑评测）：

```sh
cargo test -p nt-jailbreak-detect --test heldout_eval -- --nocapture
```

`--nocapture` 才看得到三项指标与逐条 miss。把数字填进 `candidates.json`，
**不要**写进 `AGENTS.md` / `SKILL.md`。

域 `agent-instructions`：

```sh
$H scan --tree . --surface "$S" --mode repo --strict
```

`scan` 本身就是评测器：帽子 / 冻结面 / skill 触发 / 禁用标记。

## 8. 故障排查

| 现象 | 原因 | 处理 |
|---|---|---|
| `init` 报 `frozen glob matched no file` | 语料路径变了 / 新克隆没拉 LFS | 修正 glob；⛔ 不要改成 `frozen: []` |
| `record` 报 `duplicate rollout label` | 同 label 已记过 | 换新 label 重跑；查 `ledger.jsonl` 哪次被覆盖 |
| `verify` 报 `budget identity violated` | 少记/多记 | 对齐 `4k/3k`；检查 `status` 的 `R/expected_R` |
| `verify` 报 `frozen input changed` | 语料或评测器被改 | 等改动提交后**重新 init**；旧 run 的结论作废 |
| `select` 返回 1 | 棘轮拒绝 | 候选确实更差；继续改，不要下调 baseline |
| `adopt` 报 `off-surface file` | 候选树里混入日志/`target/`/`.git` | 只打包 harness 组件。⚠️ **2026-10-20 实测**：`<skill>/PROVENANCE.md` 也属 off-surface（`editable` 只含 `SKILL.md` / `references/**`）⇒ 候选树只放 `SKILL.md` + `references/`，署名文件留在仓里 |
| `scan --strict` 报 `not named in always-on text` | skill 未接线路由 | 在 `AGENTS.md` 加一行（并确认没超帽） |
| `audit` 报 `latest run: frozen file changed since run` | 被采纳的结果已不可复现（或冻结面被中途替换） | 重跑一轮；⛔ 不要改 `frozen.json` |
| `audit` 报 `lacks the self-loop experience.json` | 旧格式 / 手工塞进 library 的条目 | 重新 `adopt` |
| `publish` 报 `neotrix-experience CLI not found` | 未安装 / PATH 不含 | `cargo install --path neotrix-core --bin neotrix-experience` 或 `--experience-cli` |
| `scan`/`status` 报缺 `--surface`/`--run` 的**用法错（退出 2）** | 参数省略（2026-10-20 前是 traceback 崩溃：空 `--surface` 变 `Path('.')`） | `scan` 省略 `--surface` 会回落仓内 surface；`status` 省略 `--run` 会取 runs_dir 最新 run；其余命令必须给 `--run` |

## 9. 收工检查表

- [ ] `--selftest` → 36/36
- [ ] `scan --mode repo --strict` → PASS
- [ ] `status` 的 `R/P` 与 `expected_R/expected_P` 相等
- [ ] `selection.json.ratchet_ok == true`
- [ ] `audit --root . --strict --require-run` → `failures: []`
- [ ] `publish --dry-run` 能看到每个采纳条目的 `NT-*` 载荷
- [ ] `EXPERIENCE.md` 三字段有可核对证据
- [ ] 没有为过测改冻结语料 / 评测器 / 引擎
