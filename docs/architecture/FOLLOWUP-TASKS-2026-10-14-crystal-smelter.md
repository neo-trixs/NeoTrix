# 后续任务 + 实施方案评测 — 晶体熔炼回路（2026-10-14）

> 承接：`251d57b5f`（熔炼内核+bin）· `2ad66cd99`（回流+漫游）·
> `sessions/handoff-2026-10-14-crystal-smelter.md` §5 · TODO.md 末节同名清单。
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
