# NeoBot 缺口台账（2026-10-09 实测重梳）

> 口径：**全部数字为 2026-10-09 本窗实测**，命令逐条附在每节末尾（可复跑）。
> 上一版：`FRONTEND-REBUILD-2026-10-01.md` §3 的 M1–M6 里程碑。
> ⚠️ **该文 §1.4 的「尚未切 `tauri.conf.json`」已被证伪**（见 §1），本篇取代其进度部分。

## 0. 一句话

**M6（切入口）早在 2026-10-01 就完成了，但文档没跟上。**
⇒ 于是「删 vendored 树」这个真正的商用阻断项，**至今没人做**，而它挡着 93.7% 的文件。

---

## 1. ⭐ 已完成但**文档说没完成**（陈旧记录类）

| 断言 | 文档位置 | 实测 | 判据 |
|---|---|---|---|
| 「尚未切 `tauri.conf.json`，两套 UI 并存」 | `FRONTEND-REBUILD-2026-10-01.md:143` | **已切**：`frontendDist = "neobot-ui/dist"`、`beforeBuildCommand = "pnpm --prefix ../neobot-ui run build"` | `git log -S "neobot-ui/dist"` ⇒ 提交 **`a56b82b0`（2026-10-01）** |

⇒ **陈旧记录比没有记录更危险**（R-SCAN-3）：下一个人会以为「切入口」是待办，
从而把 M6 的工作量重复排一遍。

**复跑**：`git log -S "neobot-ui/dist" --oneline -- apps/neobot-desktop/tauri.conf.json`

---

## 2. ⭐ 商用阻断项（~~P0~~ **已于 2026-10-09 解除**）

> **状态：已执行并落账**（提交 `3f4b1d25`，前置裁判修正在 `0c48ef42`）。

| 指标 | 删前 | 删后 |
|---|---|---|
| `apps/neobot-desktop` tracked 文件 | **1225** | **76（−1149 / −93.7%）** |
| 磁盘占用 | 654 MB（632 MB 是 `node_modules`） | −642 MB |
| `check-license.sh` | ⛔ rc=1（FAIL = 正确状态） | ✅ **rc=0** |
| 许可面 | `status: void` + no-commercial 条款覆盖 1149 文件 | 仅剩 `neobot-ui/src/vendor/openghost`（真 MIT，门仍在管并校验一致） |

**执行顺序（P1→P2→P3，裁判先行）**：

| 步 | 内容 | 结果 |
|---|---|---|
| **P2** ⭐ | **先修两道对着死树做对账的门** | 提交 `0c48ef42`。剥出**第 4、5 例**「报 PASS 却结构上不可能失败」 |
| **P1** | 13 个未跟踪文件逐个核实 | 全部无独有内容 ⇒ **丢弃**（归档反而会把要清的许可面请回来） |
| **P3** | `git rm -r` + 清磁盘残留 + 逐路径 `DELETION-INTENT` 声明 | 提交 `3f4b1d25`，135,604 行删除 |

### 2.1 P2 的收获：两道门此前**四层叠加失效**

| # | 缺陷 | 实测证据 |
|---|---|---|
| 1 | `map-check.sh` 只认**双引号** | 交付树单引号 16 / 双引号 1 ⇒ **只看见 1/17** |
| 2 | `map-check.sh` FE 根指向已死的 `frontend/src` | 实测报 `frontend: 2`，真实 20 ⇒ 对着**冻结死树**对账 |
| 3 | `map-check.sh` Rust 侧 `grep "pub fn neobot_"` 只认前缀 | 无前缀命令（`quit_app`/`open_external_url`…）全部消失 |
| 4 ⭐ | `nt_api_contract.py` 正则 `invoke(?:<…>)?\(` **匹配不到 `invokeCmd(`** | 而自持树把**每次** IPC 收口到 `ipc.ts` 的 `invokeCmd()` ⇒ **C 项对交付树结构性失明、恒绿** |

