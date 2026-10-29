# 吸收记录 2026-10-29：pagesift 的「残缺必须显式声明」

**源**：`YOLOW92/pagesift`（Rust 单二进制抓取/抽取引擎，Firecrawl 兼容）。
**许可**：AGPL-3.0（另有商业双许可）。裁决：只取判据与设计，不复制代码、不引入依赖、
不链接其实现。落点是本仓自力实现的字段与判据。
**为什么是它**：本仓同形缺陷已实证存在（不是为吸收而吸收）——抓取正文读取失败时
`ScrapeResult` 返回 `text: None, error: None`，下游把它当「抓到了空页面」，
浏览器降级被静默跳过、空正文被计入成功并写进响应缓存。

## 1. 外部机制（只取设计）

pagesift 在 release notes 里把「结果看起来没问题、其实不完整」当作一等公民：

- 0.80.5 的标题句就是「Results that look fine but are not now say so」：丢失的 PDF 页、
  过薄的正文、被截断的输出、空壳渲染，都要填进 Firecrawl 的 `data.warning`，
  `crawl --out` 另外写 `summary.json`。
- 0.80.0 引入 `partial_content` 与 `replies_omitted` 两个 warning，专门表示
  「抽取到的文本很可能不完整」，并在 1,842 个留档页上报告了漏报率下降。
- 抽取侧给具体部件命名：截断到 16 MB 报 `output_truncated`，PDF 丢页报
  `content_missing` 并指出是哪一页。

可迁移的判据只有三条，全部是设计层面的：

1. **失败与残缺要分开建模**：传输成功但内容不全，是一个独立状态，不能折进「成功」；
2. **残缺要可机读且能指名部件**：不是一句人读的日志，而是字段 + 部件名；
3. **下游判据必须消费它**：降级/记账/缓存共用同一个「不可用」口径，否则字段只是装饰。

## 2. 我方落点

- `ScrapeResult` 增 `partial: bool` 与 `omitted: Vec<String>`（均 `#[serde(default)]`，
  旧 JSON 可读）。正文读取失败时同时给 `error`，让只认 error 的老调用方也不会误判成功。
- 新增 `ScrapeResult::failure_reason()` / `is_unusable()`：把「error / 残缺 / 不可用状态码」
  收成一个口径。`crawl/fetcher.rs` 的降级判据与成功记账都改用它。
- `BrowserScraper::do_fetch` 由 `resp.text().ok()` 改为共用 `body_read_outcome`，
  三个构造点（`do_fetch` / `fetch` / `get_with_identity`）不再各写一份「失败当空」。

## 3. 证据（外部引文 + 我方落点）

- 源：https://raw.githubusercontent.com/YOLOW92/pagesift/main/README.md （2026-10-29 实读）
- 源：README.md:134-136 —— 「Results that look fine but are not now say so.」警告要填进
  `data.warning`，`crawl --out` 另写 `summary.json`。
- 源：README.md:139 —— 文本截断报 `output_truncated`（408 KB DOCX 曾膨胀成 84 MB Markdown）。
- 源：README.md:154 —— PDF 丢页报 `content_missing`，并指出是哪一页。
- 源：README.md:204-206 —— `partial_content` / `replies_omitted` 两个 warning：
  「抽取文本很可能不完整」，并给出 1,842 页上的漏报率 0.842 → 0.667。
- 源：https://raw.githubusercontent.com/YOLOW92/pagesift/main/LICENSE （AGPL-3.0，实读确认）
- 落点：neotrix-core/src/l2_perception/nt_world/nt_world_scrape.rs:113 —— `ScrapeResult`
  增 `partial` / `omitted`（字段定义）。
- 落点：neotrix-core/src/l2_perception/nt_world/nt_world_scrape.rs:135 ——
  `failure_reason()`：error > partial > 不可用状态码，单一口径。
- 落点：neotrix-core/src/l2_perception/nt_world/nt_world_scrape.rs:165 ——
  `body_read_outcome()`：正文读取失败同时产出 error + partial + omitted=["body"]。
- 落点：neotrix-core/src/l2_perception/nt_world/crawl/fetcher.rs:209 —— `http_failed` 改用
  `scrape.is_unusable()`，残缺也会触发浏览器降级。
- 落点：neotrix-core/src/l2_perception/nt_world/crawl/fetcher.rs:230 —— 成功记账改用
  `scrape.failure_reason()`，残缺不再计入 `total_success`、不写响应缓存。

## 4. 验收判据与探针

| 判据 | 测试 |
|---|---|
| 读正文失败 ⇒ `partial=true`、`omitted=["body"]`、`error` 非空 | `test_body_read_outcome_declares_partial` |
| 完整读取 ⇒ `partial=false`、`omitted` 为空（反向夹具） | `test_body_read_outcome_complete_has_no_flags` |
| 残缺无 error ⇒ `is_unusable()==true` 且原因含 `partial` | `test_failure_reason_partial_counts_as_failure` |
| 完整 200 ⇒ `is_unusable()==false`（反向夹具） | `test_failure_reason_complete_is_usable` |
| 0/403/429/5xx 判不可用；404 保持既有口径 | `test_failure_reason_covers_unusable_status` |
| 旧 JSON（无新字段）可反序列化 | `test_scrape_result_serde_backward_compatible` |

变异探针：把 `failure_reason()` 的 `partial` 分支删掉 ⇒ 第 3 条见红；
把 `body_read_outcome` 的 Err 分支改回 `(None, None, false, vec![])` ⇒ 第 1 条见红。
两个反向夹具保证「只报不判」不会通过。

## 5. 边界（未做）

- 只覆盖「读正文失败」这一种残缺。按大小上限截断（对应 pagesift 的 `output_truncated`）
  与 PDF 丢页（`content_missing`）未做——本仓抓取层目前没有这两个截断点。
- `FetchResult` 未加 `partial` 字段：当前残缺一律落失败分支，原因写在 `FetchError.message`；
  若将来要「保留残缺正文 + 标记」，需要给 `FetchResult` 加字段并改缓存策略。
- 4xx（除 403/429）仍走成功记账：这是既有口径，未在本轮改动范围内。
- 未引入任何 pagesift 代码或依赖；无 AGPL 传染面。
