# 标准化审计（STANDARDIZATION-AUDIT-2026-10-13）

> 问题：当前目录架构是否标准化？方法：只用本仓门与正典作判据，不用印象。
> 基线：STD v1.0.8（正典）+ DOCUMENTATION-MAP v1.0.0 + 四道结构门实测。

---

## 一、分域评级（证据链）

| 域 | 评级 | 判据与实测 |
|---|---|---|
| L0–L6 层依赖 | ✅ | `check-layer-deps --strict` PASS，violation 0 |
| 命名 | ✅ | 12 crate 全 `nt-*`/`neotrix-*`；naming 棘轮 1612→1539 |
| 孤儿目录 | ✅ | 0 新增（2 已知已基线） |
| skills/ | ✅ | 62 SKILL.md，frontmatter 0 缺失；plugin_manifest PASS 0/21 |
| scripts/ | ✅ | 双表 + 门 + 探针 + 元门；plugin_manifest C1–C6 全绿 |
| docs/ 顶层 | ✅ | DOCUMENTATION-MAP 声明分类 |
| docs/architecture/ 体量 | ⚠️ | 248 文件；README 索引覆盖率 **18/245（7%）** ⇒ 索引名存实亡（见 §四） |
| truth-surface | ✅→⚠️ | 1 NEW（`nt_elf_layout_tests.rs`）经查是**门假阳性**（见 §五），已基线+注因 |
| layer-map 未决两树 | ⚠️ | `nt_memory`/`nt_mind` 标真典候选，未终裁（需专项，不在本批） |
| entry/bin/pipeline/server | ✅ | **豁免设计**（见 §三），已补显式声明 |

**总结论：核心代码高度标准化且有门锁死。本批关闭门外之地与 truth-surface NEW；
剩余：文档索引重建-or-降级（决策项）、两大树终裁（专项）。**

---

## 二、正典依据（标准化是什么）

- **STD v1.0.8**：唯一规则正典，RFC 2119 措辞，每条带 `[Verify:]`（无 verifier 不是 rule）。
- **AGENTS.md §4.2**：分层 L0→L6 + `nt_` 前缀 + facade 通道 + 层归属真源 `layer-map.json`。
- **DOCUMENTATION-MAP v1.0.0**：文档分类存放（"禁止私自构建文件"）。
- **DIR-REMEDY §四 P0**：归属显式化，不搬文件——本批门外之地沿用此先例。

---

## 三、门外之地裁决：豁免设计（证据）

| 方向 | 实测 | 结论 |
|---|---|---|
| entry/bin/pipeline/server → L层 | 28/29/6/1 文件引用 | 组装层向下消费，符合分层 |
| L层 → 门外之地 | **0 引用** | 无反向依赖，方向干净 |
| 门覆盖 | 层门只查 L1–L5 上行 + neotrix/ 映射 | 门外是**设计内豁免**，不是漏网 |

⇒ 按 DIR-REMEDY 先例补**显式声明**（`layer-map.json` trees 加 4 条
`role="assembler"`：entry 31 / bin 31 / pipeline 7 / server 2 文件）。
门对非 primary 直接跳过 ⇒ **零 enforcement 变更**，纯声明。
附带契约（已验证）：L→assembler 引用必须保持 0（反向即违规）。
`agent.rs`/`config.rs` 系单文件 crate 接线（类 lib.rs），不在 trees 模型内，不登记。

---

## 四、文档索引：7% 覆盖率，不建门（如实修正原建议）

- 实测：README 索引命中 18/245（文件名子串匹配，已属宽松口径）。
- 原建议「新增文档必须登记索引」在此数据面前不成立：在 93% 存量未索引的
  语料上立门 ⇒ 首日即恒红（恒红的门比没有更坏）。
- 修订建议二选一（需主人拍板）：**A. 索引重建**（245 文件补链，一次性大 churn）
  / **B. 降级为分类导航**（README 只指分类，明细用 `nt_find.py` 现查，与指针守恒一致）。
  本批不预设立场，只记录数据与选项。

---

## 五、truth-surface NEW：门假阳性，已基线+注因

- `nt_elf_layout_tests.rs`（89KB，已提交）被报 UNDECLARED。
- 实锤：`nt_elf_layout.rs:2268` 有 `#[path = "nt_elf_layout_tests.rs"]` 显式包含——
  文件**被编译**，门因"只认同目录 mod.rs 里的 #[path]"而漏判。
- 处置：进 baseline（棘轮容忍已知项）+ 注因，**不修门**（门改判据需变异证据链，
  另立专项；且当前行为对真 UNDECLARED 仍有效）。
- NEW offender 归零，`--strict` 在干净检出可绿。

---

## 六、未在本批动的（诚实列出）

- **两大树终裁**（`nt_memory` 237 / `nt_mind` 425 文件）：标真典候选，需逐模块
  消费者审计（R-SCAN：grep 命中不构成证据），工作量属专项，不宜并行塞入。
- **248 文档瘦身**：待 §四 A/B 拍板后动。
- **shell 侧 H4–H6 收敛**（PLUGIN-MIGRATION A2）：独立批次。
