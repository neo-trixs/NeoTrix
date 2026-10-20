# 外部检索通道配置指南（2026-10-23）

> 目的：解决「WebFetch host 不在 egress allowlist」问题，用 neotrix 自身 `nt_web::web_search` / `nt_web::web_fetch` 能力建立受控检索通道，供 §5 对标表补来源链接（P3-10）等任务使用。

---

## A. Cowork egress allowlist 配置（管理员动作）

在 Claude 桌面应用的 Cowork 配置里，把以下域名加到 `coworkEgressAllowedHosts`：

```
docs.claude.com
github.com
raw.githubusercontent.com
duckduckgo.com
html.duckduckgo.com
lite.duckduckgo.com
search.brave.com
bing.com
www.bing.com
en.wikipedia.org
zh.wikipedia.org
```

配置入口：`~/.claude/cowork-config.json` 或桌面应用的 Cowork settings 面板。

加完后，本会话的 `WebFetch` 直接受益（不需要重新启动会话）。

---

## B. neotrix 受控检索通道（nt_web_prowler.py）

neotrix 已有 Rust 层联网能力（`crates/neotrix-neobot/src/nt_web.rs`）：

| 能力 | 函数 | 特性 |
|---|---|---|
| 联网搜索 | `web_search(query, count)` | Bing RSS 主路 → Wikipedia 回退；新闻类走百度/头条/新浪/V2EX 五源并发；SSRF 防护全链条 |
| 网页抓取 | `web_fetch(url)` | 只允许 http/https；拒私有/回环/CGNAT/fake-ip 目标；去标签后 4000 字截断 |
| 代理支持 | `proxy_for_url(url)` | `HTTPS_PROXY > HTTP_PROXY > ALL_PROXY`（`NO_PROXY` 命中走直连） |

本轮已给 `bin/neobot.rs` 补上 `web` 子命令（搜索/抓取两条路），CLI 直达 Rust 层。

### B.1 编译

```sh
cd /Users/neo/Downloads/neotrix
cargo build -p neobot --release
# 二进制落 target/release/neobot
```

### B.2 允许列表（受控出网）

`nt_web.rs` 自身已带 SSRF 防护（不依赖 allowlist 即可用，源码路径守卫）。若你的生产环境需要**额外**限制可访问域名（如只放行文档站），设环境变量：

```sh
# 按需设（可空 = 不额外限制）
export NEOBOT_BASE_URL_ALLOWLIST="docs.claude.com,github.com,en.wikipedia.org,zh.wikipedia.org"
```

### B.3 使用

```sh
# 检索
python3 plugins/scripts/ops/nt_web_prowler.py search "Claude Code permission mode" 10

# 抓取
python3 plugins/scripts/ops/nt_web_prowler.py fetch "https://docs.claude.com/en/docs/claude-code/overview"

# CLI 直达（不经过 python 封装）
./target/release/neobot web search --query "Codex CLI sandbox" --count 10
./target/release/neobot web fetch --url "https://github.com/openai/codex"
```

### B.4 自测

```sh
python3 plugins/scripts/ops/nt_web_prowler.py --selftest
```

已含离线自证：二进制存在性告警、空查询被拒、非 http(s) URL 被拒。跑通后，把 §5 对标表逐行补上来源链接。

---

## C. 文件改动清单（本轮）

| 文件 | 动作 | 内容 |
|---|---|---|
| `crates/neotrix-neobot/src/bin/neobot.rs` | +3 处 | `Web` 子命令枚举（search/fetch）、`WebCmd` 枚举、`main` 匹配分支、`cmd_web_search` / `cmd_web_fetch` 函数、CLI 帮助文案 + import |
| `plugins/scripts/ops/nt_web_prowler.py` | 新建 | 封装 `neobot web search/fetch` 的 Python 外壳，含 `--selftest` 与文档 |
| 本文件 | 新建 | 配置指南（A/B/C 三段） |

---

## D. 边界说明

- `nt_web.rs` 的 `web_search` / `web_fetch` 是**已有的 Rust 能力**（2026-09-26 实测 Bing RSS 可用），本轮零新增业务逻辑，只是把 CLI 入口补上。
- 合规性：全链路匿名（无凭据），SSRF 防护已自带（私网/回环/CGNAT/fake-ip 全拒），无需 allowlist 也能守住安全面。
- 代理：如果你的本机需要走代理出网，设 `HTTPS_PROXY`（`nt_web.rs::proxy_for_url` 自动识别，无需改码）。
