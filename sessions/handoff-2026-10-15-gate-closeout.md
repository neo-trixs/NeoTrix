# Handoff — 剩余问题集中调查 + 自我审计 + 实施方案（2026-10-15 第三窗）

承接 `handoff-2026-10-15-merge-gate.md`（P0-1/P0-2）与 task-index 修复
（`2e3b5932c`）。本窗任务：自审已交产出、查清剩余红门、集中落地。

## 0. 本窗提交

| 提交 | 内容 |
|---|---|
| `e627d4330` | 元门 PASS + scan 全绿（退役 15 门豁免 / 2 实门接 CI / P4 跳过明示 / scan 3 误抓 / 合并门自审缺口 / truth 注释） |

## 1. 自我审计（先审自己，再审别人）

| 审计项 | 方法 | 结论 |
|---|---|---|
| `CountingVerifier`（P0-1） | 重读 trait 同源/锁用法/`#[cfg(test)]` | ✅ 牢固：`unwrap_or` 无 unwrap；测试内 `.lock().unwrap()` 与仓内既有风格一致；不进生产二进制 |
| `check-merge-ready.sh` | 重读聚合器 + selftest | ⚠️ **抓到 1 缺口并修掉**：夹具 4 取「最后一个 token」当脚本路径，对 `nt_find.py --audit` 取到 `--audit` 而静默跳过存在性检查 ⇒ 改逐 token 取首个 `.sh/.py`，无路径则判红。selftest 仍 PASS |
| task-index 84 条改写 | 字段级 diff + audit | ✅ 牢固：仅 `tool` 字段，88 条目数/键序不变，`--audit` 0 problems |
| 变异自证（P0-1/P0-2/合并门） | `rg MUTATION` | ✅ 探针零残留；且还原后立刻提交（本窗复查） |

## 2. 剩余红门根因（每条都是执行法定案，不是印象）

### 2.1 元门 FAIL 5→3→1→PASS（本窗关闭）

- P2/P3 在 task-index 修后自动消除 ⇒ 证实是同一次搬迁连坐。
- P1 17 道：逐条实测运行定性 —— 15 道退役 subject（跑起来就是红：
  `ipc-keys` exit=2「拒绝空过」、`ui-wiring`/`api-contract`/`viability` exit=1
  「目录/契约表不存在」）⇒ 豁免是唯一正确姿势（接进 CI 即红）；
  2 道真零依赖（`forbid-coverage`/`gitleaks-version`，exit=0 且 <0.1s）⇒ 接进 CI。
- P4：`apps/` 已删是事实 ⇒ 跳过并明说（判红=逼人造假）。
- 附带澄清：P1 修前 15→修后 17，多出 2 道是旧版**字符串子串误判**
 （`scripts/X` 是 `plugins/scripts/X` 的子串 ⇒ 误算 wired）。修后才是真值。

### 2.2 scan_surface exit=1 → exit=0（本窗关闭）

3 缺失全是门内解析器误抓：`scripts`/`skills` 是 `nt_mapgen.py` 的 area 标签
（区域名非路径）；`scripts/check-truth-surface.sh` 是该文件自身 echo/注释旧路径。
处置：PROSE 登记（门自带通道）+ 源头改指（门自给修法②）双保险。
修后真扫 22 面（自引用现指向存在路径，+1 合理）。

### 2.3 tier2-cargo 与 feature 矩阵红（**不在本窗，是他人问题，已取证归属**）

- HEAD 已提交破损：`nt_http_engine.rs:572` 引 `plugins_dispatchable`，
  但 HEAD 的 `CapabilitiesInfo` 无此字段（E0609）。引入者 `ba1ba6327`。
  结构体扩展是他窗**未提交 WIP**（`nt_core.rs` M，+114 行）⇒ 不碰。
- 主树 WIP 破损：`nt_capability_hub.rs:796` 多余 `}`，该文件 M 且 mmin<10
 （他窗编辑中间态）⇒ 不碰。
- 本提交零 `.rs` ⇒ 与我无关。我的 P0-1 三文件干净，提交时 399/0 + 变异自证有效。

### 2.4 ci-refs FAIL（他人 WIP）

2 offenders 全是 `plugins/scripts/probes/*.sh` —— 该目录 `??` 未跟踪
（他窗 WIP）。我的 2 个新 CI job 引用已跟踪脚本，干净。

## 3. 验证证据（提交态实测）

| 门 | 结果 |
|---|---|
| `nt_scan_surface.py` | exit 0，22/22 ✅ |
| `nt_gate_coverage.py` | **PASS**（50 门：接 23 / 豁免 27；P2/P3/P4-skip/EXPECT 全过） |
| `check-merge-ready.sh --light` | PASS（tier1 全过） |
| `check-merge-ready.sh --selftest` | PASS |
| `check-truth-surface.sh` | DONE |
| `check-naming.sh` | 无回归（1533 == baseline） |
| `check-layer-deps.sh --strict` | PASS 0 sites |
| `check-crystal-plugins.sh --strict` | clean |
| `nt_lock_audit.py` | 0 可疑 |
| `nt_find.py --audit` | 0 problems |
| `ci.yml` | YAML OK；ci-refs 仅报他窗 probes/ |
| `cargo`（tier2/feature） | 红，他人 `.rs` 破损（§2.3），隔离 worktree 复现确认 HEAD 即红 |

## 4. 真正剩余（诚实清单 + 实施方案）

| # | 项 | 性质 | 方案（已排优先级） |
|---|---|---|---|
| 1 | E2 续 | 外部输入缺失（待编排源 URL）+ LangGraph 已零缺口 | **建议改判关闭**：第二源边际收益≈0；有新缺口再按缺口选源 |
| 2 | 真机拦码样本 | 证据升级（单测已覆盖逻辑） | 可选：用代码生成语料喂 `--verify`，看 `successes 1→0` + `reflux_queued 0→3`（配对比较写法见 P0-1 测试） |
| 3 | naming 1533 | 棘轮债（门绿，只报不拦） | 不动：改口径需干净检出重测基线，另开单 |
| 4 | HEAD E0609 + hub 多余 `}` | 他人提交破损 + 他人活跃 WIP | 不碰：已指名文件:行与引入提交，交属主窗口；tier2 恢复后重跑 merge-full |
| 5 | P0-2 L2 CI 快 job（`on.push: ['**']` 快门） | 提案 | 未实施：CI 触发面影响全窗，需共识；本地合并门已可执行同等检查 |

## 5. 收工自查

- [x] 5 文件 `mmin -10` 全 0 才动手；他窗 WIP（`nt_core.rs`/`nt_capability_hub.rs`/`probes/`等）零改动、未纳入提交
- [x] 每个「修好了」都附修前/修后对照；`scan` 修前 exit=1（21 面/3 缺失）有记录
- [x] 核过「是不是本次带红」：`git stash` 未用（他窗多）；改用干净 worktree 复现 HEAD 即红 + `git log -S` 定引入提交
- [x] 编辑失手 1 次（PROSE 重复键）当场发现并清理，diff 干净
- [x] 变异探针（合并门管道变异、索引回退变异）零残留，还原后重跑确认
- [x] `git log -S "retired(d006aff7d)"` 自查归属只命中本提交；工作树零残留
- [x] worktree 用后 `remove --force` 收掉（他窗 `/tmp/nt-d2` 未碰）
