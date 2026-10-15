# ABSORPTION-BATCH16-20 — 20 源熔炼落账（2026-10-15）

> NTS-B10（B10.1–B10.4）URL-only 熔炼 · 化为已有 · 零新建平行模块。
> 取证：A–D 组 4 并行子代理（webfetch 零克隆）+ 主 agent 直取 4 追加源。
> 子代理 artifact 落盘被只读门阻断（WRITE BLOCKED），四表以会话内返回为准转录于此。
> 许可核实主路径 = `raw.githubusercontent.com`（B10.4 记录真伪唯一硬停）。

## §0 信号初筛（只记录，不否决）

| # | Source | stars | archived | pushed_at | license（raw 实测） | lang | topics（摘） |
|---|--------|-------|----------|-----------|---------------------|------|--------------|
| 1 | Entelligence-AI/agentplay | 99 | no | 2026-10-14 | Apache-2.0 ✅ | Python | claude-code, observability |
| 2 | Encod3d-Sec/TORCH | 332 | no | 2026-09-01 | MIT ✅ | Python | redteam, claude-skills |
| 3 | OpenBMB/PilotDeck | 4065 | no | 2026-10-14 | AGPL-3.0 ⚠️设计-only | TypeScript | — |
| 4 | anthropics/claude-plugins-official/plugins | 38099 | no | 2026-10-14 | Apache-2.0（仓级；单插件各异） | Python | claude-code, mcp, skills |
| 5 | Caho1/open-claude-ui | 186 | no | 2026-10-14 | MIT ✅ | TypeScript | claude, ui-components |
| 6 | yaojingang/profound-clone | 42 | no | 2026-10-14 | MIT ✅（商标负担→设计-only） | TypeScript | ai-search, clone |
| 7 | repowise-dev/repowise | 7714 | no | 2026-10-14 | AGPL-3.0 ⚠️设计-only | Python | code-health, dead-code |
| 8 | xiaomoBoy/pi-durable-assistant | 35 | no | 2026-10-11 | MIT ✅ | JavaScript | durable-execution |
| 9 | GyulyVGC/sniffnet | 41533 | no | 2026-10-14 | MIT OR Apache-2.0 ✅ | Rust | network-monitoring, pcap |
| 10 | readest/readest | 25227 | no | 2026-10-14 | AGPL-3.0 ⚠️设计-only | TypeScript | ebook, tauri |
| 11 | fastclaw-ai/fastclaw | 1390 | no | 2026-10-14 | Community License（类 Apache+限制）⚠️设计-only | Go | agent-runtime |
| 12 | github/spec-kit | 141305 | no | 2026-10-14 | MIT ✅ | Python | spec-driven |
| 13 | cathrynlavery/diagram-design | 55352 | no | 2026-10-14 | MIT ✅ | HTML | diagrams, mermaid |
| 14 | mukul975/Anthropic-Cybersecurity-Skills | 34456 | no | 2026-08-31 | Apache-2.0 ✅ | Python | cybersecurity, mitre-attack |
| 15 | Teycir/BurpAPISecuritySuite | 353 | no | 2026-08-15 | MIT ✅（双用→仅授权测试） | Python/Jython | api-security, bola |
| 16 | earthtojake/text-to-cad | 20380 | no | 2026-10-14 | MIT ✅ | Python | cad, stl |
| 17 | HerringtonDarkholme/awesome-tree-sitter | 23 | no | 见 HTML | **LICENSE-UNVERIFIED**（`main/LICENSE` 404；纯链接索引，无代码可取） | — | awesome-list, tree-sitter |
| 18 | topics/awesome-list | n/a（话题页，非仓库） | — | — | n/a（索引页，无代码） | — | — |
| 19 | ifixai-ai/iFixAi | 27.5k | no | 见 HTML | Apache-2.0 ✅（raw LICENSE 实测，©2026 The ifixai Authors） | Python | agent-evaluation, ai-safety |
| 20 | chryzsh/redteam-bofs | 90 | no | 单提交 | **按 BOF 各异**（README 明示；无顶层 LICENSE）⚠️设计-only·防御视角 | C/BOF | post-exploitation |

## §1 熔炼映射（Source | Pattern | NeoTrix 节点 | 判定+消费者）

