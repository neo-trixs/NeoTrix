# 后续任务 + 实施方案评测 — 晶体熔炼回路（2026-10-14）

> 承接：`251d57b5f`（熔炼内核+bin）· `2ad66cd99`（回流+漫游）·
> `docs/sessions/2026-10/handoff-2026-10-14-crystal-smelter.md` §5 · TODO.md 末节同名清单。
> 规则沿用 `FOLLOWUP-TASKS-2026-10-09.md`：每条给验证命令；未实测标未测并写明代价。

---

## 第一部分 · 后续任务清单（提交件）

| ID | 任务 | 验收判据（可重跑命令） | 状态 |
|---|---|---|---|
| **F1** | 真机冒烟 `nt-crystal-smelter --batch 2 --cycles 1` | 隔离 HOME 跑通；退出码 0/2 语义对；`[轮1]` 行含回流/漫游字段；`crystal.json` Episode+2（`jq '.experience.episodes \| length'` 前后差） | ✅ 2026-10-14 本窗做完：隔离 HOME（自备 2 行料）`[轮1] 拉取2 处理2(回流0) 收敛2 …回流+4/待4`，exit 0，落盘 OK，Episode 2（`jq` 实测），patterns +0（单答案证据不足，蒸馏纪律如实跳过，非缺陷） |
| **F2** | `check-feature-gates.sh --quick` | `bash plugins/scripts/check-feature-gates.sh --quick` rc=0（改了 `mod.rs`/`Cargo.toml`，触发提交前必跑） | 🟡 本窗跑完 EXIT=1：本窗相关门全绿（desktop/ios-bridge/onnx/sandbox/simd-vsa）；红的 2 个皆他窗——`gateway-http`（`neobot.rs:1766` 反向依赖 `neotrix`，289a969ba 已提交的方向错）＋`wecom-channel`（`nt_agent.rs` 未提交编辑中间态 `unexpected }`），均未碰 |
| **F3** | 外网真机漫游接线（crawl 队列表单已预留） | 新增行经 `NtFileFetch` 被 smelter 消费 → patterns 增量；复用既有 SSRF guard，不自造取数器 | 🟡 代码落地（`nt-crystal-crawl` bin 7/7 单测，见下）；生产者真网抓取**环境阻塞**：沙箱 DNS 全污染（`example.com/github.com/raw.*` 全部解析到 198.18.x fake 段），guard 正确拒收（`private/reserved rejected`，fail-closed 证据）。消费侧已由 F1 冒烟走通同一 `NtFileFetch` 路径。来日重跑：`nt-crystal-crawl https://<公网>/ --domain D` |

前置事实（2026-10-14 实测，可复跑）：`opencode models` 表内 `mimo-v2.6-flash-free`
仍活 ⇒ bin 兜底常量无漂移；`~/.neotrix/crawl_queue.jsonl` 等四源**全不存在**
⇒ F1 必须自备料（隔离 HOME + 2 行 fixture，零生产污染，见 F1-评测）。

---

## 第二部分 · 实施方案评测

### F1-评测：冒烟怎么做（推荐：隔离 HOME + 小批 + 短超时）

1. `cargo build -p neotrix --bin nt-crystal-smelter`（cargo 空闲时；`--bin` 非全量，
   但仍先 `ps` 确认无他窗 `--all-targets`）。
2. `mkdir -p /tmp/nt-smoke-home/.neotrix` + 写入 2 行 crawl fixture
   （`{url,title,content,domain}`，沿用 `NtHfBridge::to_crawl_queue_lines` 形状，
   与 `IngestionEngine::ingest_crawl_queue` 同一契约）。
3. `HOME=/tmp/nt-smoke-home ./target/debug/nt-crystal-smelter --batch 2 --cycles 1 --max-rounds 2 --timeout-secs 120 --interval-secs 1`。
4. 断言：`[轮1]` 行 `处理2`；`…/crystal.json` 落盘成功行；Episode 数 +2；
   用完删 `/tmp/nt-smoke-home`（生成物，不进仓）。
