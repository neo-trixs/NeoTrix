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

## 2. ⭐ 商用阻断项（P0）：vendored 树仍在仓内

| 指标 | 实测值 | 判据 |
|---|---|---|
| `apps/neobot-desktop` tracked 文件 | **1225** | `git ls-files` |
| 其中 vendored `frontend/`（dsh-tauri，**no-commercial**） | **1149（93.7%）** | 同上 |
| 自持 `neobot-ui/`（前端） | 35（2.9%） | 同上 |
| 自持 Tauri 壳（Rust） | 9（0.7%） | 同上 |
| 磁盘占用 | **654 MB**（其中 632 MB 是 `node_modules`） | `du -sh` |
| 许可状态 | `status: void`（2026-10-01 商用认定自动失效）、`review_by: 2026-12-01` | `.neotrix/LICENSE-EXCEPTIONS.md` ACKNOWLEDGE-2 |

**关键事实**：这棵树**已不在构建路径上**（自 `a56b82b0` 起），
CI 也**只在 `neobot-ui/` 跑 `pnpm install`**（`ci.yml:252`）⇒
它是**纯仓库体积 + 许可面**，不是运行时依赖。

**⇒ 处置建议（需你裁决）**：

| 方案 | 收益 | 代价 |
|---|---|---|
| **A. 删 `frontend/` 整树**（M6 后半） | 仓内文件 −93.7%、许可面清零、`check-license` 简化 | 不可回滚；需先 `git ls-files` 全量确认无消费者（实测 CI/tauri.conf 均无） |
| B. 移到仓外归档 | 仓内清零、可回滚 | 仓外产物**不受 git 保护**（AGENTS.md 明载「删了只能重下」） |
| C. 维持现状 + 到期复核 | 零动作 | 94% 的文件在 no-commercial 条款下，商用分发**仍被挡** |

⛔ **不要在没跑门之前删**：删完 `check-license.sh` 与 `nt_neobot_ui_wiring.py`
可能因「文件不存在」而误判。⇒ 先跑一遍看基线。

**复跑**：
```bash
git ls-files apps/neobot-desktop | sed 's|/[^/]*$||' | sort | uniq -c | sort -rn | head
python3 scripts/ops/nt_feature_viability.py   # 删前基线：必须先 PASS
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

**复跑**：`python3 scripts/ops/nt_api_contract.py`

---

## 4. 前端存活性（P1）

`python3 scripts/ops/nt_feature_viability.py` ⇒ **PASS**

| 域 | 调用 | 已实现 | 死 | 处置 |
|---|---|---|---|---|
| `utils` | 2 | 2 | 0 | ✅ 已全覆盖 |
| `i18n` | 1 | 1 | 0 | ✅ 已全覆盖 |
| `layout` | 12 | 9 | 0 | ⚠️ 全可用但未覆盖（缺 5） |
| `pet` | 5 | 5 | 0 | ⚠️ 全可用但未覆盖（缺 1） |
| `store` / `ui` / `hooks` / `(根)` | MIXED | — | — | 已声明下架（多指向 Stub/Planned） |

**无「今天真能用」的功能被静默丢弃** —— 这道门是绿的。

**复跑**：`python3 scripts/ops/nt_feature_viability.py`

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
| `nt_lock_audit.py neotrix-core/src` | ✅ 0 处 | 本窗 |
| `nt_api_contract.py` | ⛔ **FAIL 4** | **他窗 openhands** |
| `neobot-ui-smoke.mjs` | ⛔ **超时** | **前置已红**（回退 HEAD 同样超时） |
| `check-feature-gates.sh` | ⏸ 未跑（>15min） | 本窗未改 feature 门控 `mod`/`features` ⇒ 触发条件不适用 |

---

## 7. 下一步（按「阻断商用 > 门红 > 框架完工」排序）

| # | 事项 | 类型 | 判据 |
|---|---|---|---|
| 1 | **裁决 §2 方案 A/B/C**（vendored 树去留） | **需你决策** | 商用分发的唯一硬阻断 |
| 2 | 补 4 条契约条目（§3 B 类） | 他窗在途 | `nt_api_contract.py` 转绿 |
| 3 | 修 `neobot-ui-smoke` 超时 | 前置已红 | 需先定位 `nb-settings-open` 为何不可点 |
| 4 | F3：给 `nt_surface` 建「必须有生产调用方」的断言 | 本窗欠账 | 防框架退回 D1/D2 形态 |
| 5 | F1+F4+F5：S3 组件注册化 / 清 `get_dsh_theme` / 处理孤儿常量 | 与 #1 合并 | 删 vendored 树时一并做 |
| 6 | 更新 `FRONTEND-REBUILD-2026-10-01.md:143` 的陈旧断言 | 文档债 | §1 已给证据 |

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

**复跑**：`python3 scripts/ops/nt_mapgen.py && python3 scripts/ops/nt_topology.py`