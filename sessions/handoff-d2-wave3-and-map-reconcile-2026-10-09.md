# handoff — D2 Wave-3 + map-reconcile 修复（2026-10-09 收工）

> 本窗口负责：**D2 Wave-3 逐项裁决** 与 **`check-gate-satisfiable.sh` 未开工**。
> 用户已授权统一收口全部交接；本文档只覆盖本窗口**实际改过**的东西，其余见
> `docs/architecture/FOLLOWUP-TASKS-2026-10-09.md`（统一总账）。

## 1. 本窗口 4 个提交（均已 `git merge-base --is-ancestor HEAD` 核实）

| commit | 内容 |
|---|---|
| `cbc378db` | `always_on` 间隔接回配置 + 删硬编码常量 |
| `e1b9d9a7` | 4 个未接线字段就地标注证据（零删除） |
| `d144b0d2` | `human_oversight` 节点 C2→C1，去虚假 `wiring_evidence` |
| `0cef5427` | `map-reconcile` 加 `needs:` 前置谓词 |

## 2. 三个「先证伪直觉、再动代码」的实例

### 2.1 `always_on_interval_secs` —— 裁决器说 `spec`，真相比「未接线」更糟

裁决器把它判为「有 `handle_always_on` 但字段零读点」。**去 spawn 点看**：

```
run.rs:989  spawn_handler!(ALWAYS_ON_INTERVAL_SECS, "always_on", |h| h.handle_always_on().await);
```

间隔是**硬编码常量** ⇒ 用户把配置改成 600，实际还是 120 秒跑。
`spawn_handler!` 的两条编译期校验（字段名去后缀 == handler 名 / body 里出现
`handle_<名>`）**都要求传字段路径**，字面量分支不做校验 ⇒
「名字对得上却没接上」能一路溜过去。

⛔ 顺带订正 `run.rs:833` 那句注释：它说的是「字段有读点（不是死配置）」，
**本例更隐蔽 —— 字段根本没有读点**。

修法：`spawn_handler!(cfg, always_on_interval_secs, …)` + 删常量（默认值 120
仍在 `BackgroundConfig::default()`，运行语义不变）。
裁决器实测 `spec → wire`，总计 **wire 29→30 / spec 7→6**。

### 2.2 `prediction_interval_secs` —— 是**被遮蔽**，不是「未实现」

真实读点是**另一个字段**：

```
run.rs:974  spawn_handler!(cfg, world_prediction_interval_secs, |h| h.handle_prediction().await);
```

### 2.3 `human_oversight` —— 依据是源码里已写好的指示，不是我的判断

`nt_governance/mod.rs:7-18` 明写「能力节点同步 C2→C1（去掉虚假 wiring_evidence）」，
而节点当时仍是 `c2integrationtest` + 一条指向**已删类型**的 `wiring_evidence`
⇒ 一个声称「有集成测试证据」的节点，唯一的测试 2026-10-07 就删了。

⛔ 刻意**没有**把那段说明塞回 `wiring_evidence`：该字段语义是
「这段能力由哪个 file:line 支撑」，放一句「它没有支撑」进去
= 让下一个读者以为它有。改记 `wiring_note`。

## 3. ⭐ 本窗口最有价值的一条：`needs:` 前置谓词

干净检出跑 `nt_map_reconcile.py` ⇒ `violated=1`，看起来是「地图过期」。
**实测回主树跑同一条命令 rc=0** ⇒ 断言是真的，不是假的。
rc=2 的真实含义是缺 `.project-map/edges-all.jsonl`，而 `.gitignore:341`
明确忽略 `.project-map/` ⇒ **该断言在干净检出里结构上不可能 PASS**。

**与 2026-10-07 那 3 条「报 PASS 却结构上不可能失败」同型，方向相反。**

⇒ 加 `needs:<路径>`；缺前置记 **SKIPPED**，⛔ **不是 HOLDS**，
汇总多打一列 `skipped=N`，退出码 **3**（除非 `--allow-skip`）。

证伪测试（防「skip 分支其实永远走不到」这种新写法）：

| 环境 | rc | 结论 |
|---|---|---|
| 主树（有 edge db） | 0 | holds=35 violated=0 skipped=0 |
| 干净检出（无） | 3 | holds=33 **skipped=2** violated=0 |
| `needs:` 指向不存在文件 | 3 | 同样 skipped=2 ⇒ skip 真被触发 |

⚠️ 补丁自身第一版有个 bug：`'' if row['missing'] is missing else '…NOT PRESENT'`
—— `is` 比的是列表对象，我每处都新建了列表 ⇒ **恒为 False** ⇒
前置**存在**时也误报 `NOT PRESENT`。已按空/非空改。
**教训：谓词类新代码，「存在/不存在」两态都要各跑一次。**

