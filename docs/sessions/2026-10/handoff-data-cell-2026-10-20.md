# Handoff — DataCell recipe + 结构面四道棘轮门（2026-10-20）

> 本件主题：轻核/热能力 ADR §7.2 六道门的可执行子集 + 首个 `p.pure.kernel` DataCell recipe。
> 基线 revision = `ded14f21260d15b9452b3a56de816813de35ef28`（本窗最后提交）。

## 1. 会话标识

- 窗口/交接件：`handoff-data-cell-2026-10-20`（agent 环境，`tty` 实测输出 `not a tty`）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-20 13:50 CST（`date '+%Y-%m-%d %H:%M:%S %Z'` 实测）
- HEAD（本件主体，交接时）：`ded14f21260d15b9452b3a56de816813de35ef28`（`git rev-parse HEAD`）
- 交接件提交：`git log -1 --format='%h %s' -- docs/sessions/2026-10/handoff-data-cell-2026-10-20.md`（仅本文件 + `.attest`；代码基线仍为 `ded14f212`）
- `git cat-file -t ded14f21260d15b9452b3a56de816813de35ef28` → `commit`（实测）
- 本会话提交（`git cat-file -t` 全部 → `commit`）：`1264a0dd9`（P0 B1–B5）· `0559e536a` · `5f75c89d1`（P1 basis 门）· `ded14f212`（本件，17 files）
- ⛔ 未推送：repo-local `push.default=nothing`；远端只保留 docs/简介内容。

## 2. 目标（一句话）

把「能力表达式可无限、生成基有限」的 ADR 落到可执行面：结构面三道门 + 数据面 basis/pipeline 门 + 首个真 DataCell recipe，并诚实记录剩余缺口。

## 3. 已完成（附判据）

### 3.1 结构面三门 + 配置（`ded14f212` 内）

- `plugins/scripts/ops/nt_square_audit.py` + `config/capability-square.json` / `config/capability-square-baseline.json`
  - 真实运行：`cells=16 derived=0 legacy=16 edges=29 max_hop=3 diagonals=2`（`--strict` PASS）。
  - `--selftest` = 13 类死夹具 + 1 活夹具；`derived=0` 是**显式锁定的诚实缺口**，迁移 recipe 须显式改 baseline。
- `plugins/scripts/ops/nt_registry_audit.py`
  - 真实运行：`impls=71 registered=71 declared=71 files=71; skills: files=71 indexed=70 root_nav=SKILL.md; market: json=7 compiled=7 runtime_only=0`（PASS）。
  - `--selftest` = 9 类死夹具 + 1 活夹具；顶层导航页 `SKILL.md` 为显式例外。
  - ⛔ 不复制 `check-skill-gate.sh --strict`（该门当前因他窗 frontmatter/license 缺口红）。
- `plugins/scripts/ops/nt_kernel_surface_audit.py` + `config/kernel-surface.json` / `config/kernel-surface-baseline.json`
  - 真实运行：`ports=9 materialized=7 module_only=1 external=1 scanned_traits=27 new_traits=0 removed_traits=0`（PASS）。
  - `--selftest` = 11 类死夹具 + 1 活夹具；`materialized=7/9` 是**显式锁定的诚实缺口**（`tool` 无统一 trait、`clock` 外部承接），不伪装 9/9。
- `Makefile`：`square-audit` / `square-audit-selftest` / `registry-audit` / `registry-audit-selftest` / `kernel-surface-audit` / `kernel-surface-audit-selftest` 六个目标 + `.PHONY`。
- `.github/workflows/ci.yml`：四道门各「selftest + `--strict`」显式步骤（不注册 `gate-registry.tsv`，与 `check_plugin_manifest.py` 同口径）。

### 3.2 数据面门扩展（basis pipeline）

