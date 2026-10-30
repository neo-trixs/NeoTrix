# trendshift 全榜熔炼 — 2026-10-19（70 榜）

> **输入**：用户指令「熔炼 trendshift 全部榜单」。**方法**：SSR 首屏抓取（零克隆、不逆向 Load more、
> 不走已被 CF 拦截的 `/api`）。
> **脚本**：`plugins/scripts/ops/nt_trendshift_feed.py`（含 `--selftest`：L2 解析夹具自测，
> 三种解析形态均配**反证夹具**，`selftest()` L224-240）。
> **证据**：crawl 原产物 `/tmp/ts_crawl/boards.json`；feed 日志 `/tmp/ts_feed_run2.log`、
> `/tmp/ts_feed_retry_{1,2}.log`、`/tmp/ts_retry_driver.log`（2026-10-19 实测，本章数字均可复跑）。
> **落账**：census JSON + repos.csv + trendshift-boards.csv + KB（**观测级**，smelted=false）。

---

## §1 范围与采样边界

- **70 榜** = **5 主榜**（`daily`/`weekly`/`monthly`/`yearly`/`github-trending-repositories`）
  + **65 `topics/*` 榜**（`boards.json` 键实核：mains 5 + topics 65 = 70）。
- **采样边界（声明）**：均为 **SSR 首屏窗口**——主榜 25 条/榜、topics 21 条/榜、
  gh-trending 25 条/榜；「Load more」为客户端行为，**未逆向**；`/api` 通道被 Cloudflare 拦截，**未使用**。
- 三种解析形态（脚本注释实核）:主 4 榜 JSON-LD `ItemList`；gh-trending 与 topics 各自形态；
  selftest 反证夹具保证「命中即真、误中即红」。

## §2 抓取与落账（全部实测）

| 产物 | 数字 | 证据（2026-10-19） |
|---|---|---|
| 抓取 | **70/70 榜 · 1486 行 · 1358 unique** | `boards.json` 复核（本日重算：70 键 / 1486 行 / 1358 unique） |
| census 存档 | 70 榜 · 1486 行 | `trendshift-census-2026-10-19.json`（含 `generated_at`/`source`/`method` 注记） |
| repos.csv | **+1246 行**（1358 unique − 112 已知登记） | `git diff --cached --numstat` = `1246 0` |
| boards.csv | **+1442 行**（1486 − 44 exact-triple 跳过） | numstat = `1442 0`；1486−1442=44 ✓ |
| KB（ns=trendshift） | **1486 条** fetched_at=2026-10-19 | sqlite 按日分组实核 |

- census 行标签：`census-2026-10-19 <board>#<rank>`；repos.csv 主榜标签沿用 `trendshift_<board>` 命名，
  KB 的 board 字段为无前缀（`daily` / `topics/<name>`）——**两存储命名约定不同，均原样保留**（不做归一化）。

## §3 feed 写入与重试史（记录真伪）

- **run2**：36 榜成功（**776 条**）；**34 榜被 Cloudflare 限流**（错误形态为
  `SSL: UNEXPECTED_EOF_WHILE_READING` 与 `Connection reset by peer`——**传输层**，非 403 响应）。
- **retry pass1**：34 榜重试 → **26 榜恢复（542 条）**；**pass2**：剩余 8 榜 → **全恢复（168 条）**。
- 对账：**776 + 542 + 168 = 1486** ✓（三条日志原文：`wrote 542 entries` / `wrote 168 entries`；
  driver 结论 `remaining failures: (none)`，`/tmp/ts_retry_driver.log`）。
- 教训：限流 ≠ 通道死——**重试即恢复**；与 mubeng/stealth_net 代理池议题同域（见
  `ABSORPTION-USER-BATCH-3-2026-10-19.md` §2 关联记录）。

## §4 KB 对账（1536 之谜，实证收口）

- ns=trendshift 共 **1536** 条 = **1486**（2026-10-19 全榜）+ **50**（2026-10-12 存留：
  daily 23 / weekly 19 / monthly 7 / yearly 1）。
- 机制：**upsert-only 无删除** ⇒ 滚动窗换血后旧键留存；daily 与 10-12 窗口仅重叠 2/25。
- 低位榜复核：`topics/media-downloader` = 17 与 census 一致 ⇒ **非截断，真实值**。
- 语义：全部条目 `smelted=false`、`confidence≤0.45`、
  `evidence_note="trending rank observation only — NOT reverse-engineered"` —— **观测非熔炼**
  （勿与 `rea_smelt`/absorb 混淆）。

## §5 边界声明

1. **窗口即快照**：跨日换血已实证（§4）；引用名次须带日期。
2. 星数/描述为抓取时点值，未复核（repos.csv 行的 stars 列对 census 段留空）。
3. **1246 新源未深熔炼**——本轮为普查登记；深熔炼按需从 census 拉取（本日 4 源用户批次即先例）。
4. KB 条目为 rank 观测（conf 上限 0.45），**不构成技术评价**，不作为吸收优先级信号。
5. **复跑**：离线 `python3 plugins/scripts/ops/nt_trendshift_feed.py --selftest`；在线全榜抓取走脚本常规模式
   （注意会被 CF 限流——按 §3 重试即可）。

## §6 产物清单

- `docs/architecture/absorption-sources/trendshift-census-2026-10-19.json`（70 榜快照 + method 注记）
- `docs/architecture/absorption-sources/repos.csv`（+1246 census 行）
- `docs/architecture/absorption-sources/trendshift-boards.csv`（+1442 行）
- `plugins/scripts/ops/nt_trendshift_feed.py`（全榜扩展 + selftest）
- KB：ns=trendshift 1536 条（观测级）
- 本档：`docs/architecture/absorption/ABSORPTION-TRENDSHIFT-ALLBOARDS-2026-10-19.md`


## 证据

- 落点：plugins/scripts/ops/nt_trendshift_feed.py:1
- 落点：docs/architecture/absorption-sources/trendshift-census-2026-10-19.json:1
- 落点：docs/architecture/absorption-sources/repos.csv:1
- 落点：docs/architecture/absorption-sources/trendshift-boards.csv:1
- 落点：docs/architecture/absorption/ABSORPTION-TRENDSHIFT-ALLBOARDS-2026-10-19.md:1
- 参考 https://github.com/neo-trixs/NeoTrix