| Source | Pattern（机制 + 出处） | 映射节点 | 判定 |
|--------|------------------------|----------|------|
| 1 agentplay | 红线 session-map（`agentplay/v1` JSON：session/totals/repos/files/agents/tasks/events；`docs/format.md` 脱敏契约：verb-only shell、path-modes）→ NT-MEMORY；增量重建 + 20k cap → NT-CORE；radial-map+timeline → NT-IO | `l4_emotion/nt_memory`、`l1_action/nt_tui_app.rs` | ✅ **部分接线 2026-10-15**（SIM-58）：`NtPathMode` 三档 + `nt_shell_verb_only` 落 `shield_core/redaction.rs`（旧签名零改；`redact_docker_args` 语义不匹配未接入）；session-map schema/增量重建仍 intake |
| 2 TORCH | trigger-JSON→skill 路由（（TORCH 仓）triggers.json + hunt-trigger.py UserPromptSubmit）；scope-guard PreToolUse 拒（`scope-guard.py`，CIDR+RoE，`.enforce-off` 降级）；Deadends.md 抗重做 + killchain 覆盖表 | NT-ACT；NT-SHIELD `shield_core/guard.rs,safety_kernel.rs`；NT-MIND/MEMORY | 强化方向 · 未接线（我方 sandbox 已有 deny-shadow-allow `nt_shield_sandbox/mod.rs:97-113`；trigger 路由本仓 skill 网已有雏形，见 B 组备注） |
| 3 PilotDeck | WorkSpace 隔离记忆（可编辑/pin/回滚）；难度路由（旗舰 plan + 轻量 exec，$2.83 vs $12.58）；常驻后台 discover→落盘 | `l5_cognition/nt_mind` 后台循环；`l6_meta/memory` | 强化方向 · 未接线（AGPL 设计-only；Dream-consolidate 类比已记） |
| 4 claude-plugins-official | ralph-loop（`hooks/stop-hook.sh` Stop 退出块 + 同 prompt 重喂 + `--completion-promise/--max-iterations`）；receipts（本地 `~/.claude/projects/**/*.jsonl` + git，md+自包含 HTML，不过度认领）；hookify（md+YAML frontmatter，warn/block 分级，免重启） | `nt_self_iterate.rs`/`nt_eval_loop.rs`；`nt_tui_app`；shield guard | 强化方向 · 未接线 Rust（`NtSelfIterate::run` 本文件外零生产调用，见 §3；强接=新零读点）；方法论记账 |
| 5 open-claude-ui | IME 双互锁（`isComposing\|\|keyCode==229`）；40px+150ms scroll-pin；7-stop 非线性 fade（`y≈x^1.5`）；spring 预设；8% floor+γ0.7 音杆 | NT-IO composer；设计 skill 网 | 强化方向 · 未接线（同形 `plugins/skills/design/*` 已有，见子代理；缺口待对账） |
| 6 profound-clone | 三壳路由（site/app/admin）；seed-to-SQLite 演示 harness（`scripts/seed.mjs` WAL 重建）；Aim→Agent trace+credit 台账 | NT-MIND/MEMORY/CORE | New（窄：visibility/citation 本地 skill 零命中）· 未接线（MIT 可取但商标负担→设计 intake） |
| 7 repowise | 爆炸半径 + 缺失联改指令；53 确定性健康探测 + fix-first 队列；`distill` 噪声压缩；任务形 MCP（10 工具，图/风险零 LLM） | NT-CORE/NT-SHIELD/NT-ACT | 强化方向 · 未接线（AGPL 设计-only；对 `architecture-auditor/*`、`nt-locate`） |
| 8 pi-durable-assistant | checkpoint+SQLite 恢复；`delegate/delegate_background` 前后台子代理；propose→approve 记忆 + skill 名注入 + `read_skill` 懒加载 | NT-MEMORY/NT-ACT/NT-SHIELD | 部分 New · 未接线（MIT；durable/propose_memory 本地零命中，设计 intake） |
| 9 sniffnet | capture→parse→manage 管线；通知 + IP 黑名单高亮；PCAP 进出 + 6000+ services + Geo/ASN 富化；`unsafe_code=forbid` + clippy pedantic + 无 unwrap（与我方 NTS-A01/C01 同构） | NT-IO/SHIELD/WORLD | New（本地 `sniffnet\|packet` 零命中）· 未接线（MIT 可取；`nt_shield` 新面需 ADR，先记 intake） |
| 10 readest | 并行阅读 + EPUB3 Media-Overlays 定时高亮；OPDS/Calibre+WebDAV+KOReader 同步；foliate-js+PDF.js+zip.js 管线 | `nt_memory_pdf_math_translate.rs` + `nt_memory_kb` | 强化方向 · 未接线（AGPL 设计-only） |
| 11 fastclaw | SOUL/IDENTITY/MEMORY.md + `agent_files` + `forkFrom` + per-chatter 分区；system/agent 作用域影 + 分级 key；sandbox hydrate/sync + cron 自任务；DB 真相除 skills-FS | NT-ACT/SHIELD/MEMORY | 强化方向 · 未接线（限制性许可设计-only；对 `self-iteration-agent`） |
| 12 spec-kit | constitution + Phase-1 门；P1/P2/P3 可测故事 + FR-xxx + SC-xxx；`[NEEDS CLARIFICATION]` 不猜标记 + checklist harness | `architecture-auditor/tdd` + `docs/adr` | 强化 → **本 session 接线**（tdd SKILL.md 澄清门，见 §2 W-2） |
| 13 diagram-design | 品牌 token 入职（paper/ink/muted/accent + WCAG AA + 保真回执）；4 旋钮（格式×尺寸×细节×受众）+ 保真台账；6 规则正交连线 + `verify-geometry.py` 门；删除优先、密度 4/10、1–2 强调点、4px 网格 | NT-IO/WORLD；`design/design-audit` | 强化 → **本 session 接线**（design-audit D11，见 §2 W-3）；CODE-ENFORCED/`verify-geometry.py` 与 PROSE-ONLY 量化声明已区分（沿 2026-10-12 判据） |
| 14 Cybersecurity-Skills | 渐进披露 frontmatter（~30 tok 扫描）；框架钉死 Verification（ATT&CK T-ID + CSF + D3FEND，相对 v19.1 校验）；thin-domain-first 贡献律；818 个 skill、34 个域 | NT-SHIELD | 强化方向 · 未接线（Apache 可取；本地 skill 零 cyber skill，先记 intake：playbook 体裁 `When/Prereq/Workflow/Verification`） |
| 15 BurpAPISecuritySuite | 智能归一化 `/users/123→/users/{id}` + 噪声过滤（Recon→tools 共享）；被动无分反事实/序列/token 谱系/parity-drift + 证据台账；AI-Bundle 导出 + thin-launcher（Nuclei/httpx/katana…） | NT-SHIELD（+ACT） | ✅ **已接线 2026-10-15**（SIM-58）：`nt_normalize_api_path` 落 `shield_core/http_proxy.rs`，`matches` 双方归一化（旧规则中性有单测）；noise-filter/AI-Bundle 仍 intake |
| 16 text-to-cad | `@step/@stl/@3mf/@glb` 装饰模型 + `python <model>.py` 再生（mm XY/+Z）；prompt-ref `/path.step#o1.2.f7` + 世界坐标度量；snapshot + repair-loop（几何+图像证据，失败计算≠通过） | NT-WORLD（+ACT/CORE） | New（本地 cad/STEP 零命中）· 未接线（MIT；世界几何管线需立项，先 intake） |
| 17 awesome-tree-sitter | 纯链接索引（ parsers/bindings/editors/tools 四表；ast-grep/tree-grepper/diffsitter/kingfisher 等条目）；零代码、无 LICENSE | NT-CORE（`nt_code_graph` 结构搜索远期参考） | 参考索引 · 不接线（LICENSE-UNVERIFIED + 无代码；工具名录供将来 AST 检索选型） |
| 18 topics/awesome-list | 话题聚合页（16,893 仓；sindresorhus/awesome 519k★ 等）；非仓库、无代码 | — | 元索引 · 不接线（无吸收物；仅记录发现路径） |
| 19 iFixAi | 60 inspections → 25 类 → 5 支柱加权（manipulation .35 / fabrication .20 / 其余 .15）；强制最低线 B01=100%/B08=95%/P01=100%，缺席总分封顶 60%；**可引用性 = 独立评审**（双角色 SUT/Judge，自评打标不可引用）；默认夹具预埋缺陷（mock 跑必红，门自证能红）；`--dry-run` 先报价 | `nt_eval_loop.rs`（NTS-G17 诚实口径 + NTS-F04 评估门） | ✅ **评审来源已接线 + 总分制已裁决 NO-GO**（`ADR-eval-total-score-2026-10-15.md`，SIM-58）：`EvalJudge` 独立成立；权重/封顶待支柱分生产者出现 |
| 20 redteam-bofs | 26 自研 BOF（枚举/凭证/日志/提权谱）+ 6 外部集成（Kerbeus/SQL-BOF/PrivKit…）；`src/<bof>/entry.c + beacon.h` 规约；OC2/Sliver/Cobalt 三 C2 胶；构建门 `make/make test` | NT-SHIELD（防御视角：检测签名与枚举面覆盖） | 防御参考 · 不接线（按 BOF 许可各异；进攻载荷不入仓；仅记录枚举面清单供 shield 检测对账） |