- `plugins/scripts/ops/nt_basis_audit.py`：`term=p.pure.kernel` recipe 必须声明非空 `pipeline`，`op` 只允许 `PURE_OPS = {"flow_match"}`，`ports`/`protos`/`host_prefixes` 类型与端口范围合法；未知参数判红。
- `--selftest` = **14** 类死夹具 + 1 活夹具（新增 `pure-missing-pipeline` / `pure-unknown-pipeline-op`）。
- 真实运行：`effect_kinds=8 primitives=9 laws=9 H_basis=18 baseline=18`；`recipes=1/128`；`cell_manifests=1 files (1 recipes, 0 primitives)`。

### 3.3 首个 DataCell recipe（本件核心）

- `config/cell-manifests/nt.flow_filter.pure.json`（967 B）：`kind=recipe`、`term=p.pure.kernel`、`basis_refs=["p.pure.kernel"]`、`pipeline=[{op:"flow_match", ports:[80,443], protos:["tcp","https"], host_prefixes:["example.com"]}]`、`row/col=P/G`、`fallback=deny`、`cache.ttl_s=60/lru`。
- `config/cell-selftests/nt.flow_filter.pure.json`（1507 B）：9 个 case（命中/不命中/大小写/缺字段/类型错/未知字段）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_data_cell.rs`（21753 B）：
  - `DataCell` 实现 `CapabilityExecutor`；复用既有纯谓词 `nt_flow_matches`，不抄第二份匹配逻辑；
  - 脊柱 id `data-cell::nt.flow_filter.pure`（与 `plugin::` 命名空间分开，`/reload` 摘 `plugin::` 不会误摘）；
  - 输入严格 `{port:u16, proto:str, host:str}`，缺字段/类型错/未知字段/非对象 ⇒ `Err`（fail-closed）；
  - 未知 `pipeline.op` / 非 `p.pure.kernel` / 缺 cache / 缺 license / 非 recipe ⇒ 构造期 `Err`；
  - `descriptor()` 同时声明 input/output JSON schema；`health()` = `Healthy`；
  - `register_data_cells()` 先摘 `data-cell::` 旧项再登记，只有真正进脊柱的 cell 才写插件名录（避免「名录有、执行无」的反向 drift）。
- 接线：
  - `plugins/mod.rs` 注册 `pub mod nt_data_cell;`；
  - `nt_plugin.rs` 新增 `replace_crystal_plugin_records_for(prefix, records)`（原 `replace_crystal_plugin_records` 改为委托它，语义零变更）；
  - `bin/nt_crystal_serve.rs`：`real_main` 启动装载 + `run_capability_call` CLI 路径装载（HTTP 与 CLI 同一口径）。

### 3.4 验证证据（本件）

- `cargo test -p neotrix --lib nt_data_cell` → **6 passed / 0 failed**（提交前，主工作树）。
- `cargo test -p neotrix --lib` → **14,386 passed / 0 failed / 41 ignored**（提交前，主工作树；较 P0 基线 +17，含他窗新增）。
- `cargo check --all-targets -p neotrix` → `Finished`；仅 2 条他窗 `approval_store.rs`/`approval.rs` dead_code warning。
- 真机 CLI（生产路径，非单测）：
  - `cargo run -q -p neotrix --bin nt-crystal-serve -- capability-call data-cell::nt.flow_filter.pure '{"port":443,"proto":"https","host":"a.example.com"}'` → `{"Ok":{"match":true}}`
  - 同命令换 `{"port":80,"proto":"http","host":"a.example.com"}` → `{"Ok":{"match":false}}`
- Python 门四连（`--strict` 全 PASS）+ `python3 -m py_compile` 四脚本 + `yaml.safe_load(ci.yml)` + `git diff --check` rc=0。

## 4. 正在改的文件（逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| 本件全部路径 | 已提交 `ded14f212`；`git status --porcelain -- <本件路径>` 为空 | 是（已提交） |
| `neotrix-core/tests/nt_trade_pg_e2e.rs` | ⛔ 他窗 staged（`MM`），本件未碰 | 否（他窗） |
| `.neotrix/capability_overrides.json` | ⛔ 他窗 dirty（327 nodes / 43 edges），本件未碰 | 否（他窗） |
| `TODO.yml` | ⛔ 他窗 dirty；`nt_molt.py --check` 实测 OK（26 条在账） | 否（他窗） |

## 5. 下一步（按优先级）

1. **DataCell 扩展**：多 op pipeline、缓存落地（当前清单 `cache` 只是声明，见模块 shortcut 注释）、完整 term 类型检查器（P2，soundness 必须在核）。
2. **overrides 真 delta**：按 ADR §7.2 阻塞注记三条件；②（`merge_overlay` 删除/tombstone 语义）未做前⛔ 不要改 `save_registry` 写路径。
3. **HTTP `/v1/capabilities/invoke` 端到端**：当前真机只覆盖 CLI/hub；起真实服务端验证 DataCell。
4. **生产 cell 全量迁移**：把其余 legacy cell 逐步投影到 `config/cell-manifests/`；若要投影进幻方 ledger，须显式更新 square baseline（`derived` 从 0 起算）。
5. **P2 缺口**：版本化 rollback、market 清单热 reload（当前需重启）、`/reload` 的 fail-closed 窗口（namespace 摘除到重登记之间）。

## 6. 阻塞点

- `.neotrix/capability_overrides.json` 仍为他窗 dirty；本件遵守「不碰他窗文件」纪律，未改 live overlay 与写路径。
- 他窗 WIP 会让 `cargo test -p neotrix --lib` **间歇红**（本件交接时新出现：E0432 `super::nt_activation`、E0063 `Memory.depth` —— 均为 `nt_crystal_core` 他窗改动，⛔ 非本件文件）。本件文件在 `ded14f212` 已冻结；提交前同一测试面是绿的。
- `scripts/plugin-registry.tsv` 缺失（`config/plugin-manifest.toml` 引用它）——既有缺口，本件未处理。
- `check-skill-gate.sh --strict` 仍因他窗 SKILL frontmatter/license 缺口红；本件 registry gate 刻意不复制该判据。

## 7. 给接手会话的话

- 恢复：先读本文件 → `git show ded14f212 --stat` → `git status --short`；以 `ded14f212` 为基线。
- ⛔ 禁止：推 GitHub；清理他窗 dirty 文件；多窗并发全量 `--all-targets`；在共享工作树里用 `git stash`/`checkout --` 前不喊话。
- 本件四道门均有 `--selftest` 死/活夹具：判据改动前先跑 selftest，⛔ 不要「报 PASS 却结构上不可能失败」。
- 若发现本件断言与现场不符：以「命令 + 输出」为准，并在本件原处书面纠正（不删原判）。

## 8. 收工自查（必填）

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 实测摘要：

```
worktree=4 个 | 合计 4889M | target 占 4566M
带未提交改动: 2 个 | 近3h有改动: 3 个
⚠️  3 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
⛔ /private/var/folders/.../opencode/nt_wt_b（10 处未提交，不在任何提交里）
⛔ /Users/neo/Downloads/neotrix/.worktrees/d3verify1020（2 处未提交）
主树：40 处未提交 | target 64871M（只报告，不影响退出码）
```

| worktree | 用途 | 去向 |
|---|---|---|
| 无（本会话未新建 worktree） | — | 无需 prune |

- ⛔ 未手删任何目录；上述 4 个 worktree 均非本会话新建，按「勿删他窗」纪律保留。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 本件 17 个路径（gates/configs/DataCell/Makefile/CI/ADR） | 见 §3 | ✅ `git add` 显式路径 + `git commit --only` → `ded14f212` |
| `neotrix-core/tests/nt_trade_pg_e2e.rs` | 他窗 staged `MM` | ⏸ 留给他窗（本件未碰） |
| `.neotrix/capability_overrides.json` / `TODO.yml` / 其余 ~38 处 dirty | 他窗 WIP | ⏸ 留给他窗（本件未碰） |

### 8.3 门状态

- `nt_worktree_gate.sh check`：已运行（输出见 §8.1）；本件无新增 worktree、未 prune。
- 提交前 `cargo test -p neotrix --lib` 实测 **14,386 passed / 0 failed / 41 ignored**；`cargo check --all-targets -p neotrix` 实测 `Finished`（仅他窗 2 warning）。
- 交接时 lib test target 再次被他窗 WIP 打红（E0432/E0063，见 §6）——**他窗 WIP，非本件引入**；本件 6 个 DataCell 单测在提交前实测全绿。
- Python 四门 + yaml + `git diff --check` 全绿（见 §3.4）。
- `python3 plugins/scripts/ops/nt_lock_audit.py` → `可疑 0 处`（改 `.rs` 后实测）。
- `python3 plugins/scripts/ops/nt_molt.py --check` → `[molt] OK —— TODO.yml: 26 条在账，无违规`。

### 8.4 记录硬核验

- ☑ 提交对象硬验：`git cat-file -t ded14f212` → `commit`（对象库实况，不认退出码）。
- ☑ 落盘硬验：`ls -l config/cell-manifests/nt.flow_filter.pure.json config/cell-selftests/nt.flow_filter.pure.json neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_data_cell.rs` → `967 / 1507 / 21753` bytes（实测）。
- ☑ 时间戳实测：`date '+%Y-%m-%d %H:%M:%S %Z'` → `2026-10-20 13:50:52 CST`；`git log -1 --format='%ci'` → `2026-10-20 13:50:05 +0800`。
- ☑ 三载体：TODO.yml（`nt_molt.py --check` OK）/ 本交接件 / `git status` 状态表三者对账；本件零已完成滞留（本件路径 `git status` 为空）。
- ☑ 重章：见同名 `.attest` sidecar（`nt_handoff_attest.py verify <file>` rc=0；本件首章 hash 见 sidecar）。

### 8.5 非作者读（跨窗复核）

> 本栏由**非本件作者**的窗口/子代理填写；以下为 review 子代理（非作者会话）的只读复核记录。

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| 非作者复核子代理 | 2026-10-20 | ① §1/§8.4 提交对象硬验 | PASS | `git cat-file -t ded14f212` → `commit`（rc=0）；另 `1264a0dd9 / 0559e536a / 5f75c89d1` 三个 `-t` 亦全为 `commit` |
| 非作者复核子代理 | 2026-10-20 | ② **否证式** §4/§8.2「本件未碰他窗两件」 | PASS | `git show --name-only --format= ded14f212 \| grep -c` → `capability_overrides.json`=**0**、`nt_trade_pg_e2e.rs`=**0**；文件数=17 与 §1「17 files」一致 |
| 非作者复核子代理 | 2026-10-20 | ③ §3.3/§8.4 blob 在提交内 + 尺寸 21753/967/1507 | PASS | `git cat-file -e ded14f212:…/nt_data_cell.rs` rc=0；`git cat-file -s` → `21753` / `967` / `1507`，与 §8.4 三个实测值逐一相符 |
| 非作者复核子代理 | 2026-10-20 | ④ §3.4 DataCell 单测数=6 | PASS | `git show ded14f212:…/nt_data_cell.rs \| grep -c '#\[test\]'` → `6` |
| 非作者复核子代理 | 2026-10-20 | ⑤ §3.1 门/配置存在性 + CI 四门（selftest+`--strict`） | PASS | `git cat-file -e` rc=0 ×11（四脚本 + 五 config + ci.yml + Makefile）；`ci.yml` 内四门各成对出现（行 309–328）；Makefile 六目标在行 358–373 |

**总评**：5/5 PASS（含 1 条否证式），§3/§5 类硬断言「可采信」；§3.4 的 cargo 运行数字（14,386 passed / check Finished / 真机 CLI 两例）按复核方约定**未核**，⛔ 不宜转引为已复核。