- 风险：单 goal 至多 5 子任务 × 120s 超时 ⇒ 最坏 ~20min。缓释：`--max-rounds 2`
  已是下限；超时 kill 由 `NtModelCliAsk` 保证（`capture_model_command` 可区分超时/失败）。
- 代价：约一次 `--bin` 构建 + 一次 LLM 等待。**不要**在真 `HOME` 跑首轮
  （`persist` 是 id-merge 不丢数，但会把冒烟 Episode 写进生产晶体）。

### F2-评测：门什么时候跑

- 本窗改了 feature 门控三件套中的两件（`mod.rs` 的 `mod` 声明 + `Cargo.toml`
  `[[bin]]`），`--quick`（`--lib --tests`）是提交前必选项，不是可选项。
- 做法：cargo 空闲窗口一次跑完；若红，先看报错文件名是否属他窗 WIP
  （属则只报不碰，并发公约），再看是否为本窗 4 文件。
- 代价：6 次内部 check，约数分钟。⛔ 禁与他窗全量构建并行（16G 机 swap 教训）。

### F3-评测：外网漫游三种走法（推荐 B）

| 走法 | 内容 | 判定 |
|---|---|---|
| A · bin 内直调 web 工具 | `NtFileFetch` 里加 `web_search/web_fetch`（serve 侧已有实现） | ❌ 拒绝：bin 变重、SSRF/配额/重试全部重造；`NtHfBridge` 已证明正确姿势是**落 crawl 队列**（`fetch_rows` 走 `nt_http` 享 SSRF guard + 重试） |
| **B · 独立抓取进程写 crawl 队列** | 新抓取只做一件事：产 `{url,title,content,domain}` 行 append 到 `crawl_queue.jsonl`；消费侧（`NtFileFetch` + `IngestionEngine`）**零改动** | ✅ 采纳：队列表单就是契约（HF 桥先例）；smelter 内存去重已防重放；他窗队尾追加不受影响（ack 不删源） |
| C · 扩展 HF 桥 | 把通用 web 抓取塞进 `nt_hf_bridge` | ❌ 拒绝：桥的口径是 datasets-server 行协议，塞通用抓取是跨域错位 |

- 前置（硬）：树收敛。理由：`crawl_queue` 是多窗共享队列表单，现在写抓取器会与
  他窗的 HF/吸收写入交织，验收信号（patterns 增量归因）说不清。
- 验收：队列新增 N 行 → smelter 一轮 `fetched=N` → patterns 增量 ≥0 且 Episode
  可审计到源 url；配额/频率上限写进抓取器配置（本窗不定值，留给实施窗）。
- 代价：1 个小 bin 或脚本 + 落盘契约测试。不动内核（`NtExternalFetch` 已是稳定 trait）。

### 顺序与依赖

`F1 → F2 → F3`。F1 验证二进制真能跑（不然 F3 的消费侧无意义）；F2 是门禁债，
与 F1 同要空闲窗口，可连做；F3 等树收敛 + F1 证据。**三者都不堵主干**（内核
`NtRoamGuide` 的无限制语义已覆盖"无料可跑"，外网只是把料做大）。

---

## 收工检查（本窗）

- [x] 清单与评测同 doc 提交（本文），TODO 末节清单保持一致（两处互相指认）
- [x] F1/F2/F3 本窗已执行完毕（见上表状态列；F1 绿、F2 本窗绿、F3 代码绿＋真网环境阻塞）

---

## 第三部分 · 第二批后续任务（2026-10-14 晚间提交件）

> 本批是上一批执行后新冒出来的收尾项（非复述）。每条带验收命令；评测在 §第四部分。

