---
name: web-intel-harvest
description: 抓外部情报（GitHub 同域检索 / crates.io 可安装性普查 / arXiv 文献）并落进既有摄入管线；当需要「查还有哪些实现」「这个 crate 到底装不装得上」「这个仓能不能引码」时使用
when_to_use: 需要外部工程情报（同域仓、依赖可安装性、许可裁决、学术侧既有刻画），或每日情报例行需要落盘时
tools:
  - ../../../scripts/ops/nt_web_intel_harvest.py
# 只走公开元数据面（GitHub / crates.io / arXiv API）⇒ 零登录、零 cookie、零 PoW。
# ⛔ 不要用它抓需要登录态的页面 —— 那属「采集面」，低频人工，见
#    docs/plans/2026-10-28-web-ai-autonomy.md §2 三面分离。
---

# Web Intel Harvest — 给既有摄入管线喂外部情报

## Purpose

把「上网查」这件事变成**可复跑、可判据、会落进管线**的产出，而不是一次性对话记忆。

产出三条，每条都接一个既有消费方：

| 产出 | 落点 | 谁消费 |
|---|---|---|
| 情报台账 | `~/.neotrix/web_intel.jsonl` | 本线自身（幂等去重） |
| 摄入队列行 | `~/.neotrix/crawl_queue.jsonl` | `nt_crystal_smelter` / `nt-train-export --ingest` |
| 每日情报落盘 | `~/.neotrix/daily-intel/daily-intel-YYYY-MM-DD.json` | `handlers_daily_intel.rs`（判「今日已摄入」，否则记 NT-WORLD 感知盲区） |

## Trigger Words

- GitHub 检索 / 同域仓检索 / web2api 同域实现
- crates.io 可安装性 / yanked 普查
- 许可双证 / 能不能引码
- arXiv 文献 / 学术侧既有刻画
- 自动化抓信息 / 情报采集 / 网页 AI 情报

## Workflow

### 1. 单面查询（最常用）

```bash
python3 plugins/scripts/ops/nt_web_intel_harvest.py --crates <name>
python3 plugins/scripts/ops/nt_web_intel_harvest.py --github "<query>" --max-pages 1
python3 plugins/scripts/ops/nt_web_intel_harvest.py --papers "<phrase>"
```

`--crates/--github/--papers` 是 **append** 语义 ⇒ 多个值要重复写旗标，
⛔ 不要写 `--crates a b`（第二个会被当成位置参数 ⇒ 用法错）。

### 2. 走完整管线（每日例行，launchd 用的就是这条）

```bash
python3 plugins/scripts/ops/nt_web_intel_harvest.py --all-topics \
  --queue ~/.neotrix/crawl_queue.jsonl \
  --out ~/.neotrix/web_intel.jsonl \
  --seen ~/.neotrix/web_intel_seen.json
```

不给 `--queue` 时**只写台账不碰队列**（保持「纯情报台账」语义）；
给了才桥接，且只推**本轮新增**（实测：台账 31 条新增 ⇒ 去重后入队 1 条）。

### 3. 自证（改本脚本后必跑）

```bash
python3 plugins/scripts/ops/nt_web_intel_harvest.py --selftest   # 12 态
```

## 四条判据（本 skill 存在的理由 —— 都是实测踩过的坑）

0. ⭐ **别让「永远不会变绿的指标」当门**：想量「情报有没有被下游消费」时，
   ⛔ 不要拿 `nodes.url` 匹配队列 URL —— 消费方 `nt_ingestion.rs:134` 写的是
   `remember("[url] title")`，URL 进**记忆正文**，从不写 `nodes.url`。
   实测：0/240 看着像「铁证没消费」，但拿**已确认消费过**的历史批次
   （`crawl_queue.jsonl.consumed-hfpipe`，2031 URL）跑同一条 SQL ⇒ **也是 0/2031**。
   ⇒ 任何「覆盖率/命中数」类判据上线前，必须先拿一个**已知为正**的样本跑同一条查询；
   跑不出正例的判据 = 天生红的门，只会让下一个 agent 去「修」本来正确的代码。
   量这条链请用 `python3 plugins/scripts/ops/nt_feedline_liveness.py`
   （主判据是确定性的「窗口饥饿」+「消费者是否存在」，覆盖率只作辅助且须先过对照探针）。


1. ⭐ **「装得上」≠「存在」**：crates.io 的摘要/下载量/`max_stable` 都可能正常而
   **全部版本被 yanked** ⇒ 一个都装不上。判据只认「存在非 yanked 版本」。
   实测样本：`rquest`（152 版全 yanked，`max_stable=null`，下载 32 万）。
2. ⭐ **许可不能只看 search API 的 license 字段**：匿名 API 会把「读不到 LICENSE」
   报成 `null`/`NOASSERTION`。必须**双证**：`/license` 端点 + `raw.githubusercontent.com`
   的 LICENSE 原文首行。不一致 ⇒ 保守判「只可读法，不可引码」（NTS-B10.4）。
3. ⭐ **文件名是契约的一部分**：每日情报必须写成 `daily-intel-YYYY-MM-DD.json`
   （与 Rust 消费方逐字一致）。写成裸日期 `YYYY-MM-DD.json` ⇒ 文件在、门看不见，
   每日照旧记感知盲区（2026-10-29 实测我自己就这么错过一次）。

## Exclusions / 何时别用

- ⛔ 抓需要登录态 / cookie / PoW 的页面 —— 属采集面，人工 + 浏览器，别塞进本自动线。
- ⛔ 判「同域不存在某实现」而分页**未走全**：脚本会报 `穷举=False`，此时不得下否定结论。
- ⛔ 并发多开或把 `--max-pages` 调大：匿名 GitHub API 60 req/h，且每仓多打 2 次许可请求。
- ⛔ 指望它做代码吸收：它只出情报台账，真正吸收走 `plugins/skills/external-absorption/`。

## Output Contract

一段 `[crate]` / `[github]` / `[papers]` 逐条结论 + `[bridge]` 入队条数 +
`[daily-intel]` 落盘路径；台账每行带 `license.quotability`（full_code / read_only / none）、
`verdict.installable` 与 `穷举` 标记；退出码 0 正常 / 1 有硬失败 / 2 用法错 / 3 自证未过。