**修法不是继续打补丁，而是删掉第二份实现**：两门复用
`nt_api_contract.py` 已有的注释感知扫描器（新增 `--dump-frontend-cmds` /
`--dump-registered-cmds`）⇒ **判据只剩一份**。

⇒ 前端命令数 **20 → 26**（6 个 `invokeCmd` 调用此前完全不可见），
两门数字与契约表口径**完全一致**（26 / 81）。

**双向敏感度已实测**（绿灯不能是「结构上不可能红」）：

| 注入 | 期望 | 实测 |
|---|---|---|
| 前端调一个不存在的命令 | BROKEN_IPC + `--strict` rc≠0 | ✅ 报出且 **rc=1**；还原后 rc=0 |
| `frontendDist` 指回死树 | D 项报断裂 | ✅ 报 `⛔ D 自持 UI 接线断裂`；还原后 ✅ 完整 |

### 2.2 遗留（**非本次可做**，已登记）

| # | 项 | 判据 |
|---|---|---|
| L1 | `src/lib.rs:11` 的 `FRONTEND_DIST = "../frontend/dist"` 现指向**不存在的路径**，且**零消费方** | `rg FRONTEND_DIST` 只命中定义处 ⇒ 孤儿常量，可安全删 |
| L2 | `get_dsh_theme` 仍注册（`lib.rs:81` + `api.rs:316`）= DSH 概念泄漏 | 自持 UI 不消费它 |
| L3 | `FRONTEND-REBUILD-2026-10-01.md:143`「尚未切 `tauri.conf.json`」陈旧 | §1 已给证伪证据 |
| L4 | `nt_ipc_keys.py` **孤儿脚本**：rc=2 早已 ABORT，且硬编码指向 `~/Downloads/Neo/neobot`（**另一个仓**） | 不在 task-index、不在 CI ⇒ 本轮**刻意不修**（修一个指向别仓的死脚本是浪费） |

---

## 2x. 方案裁决留档（为什么是 A 不是 B/C）

| 方案 | 裁决 | 硬依据 |
|---|---|---|
| **C 维持现状** | ❌ 不是推迟风险，是**带着已触发的违约条款商用** | `LICENSE-EXCEPTIONS.md` ACKNOWLEDGE-2 `status: void`（2026-10-01 商用认定已自动触发）；`Makefile:423` 自述「当前 FAIL 是正确状态」 |
| **B 移到仓外** | ❌ **最差**：它已不在构建路径 ⇒ 移出**零功能收益**；却把「git 可救回的删除」变成「git 救不回」 | AGENTS.md 明载仓外产物「删了只能重下」 |
| **A 删** | ✅ 已执行 | 1149 文件全已跟踪 ⇒ 历史可完整恢复（已实测 `git cat-file -e HEAD~1:…` 成立） |

**复跑**：
```bash
git ls-files apps/neobot-desktop | wc -l                              # 76
git cat-file -e HEAD~1:apps/neobot-desktop/frontend/package.json    # 可逆性
bash plugins/scripts/check-license.sh                                        # rc=0
```

---

## 3. 契约一致性（P1）

| 项 | 实测 | 状态 |
|---|---|---|
| 契约表 | **121 条**（Implemented 66 / Stub 39 / Refused 11 / Planned 5） | — |
| `invoke_handler` 注册 | **81** 个 | — |
| 前端唯一 invoke 命令 | **20** 个 | — |
| A 契约标 Implemented 但未注册 | **0** ✅ | — |
| B 已注册但契约表无条目 | **4** ⛔ | `neobot_computer_lease_grant` / `_status` / `_receipts` / `neobot_stop_all` |
| C 前端调了但契约/注册都无 | **0** ✅ | — |

⇒ **B 类 4 条全部属他窗 `openhands` 在途**（`git show HEAD~n:api.rs` 零命中已隔离验证）。
⇒ **不是本窗引入**，但它让门红，且 `neobot_stop_all` 已在前端消费 1 处
⇒ 契约表不描述它 ⇒ 文档与现实分叉。

**复跑**：`python3 plugins/scripts/ops/nt_api_contract.py`

---

## 4. 前端存活性（P1）