| ID | 任务 | 验收判据 | 状态 |
|---|---|---|---|
| **G1** | `SKILL.md` 仿痕核对 2 行代交 | `git log --all --oneline -- plugins/skills/design/ui-direction/SKILL.md` 非空 **且** 内容含"仿痕核对"（他窗入库自然带走） | ⛔ 等待中（文件属他窗未入库，本窗不代交；若遭 `git clean` 丢失，用本窗 tells.md＋台账行文重建，内容有备份） |
| **G2** | F3 生产者真网重跑 | `nt-crystal-crawl https://<公网>/ --domain D` CRAWL_EXIT=0 且队列行数增加 | ⛔ 环境阻塞（沙箱 DNS 全污染，见第一部分 F3 行；换有公网的机器或等沙箱放行） |
| **G3** | 他窗 2 红门转绿确认（gateway-http/wecom-channel） | 下次 `check-feature-gates.sh --quick` 全绿 | 🟡 半闭环（2026-10-14 复验：`wecom-channel` 业主已修好，`cargo check` 绿；`gateway-http` 仍红——`neobot.rs` OTel 反向依赖无新提交，仍归业主，不碰） |
| **G4** | 本窗交接件入库 | `docs/sessions/2026-10/handoff-2026-10-14-absorb-smoke.md` 已提交 | ⏳ 随本批同交 |

## 第四部分 · 第二批实施方案评测

### G1-评测：三种走法（推荐：等待＋备份现成）

| 走法 | 判定 |
|---|---|
| A · 本窗代交（`--only` 提交整文件） | ❌ 拒绝：把他窗 104 行卷入本窗提交，归属污染（2026-10-12 两起事故同类） |
| B · index 拆分（`add -N`＋`add -p` 取 2 行） | ❌ 拒绝：共享 index 下暂存与提交不原子，钩子挡不住竞态，为 2 行正文冒额外风险不值 |
| **C · 等待＋备份现成** | ✅ 采纳：文件在工作树即已生效（评审流程今日读到）；其窗入库时 `log -S "仿痕核对"` 自查归属；若丢失，tells.md＋台账落账段原文重建（2 行内容本窗有备份，零信息损失） |

- 验收命令已在 G1 行；复查周期：下次动 `plugins/skills/design/` 前顺手查一次即可（低频）。
- 代价：零。风险：其窗改写步骤 4 导致行文冲突——届时以其窗版本为准重贴（2 行小事）。

### G2-评测：两种走法（推荐：换干净网络重跑，不改代码）

| 走法 | 判定 |
|---|---|
| A · 改代码绕 guard（加白名单/关校验） | ❌ 拒绝：guard 是安全门，绕它等于为冒烟拆门；且污染的是沙箱 DNS，不是代码 bug |
| **B · 原样重跑** | ✅ 采纳：命令已就绪（第一部分 F3 行），单元 7/7＋消费侧冒烟已覆盖除真网外全部链路；沙箱外 Watershed：任意有公网机器 |

- 代价：一次抓取（秒级）＋复核队列行。⛔ 不要在沙箱里反复重试不同域名（全走同一污染 DNS，结论不变）。

### G3-评测：只复查不修

- gateway-http 的 OTel 反向依赖是**架构方向**问题（`core → neobot` 铁律），修法要么
  neobot 侧去 core 化、要么能力宿主改晶体侧——都是他窗（N 系）业主的决策，本窗
  修哪边都算跨域动刀。wecom 更是逐字编辑中间态。
- 做法：下次跑 `--quick` 时看这两格是否转绿，转绿即闭环；不转且超过两个工作日，
  在 TODO 末节点名（不认领）。
- 代价：零（复查是顺带动作）。

### G4-评测：交接件与本批同交

- 内容：本轮四件事（taste 熔炼＋F1/F2/F3）＋ G1–G3 去向；模板 §8 必填。
- 与本批同一 `commit --only`（两个新文件，无他人 hunk，见下 §收工检查）。

---

## 收工检查（第二批，本窗）

- [x] G1–G4 成文（本 §）＋ G4 交接件同交
- [ ] G1/G2/G3 转闭环（接手者按第四部分执行；G1 低频复查、G2 等网、G3 顺带看）
