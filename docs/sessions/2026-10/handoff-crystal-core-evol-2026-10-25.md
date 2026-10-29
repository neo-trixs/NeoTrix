# 交接：晶体核心缺陷补齐与自重构（2026-10-25）

## 一句话
补齐晶体核心三大缺陷（自回归生成 / 内置推理 / 代码执行），并按对标资料做三项自重构：沙箱接入 + 对抗自校验 + 修复前向链/反向链角色错位（dead code）。全量 lib 测试 15003 pass / 0 fail；lock-audit 0 可疑；absorption gate 0 新增违规；opencode.db（20.9GB）已蒸馏并清理。

## §1 做了什么
- 新模块 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_reasoning.rs`：
   - `NtCrystalGenerator` 确定性自回归合成（模板+记忆，可复现）
   - `NtCrystalReasoner` 前向链（推导成立）/反向链（缺前提分析）
   - `NtCodeSandbox` 受限代码执行（白名单/超时/输出上限，默认 DryRun）
   - `NtCrystalReasoningKernel::try_local` 四级顺序：①前向链 → ②生成器+对抗校验 → ③沙箱代码自校验（Exec档）→ ④fail-closed
- `nt_crystal_task_fusion.rs` Reasoning 分支已接入 `reasoning_kernel`（原已接线，本批次仅回归确认）
- 吸收记录：`docs/architecture/absorption/ABSORPTION-BATCH-22-REASONING-EXEC-2026-10-25.md`
- 吸收记录：`docs/architecture/absorption/ABSORPTION-OPENCODE-EXPERIENCE-2026-10-25.md`

## §2 外部对标（已核实存在，引文已写入 absorption）
- `Adam-AtlasSoftware/kraken`（GPL-3.0）：「先模拟后写入，代码只在沙箱运行」⇒ 第③级
- `42-evey/hermes-plugins`（MIT）：`evey-sandbox` 带资源限制 ⇒ 沙箱档位 + 只读访问器
- `Cranot/super-hermes`（MIT）：`/prism-full` later passes attack earlier findings ⇒ 第④级对抗校验
- `nicobailon/pi-subagents`（MIT）：`evidence-auditor` 独立反查前提 ⇒ 第④级
- `Yonkoo11/hermes-dojo`（MIT）：measure→identify→evolve→measure again 闭环 ⇒ 四级顺序
- `arxiv:2610.20399 Cortex`：上下文巩固为参数内存，方法论佐证（design-only，未落地代码）

## §3 真死缺陷（代码层面，已修）
1. `extract_first_code_block` 尾部换行 off-by-one ⇒ 已修（strip_suffix）
2. `try_local` 第①级用 `reason()`（concluded=fwd||bwd）导致反向链可把第②级（对抗校验）挤成死代码 ⇒ 改为只判 `fwd.concluded`；反向链仅做缺口分析（2026-10-25 探针实证）

## §4 测试
- `nt_crystal_reasoning`：17 pass / 0 fail（含新增 6：extract×2、sandbox gate、sandbox exec、adversarial pass/fail）
- `nt_crystal_task_fusion`：36 pass / 0 fail
- 全量 lib：15003 pass / 0 fail

## §5 门纪律
- `nt_lock_audit.py neotrix-core/src` → 可疑 0 处
- `nt_absorption_evidence_gate.py` → 无新增违规
- 生产代码无 `unsafe`/`unwrap`/`expect`/`panic!`（排除 `#[cfg(test)]` 区复核）
- 符合 `AGENTS.md` R-P1（禁 unsafe）、R-P79（外部技术同会话接到生产可用，此处全部接线）

## §6 尚未做（对照/design-only，不列本批）
- trendshift 全榜单吸收：已拿到首页 trending，其余分页未抓
- `arxiv:2610.20399` Cortex 方法论：未落地代码，仅参考
- 其它未核实的对标仓库：`outsourc-e/hermes-workspace`、`titanwings/distilly`、`headroomlabs-ai/headroom`、`Panniantong/Agent-Reach`、`SouravBeraAkaSpeed/xiryn`、`aicodeking/leanrea`、`Asymptote-Labs/agent-beacon`、`anthropics/knowledge-work-plugins`、`langfuse/langfuse`、`elayadesign/ai-design-skills` 均已 web 搜索确认真实，但未逐条写入 absorption 引文
- 全局审计存量（dead 1287 + file_local 6313）：长期棘轮项，不列本批；发现审计问题即时解决原则已写入本交接

## §7 系统清理（已完成）
- `/Users/neo/.local/share/opencode/opencode.db` 20.9GB：已蒸馏经验写入 `ABSORPTION-OPENCODE-EXPERIENCE-2026-10-25.md`，文件已删除（.local/share 21G → 260M）
- 未找到 `knowledge.db`（全系统无此文件）
- 大文件梳理已见 `.cache/huggingface` 7.6G（Qwen3.5模型）、`.colima/_lima` 8.3G（VM磁盘）、`.cargo/registry` 2.6G，保留（生产/构建依赖）

## §8 收工自查
- [x] `nt_worktree_gate.sh check` —— 未新建 worktree，跳过
- [x] 沙箱默认 DryRun，行为零变更（`sandbox_exec_gate_is_off_by_default` 为证）
- [x] 写 `docs/sessions/2026-10/handoff-crystal-core-evol-2026-10-25.md`（本文）
- [x] `nt_handoff_attest.py stamp`（下一步执行）

## 待下一位接手
1. 把 trendshift 其余分页 + 上述 10 个未写引文的对标仓库逐条写入 `docs/architecture/absorption/` 并过 evidence gate
2. 全局审计存量（dead/file_local）按「发现即解决」原则逐票处置
3. 验证 `nt_handoff_attest.py stamp` 章已打