`python3 plugins/scripts/ops/nt_feature_viability.py` ⇒ **PASS**

| 域 | 调用 | 已实现 | 死 | 处置 |
|---|---|---|---|---|
| `utils` | 2 | 2 | 0 | ✅ 已全覆盖 |
| `i18n` | 1 | 1 | 0 | ✅ 已全覆盖 |
| `layout` | 12 | 9 | 0 | ⚠️ 全可用但未覆盖（缺 5） |
| `pet` | 5 | 5 | 0 | ⚠️ 全可用但未覆盖（缺 1） |
| `store` / `ui` / `hooks` / `(根)` | MIXED | — | — | 已声明下架（多指向 Stub/Planned） |

**无「今天真能用」的功能被静默丢弃** —— 这道门是绿的。

**复跑**：`python3 plugins/scripts/ops/nt_feature_viability.py`

---

## 5. ⭐ 本窗新增的框架缺口（P1 · 主体框架未完工）

来源：`NEOBOT-HOST-FRAMEWORK-2026-10-09.md`（提交 `33130651`）

| # | 缺口 | 判据 | 状态 |
|---|---|---|---|
| F1 | 内置四组件仍**硬编码**在 `neobot-root.tsx`，未改注册挂载 | S3 未做 | 📋 |
| F2 | 组件包无独立目录（一个组件 = 一个文件内的一段 JSX） | S4 未做 | 📋 |
| F3 | `nt_surface` **无门**：若有人删掉 `neobot_surfaces` 的调用，重蹈 D1/D2「只有测试调用方」 | 无 `nt_unwired` 断言 | 📋 |
| F4 | `get_dsh_theme` 仍注册（`lib.rs:81` + `api.rs:316`）= **DSH 概念泄漏**，自持 UI 已不消费 | `FRONTEND-REBUILD` §1.6 明确点名要清 | 📋 |
| F5 | `FRONTEND_DIST` 常量（`src/lib.rs:11`）指向 **`../frontend/dist`**（已死的树），且**零消费方** | `rg FRONTEND_DIST` 只命中定义处 | 📋 |

⚠️ **F5 与 §2 是同一件事的两面**：删 vendored 树时这个常量会变成**指向不存在路径的指针**。
⇒ 合并处理，别单独删常量（那会让 §2 的删除失去锚点）。

**复跑**：
```bash
rg -n "FRONTEND_DIST" --glob '!target' .      # 只命中定义处 = 孤儿常量
rg -n "get_dsh_theme" apps/neobot-desktop/src/
```

---

## 6. 门状态全景（2026-10-09 实测）

| 门 | 结果 | 归属 |
|---|---|---|
| `cargo test -p neotrix-neobot --lib` | ✅ **684 passed / 0 failed** | 本窗 |
| `cargo check -p neobot-desktop` | ✅ 0 error | 本窗 |
| `tsc --noEmit`（neobot-ui） | ✅ 0 错 | 本窗 |
| `nt_mapgen.py` | ✅ rc=0，4796 files | 本窗 |
| `nt_map_reconcile.py` | ✅ **35 holds / 0 violated / 0 unknown** | 本窗 |
| `nt_topology.py` | ✅ rc=0，`CODE-TOPOLOGY.md` 265 行 | 本窗 |
| `nt-registry-determinism.sh` | ✅ **PASS**（5 进程逐字节一致，326 节点/43 边） | 本窗 |
| `nt_feature_viability.py` | ✅ PASS | 本窗 |
| `nt_neobot_ui_wiring.py` | ✅ PASS | 本窗 |
| `neobot-check-ipc-keys.mjs` | ✅ 26 键全对齐 | 本窗 |
| `check-license.sh` | ✅ **rc=0（删前 rc=1）** ⭐ 阻断解除 | 本窗 |
| `map-check.sh` | ✅ rc=0（判据已重写：20→26 可见命令） | 本窗 |
| `nt_lock_audit.py neotrix-core/src` | ✅ 0 处 | 本窗 |
| `nt_api_contract.py` | ⛔ **FAIL 4**（他窗 openhands，未变） | 前置已红 |
| `neobot-ui-smoke.mjs` | ⛔ **超时** | **前置已红**（回退 HEAD 同样超时） |
| `check-feature-gates.sh` | ⏸ 未跑（>15min） | 本窗未改 feature 门控 `mod`/`features` ⇒ 触发条件不适用 |