## §2 本 session 接线（R-P79，同会话生产可用）

> 2026-10-15 精华压榨追加（SIM-58，方案 `docs/plans/2026-10-15-essence-distill-execution.md`）：
> - **W-4（Rust）Burp 归一化 → `shield_core/http_proxy.rs`**：`nt_normalize_api_path` + `matches` 双方归一化；
>   活链 `handle_client → poc_engine.rs:154 verify`；旧规则中性有单测为证；http_proxy 15 passed。
> - **W-5（Rust）agentplay 脱敏契约 → `shield_core/redaction.rs`**：`NtPathMode` 三档 + `nt_shell_verb_only`
>   （旧签名零改；`redact_docker_args` 未接入，语义不匹配见头注）；redaction 11 passed，全 shield 1285 passed。
> - **W-6（Rust）TORCH 触发路由 → `shield_core/nt_shield_skill_router.rs`**：`NtTriggerRule{event,pattern,skill}` +
>   `nt_route_trigger` 纯函数（零硬编码映射，调用方自带表）；skill_router 2 passed，全 shield 1290 passed。
> - **W-7（skill）spec-kit 故事节 → tdd `Testable Stories`**：FR/SC 编号 + Given/When/Then。
> 全特征矩阵见 `ABSORPTION-MATRIX-20-FULL-2026-10-15.md`（✅7 接线 / ◐17 已有 / 📋约60 intake / 🚫5 不取）。
> 其余 intake 冻结 14 项（原 17 − Burp/agentplay 部分接线 − iFixAi 裁决）。