## 4. D2 Wave-3 剩余 5 项：⛔ **本节已被推翻，无需行动**

⚠️ **下面这段是错的，别照做。** 我原先写「接线哪一侧取决于哪个才是正确周期，
需逐个读 handler 签名」—— **根本不存在 handler 签名可读。**

### 实测（逐条 rg，不是推演）

| 字段 | `handle_<x>` 定义 | 读点 | config.rs 已有标注 | DEBT-LEDGER |
|---|---|---|---|---|
| `mine_interval_secs` | **不存在** | 无 | ✅ | ✅:256 |
| `thinking_interval_secs` | **不存在** | 无 | ✅ | ✅:256 |
| `geo_update_interval_hours` | **不存在** | 无 | ✅ | ✅:256 |
| `nt_world_crawl_interval_secs` | **不存在** | 无 | ✅ | ✅:256 |
| `panorama_interval_secs` | **不存在** | 无 | ✅ | ✅:256 |

### 我错在哪：误解了裁决器 `spec` 的语义

`nt_d2_adjudicate.py:176-178`：

```python
elif is_spec and is_interval:
    verdict = "spec"
    why = "interval 类 + 源码自带「不要删」维护指令 ⇒ 规格声明，删掉会抹掉意图"
```

`spec` 的意思是「**这是已登记的待实现规格，别删**」，
**不是**「handler 存在但没读这个字段」。我默认了后者，
于是给下一窗口留了一条**指向不存在代码的死路**。

⇒ 这 5 项的**正确状态就是现在这样**：config.rs 已带
「功能已**声明**但读者未实现。⛔ 不要删」标注，DEBT-LEDGER:256 已登记
numeric SPEC 组。**零行动。**

⭐ 元教训：`i-have-adhd` 那条规则问的是绝对条件，
而我连「绝对条件」是哪个都没查就动手了。
**接裁决器结论前，先读裁决器是怎么得出那个结论的。**

## 5. 干净检出全量门（HEAD，本窗口实测）

| 门 | rc | 结果 |
|---|---|---|
| `check-naming.sh` | 0 | 1612 = baseline（advisory，⛔ PASS ≠ 合规） |
| `check-layer-deps.sh --strict` | 0 | 12 known / **0 new** |
| `check-unwrap.sh --strict` | 0 | 513 = baseline，**0 NEW** |
| `check-truth-surface.sh --strict` | 0 | 28 baseline，offender 全 0 |
| `check-fake-signal.sh` | 0 | 17 = baseline |
| `check-feature-gates.sh --quick` | 0 | PASS |
| `nt_lock_audit.py` ×3 crate | — | 各 **0** |
| `nt-registry-determinism.sh` | 0 | 326 节点 / 43 边零丢失 |
| `nt_map_reconcile.py` | 3 | 35 asserts / 33 holds / **0 violated** / 2 skipped |

测试：neotrix lib **13698 passed**；neobot(wecom+gateway) **718**；bins **9**。

## 6. 未提交 / 未动的

- ⛔ **`check-gate-satisfiable.sh` 仍是 rc=124 超时，本窗口未开工**（见总账 P2-1）。
- ⛔ 继承代码 WIP 仍**未跟踪**，未验证未提交：
  `nt_source_score.rs` / `nt_core_search_miss.rs` / `commit_gate.rs` /
  `nt_quantum_register.rs` / `source_score.rs` / `nt_meta_integration.rs.disabled`。
- 共享主工作树当时被**另一窗口未跟踪**的 `nt_trade_kb/`（mtime 秒级）编译错误挡住
  ⇒ 本窗口所有验证都在隔离干净检出上做（只搬改动文件）。⚠️ 遇到该报错先看
  `git status --porcelain`，不要去「修」不属于自己的文件。
- ⚠️ 本窗口提交期间，另一窗口插入了 `6d561a97 feat(neobot-ui) UI 重写`。
  我的 4 个提交与它的先后已用 `merge-base --is-ancestor` 逐条核实。

## 7. 收工自查

- worktree：`wire` / `final` / `vtest` **全部 `git worktree remove` + `prune` 已收**。
  ⛔ 剩下 5 个 worktree 是**别的窗口的脏树**，按 R-DISK-5 不得手删。
- 本窗口 4 个提交全部落盘且是 HEAD 祖先；无遗留未提交改动。
- `sessions/README.md` 索引：本文档尚未登记（下一窗口补，或你顺手加）。