---

## 7. 下一步（商用阻断已解除 ⇒ 排序随之改变）

| # | 事项 | 类型 | 判据 |
|---|---|---|---|
| 1 | L1：删孤儿常量 `FRONTEND_DIST`（现指向**已删**的路径，零消费方） | 本窗欠账 | `rg FRONTEND_DIST` 只命中定义处 |
| 2 | 补 4 条契约条目（§3 B 类） | 他窗在途 | `nt_api_contract.py` 转绿 |
| 3 | 修 `neobot-ui-smoke` 超时 | 前置已红 | 需先定位 `nb-settings-open` 为何不可点 |
| 4 | F3：给 `nt_surface` 建「必须有生产调用方」的断言 | 本窗欠账 | 防框架退回 D1/D2 形态 |
| 5 | F1 / L2：S3 组件注册化 + 清 `get_dsh_theme` | 框架完工 | brief S1 原文 |
| 6 | L3：修 `FRONTEND-REBUILD-2026-10-01.md:143` 陈旧断言 | 文档债 | §1 已给证据 |
| 7 | L4：`nt_ipc_keys.py` 处置（删 or 重指） | 新发现 | 它指向 `~/Downloads/Neo/neobot`，不在本仓门网内 |

---

## 8. Code map 实测快照（2026-10-09）

```
[mapgen] 4796 files -> .project-map/codemap.json
  crates: 186 files, 45350 loc      neotrix-core: 2643 files, 838003 loc
  neobot:  81 files, 48261 loc      docs: 306 files, 65848 loc
  --- trees ---
  layered                 2488 files    793,655 loc
  other                   1357 files    209,388 loc
  doc                      529 files    107,749 loc
  crate                    267 files     93,611 loc
  core-outside-layers      154 files     44,308 loc
  second-tree                1 files         40 loc
meta: rs_total=2890  rs_indexed=2890  rs_with_symbols=2888
```

⚠️ **`second-tree: 1 files / 40 loc`** —— `DIR-REMEDY-2026-09-28.md` §2.5 说的
「`neotrix-core/src/neotrix/`（129 文件 / 43,834 行）逃过 `check-layer-deps.sh` 的第二棵树」
**已降到 1 文件 / 40 行** ⇒ 那个结构性缺口**基本关闭**，不再是 P0。

⚠️ **`core-outside-layers: 154 files / 44,308 loc`** —— 这才是现存的
「层外代码」规模，比第二棵树大一个量级 ⇒ 缺口已**转移**，不是消失。

**复跑**：`python3 plugins/scripts/ops/nt_mapgen.py && python3 plugins/scripts/ops/nt_topology.py`

---

## 9. 2026-10-16 复核（F3/F4/F5 销账，历史行不动）

- F3 ✅ 关闭：`nt_surface` 有生产调用方（`nt_assembly_audit` contracts 维度、
  `bin/neobot.rs:1531` 收口注记、`nt_contract_registry` 注释链、`lib.rs` 重导出），
  `check_tool_entrypoints.py` PASS（0 跑轮点反向链缺装载）。“只有测试调用方”证否。
- F4 ✅ 关闭：`get_dsh_theme` 在全仓 `.rs` 零命中（注册点 `lib.rs:81`/`api.rs:316`
  已不存在）；仅剩脚本桩（主题持久门自检）与任务索引文档提及，非泄漏。
- F5 / §7-#1 ✅ 关闭：`FRONTEND_DIST` 只剩本文档提及，代码常量已删（他人已删，
  本窗 `rg` 取证零代码命中，不重复删）。
- F1/F2（本表 §5）仍 📋：S3 组件注册化未做，非本窗本轮范围。