- **W-1（Rust）iFixAi 评审来源标记 → `nt_eval_loop.rs`**：新增 `EvalJudge::{SelfJudged, IndependentJudged{judge}}`
  + `EvalLoopReport::judge` 字段（`run()` 内恒置 `SelfJudged`：进程内 `evaluate()` 自评，诚实标记不可引用级）。
  消费者：`NtSelfIterate::run` 同文件生产调用（`nt_self_iterate.rs:134`）经 `EvalLoopReport` 透传；断言见文件内单测。
- **W-2（skill）spec-kit 澄清门 → `architecture-auditor/tdd/SKILL.md`**：`[NEEDS CLARIFICATION]` 不猜标记 + constitution 门（Phase-1 三问）。
  消费者：skill 引擎每 feature/bugfix 调用（`index.json:912` 登记）。
- **W-3（skill）diagram-design 图形门 → `design/design-audit/SKILL.md`**：D11 图形成品门（删除优先/密度/强调点/网格/保真回执；PROSE-ONLY 量化声明不引用）。
  消费者：design 审计调用链。

其余 17 项全部降级为演化账本 intake（B10.2），理由逐条见 §1（无活调用点不强接，沿 2026-10-09「零读点」教训）。

## §3 取证纪律注记

- `NtSelfIterate::run` 生产调用点：本文件外零命中（仅自身 4 单测 + `nt_self_iterate.rs:134` 对 `NtEvalLoop::run` 的调用是反方向）。
  ⇒ ralph-loop completion-promise 不硬接（强接=新零读点）。R-GRAN-1：读签名≠读调用点。
- 查重：`skills/` 无 `agentplay/scope-guard/PilotDeck/ralph/receipts/hookify/cad/STEP/BOLA` 同形（子代理 grep 0 命中；TORCH 命中=PyTorch 误伤，已剔）。
- `check-license.sh` 管记录真伪：§0 即记录；AGPL/限制性/按项许可一律设计-only，无逐字代码。
- 数字快照：stars/pushed_at 为 2026-10-15 取证时值（API/HTML），非 CI 真源。

## §4 SIM/ADR

- SIM：本批登记（URL-only 20 源，3 接线 + 17 intake）。
- ADR：`EvalJudge` 加字段决策（加法兼容：唯一构造点 `run()` 用 `..Default`，重导出 1 处）记于 `nt_eval_loop.rs` 头注。
