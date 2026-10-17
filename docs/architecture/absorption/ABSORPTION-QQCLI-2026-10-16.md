# ABSORPTION-QQCLI-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文 +
> rusqlite 文档（FTS5/trigram/bundled 特性）+ 本机 SQLite 行为实测。
> 落地提交见 git log（`feat(search)`）。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `2233admin/qqcli-rs`（MIT，Rust+rusqlite，本地 QQ 聊天 CLI，4★ 43 commits） |
| 机制 | `qq index` 建 FTS 索引 + `qq search` 跨消息查 + docs/sessions/history/export |
| 佐证 | rusqlite bundled 恒带 FTS5；trigram 解决 CJK 子串（unicode61 把连续 CJK 当一词） |

## §1 熔炼映射（全部落地）

| Pattern | NeoTrix 落点 |
|---|---|
| index-then-search | `messages_fts` 外部内容表 + 增删触发器 + 迁移回填（`nt_store/mod.rs`） |
| 跨消息查 | `search_messages`（MATCH 消毒 + 双明 SQL + snippet 高亮） |
| docs/sessions/history 对等 | `neobot convo search` + `convo_search` Tauri + 聊天搜索框 |

## §2 实测纪律（本窗新证据，後人免踩）

- 外部内容表 `COUNT(*)` 读穿到底表 —— 回填判空须用 `sqlite_master` 存在性。
- trigram 查询词 <3 字零行（FTS 特性，非 bug；单测钉死）。
- `DELETE FROM <fts>` 清不动外部内容索引（MATCH 为准，不以 COUNT 验）。
- AND 按行不按会话（测试种子须同行含多词）。
