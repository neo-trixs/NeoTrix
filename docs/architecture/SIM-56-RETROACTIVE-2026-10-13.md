# SIM-56：plugins/ 物理迁移 + MAS P0/P1（GO，回溯补记）

> ⚠️ 本 SIM 是**回溯补记**：该工作按 NTS-G01 应先 SIM 后动手，实际已执行。
> 记此不是让流程看起来合规，而是让偏离**可见可查**。


## §56 SIM-56：plugins/ 物理迁移 + MAS P0/P1（GO，**回溯补记**）

> ⚠️ **本 SIM 是回溯补记，不是事前模拟** —— 该工作（跨层目录迁移 + 新增门
> `check-privilege.sh` + MAS 治理面）按 NTS-G01 应先 SIM 后动手，实际已执行。
> 记此**不是**为了让流程看起来合规，而是为了让偏离**可见可查**：
> 本记录列出「本该由 SIM 决定的问题」与「事后证据是否支撑当时的决定」。
> 若事后证据推翻任一决定，按 NTS-G03 tripwire 回滚。

SIM-ID:    SIM-56（回溯补记；登记表唯一）
任务:      plugins/ 物理迁移（skills+scripts 统一）+ MAS 陷阱 06/05 P0-P1 治理面
认领/时间盒: Codex 单会话 · 超时（>4h）——已违反 NTS-G02「任务级 ≤4h」，记为缺口 G-56-3
探针:      `git mv -n` dry-run（skills/ 判 fatal：91 未暂存删除）· `git grep -n '"skills/\|"plugins/scripts/'`
          12 轮扫尾 · `ps aux | grep cargo`（他窗 live 构建中）· `find -mmin -10`（归属查）
          · `cargo test -p neotrix --lib nt_plugin/execution_trace` · `bash check-privilege.sh --selftest`
证据:      389 rename 暂存 + 0 改写 = 断树（实测门报 C1「登记表缺失」）·
          ROOT dirname 少一层致误报（plugins/ 多一层）· `os.walk("skills")` 硬编码致 C5 实测 0 ·
          BSD awk 不支持 `\s` ⇒ 门自身判据失效两处 ·
          `analyze_complexity` 本就返 0.0–1.0，我误除 100 ⇒ 复杂题 score=0.003 级联永不升级 ·
          `TaskType` 无 Simple/Complex（真实变体 Chat/Coding/Math/…）· `LatencyTolerance` 无 Balanced（有 Medium）
缺口:      G-56-1 未事前 SIM（NTS-G01 偏离，事实入账）
            G-56-2 无「迁移原子性」门：389R 暂存 + 0 改写的断树态可再次发生
            G-56-3 单会话超 4h（NTS-G02 偏离）
            G-56-4 MAS 治理面（hop_budget/grounding_gaps/cascade_tier/critical_path）无生产调用点
外部方案:  先搜后造。目录迁移路径 ⇒ 已有 runbook（PLUGIN-MIGRATION-RUNBOOK §1–§4，照它执行）；
            MAS 机制 ⇒ 外部清单为**模式描述**（非可抄代码），本仓以既有 trait/注册表为宿主增量实现
            （不新建第二套注册表 = 指针守恒）；否决方案：新建 `mas/` 独立 crate（与既有 30 插件注册表重复）
落点:      `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_plugin.rs`（hop_walk/grounding_gaps/source_refs）
          · `seal_core/core/execution_trace.rs`（trace_id/critical_path）
          · `crates/neotrix-gateway/src/model_router.rs`（difficulty_score/cascade_tier）
          · `l5_cognition/consciousness_core/nt_progressive_event.rs`（渐进式事件契约）
          · `shield_core/guardrails.rs`（sensitive_tools）· `social_access/nt_payload_guard.rs`（sandbox_block）
          · `plugins/scripts/check-privilege.sh`（新门 + selftest 三类判红）
蓝图回写:  NT-STD v1.0.9（G09–G12）+ v1.0.10（G13/G14）patch；AGENTS.md 未改（本批不动正典索引）
放行判定:  GO-WITH-MITIGATION —— 条件：(a) MAS 治理面为**机制就绪未接线**，接线需各自门验证
          （否则又是「建成未用却看着健康」）；(b) 断树态须由新门/元门发现，不得进主干
tripwire: | 缺口 | 信号 | Owner | 日期 |
         |---|---|---|---|
         | G-56-1 | 下批跨层任务仍无 SIM 记录 | 待定 | 2026-10-13 |
         | G-56-2 | 出现「rename 暂存但门报路径缺失」的提交 | 待定 | 2026-10-13 |
         | G-56-3 | 单会话跨度 > 4h 的提交批次 | 待定 | 2026-10-13 |
         | G-56-4 | `nt_plugins audit` 报 hop_walk/grounding_gaps 无调用方 | 待定 | 2026-10-13 |
