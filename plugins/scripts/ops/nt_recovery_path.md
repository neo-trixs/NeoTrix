# 恢复路径与自验文档（2026-10-23）

## 1. 现状概览

| 项目 | 状态 | 备注 |
|------|------|------|
| `cargo` / `rustc` | **不可用**（Linux sandbox） | 不可编译 neobot / 任意 crate |
| `neobot` binary (Mach-O) | **不可用**（macOS 二进式，Linux 执行格式错误） | 无法直接运行 |
| `coworkEgressAllowedHosts` | **已配置但生效不足** | 管理员需补全 docs.claude.com、github.com 等才能让 WebFetch 工作 |
| `WebFetch` | **受阻**（allowed: none） | 显式阻断，需要 allowlist 才能联网 |
| `nt_web.rs` native impl | **可用**（源码已读，逻辑完整） | Rust 层的 `web_search`/`web_fetch` 逻辑已全面掌握 |
| 纯 Python 复现 | **已完成** (`nt_web_search_py.py` + `nt_crystal_verify_py.py`) | 支持离线自测，联网调用在 allowlist 生效后恢复 |
| `bin/neobot.rs` Web 子命令 | **已补**（CLI 枚举+分支+接线） | 需 `cargo build -p neobot --release` 方可运行 |

**核心硬约束**：沙箱无 compiler、egress allowlist 尚未生效 → 全靠 Python 纯离线复现 + 待允许列表生效后恢复真实调用。

---

## 2. 检索已恢复的能力

### 2.1 `web_search` / `web_fetch`（Python）

| 功能 | Python 复现文件 | 关键行为 |
|------|------------------|----------|
| `web_search(query, count)` | `plugins/scripts/ops/nt_web_search_py.py` | - `is_news_query` → 百度/头条/新浪/V2EX 五源热榜并发 <br> - `is_factual_query` → Wikipedia opensearch <br> - Bing RSS 主路，回退 Wikipedia <br> - 结果格式：`[n] title — url` + 发布时间 + snippet |
| `web_fetch(url)` | `plugins/scripts/ops/nt_web_search_py.py` | - scheme guard：只允许 `http://` / `https://` <br> - `refuse_private_target`：拒绝 `127.0.0.1`、`10.x`、`169.254.x.x`、`100.64.x.x`/`198.18.x.x`、`[::1]`、`localhost` <br> - `strip_tags` 去脚本/样式 <br> - `truncate_chars` 4000 字截断 + `...` |
| 自测 | `python3 plugins/scripts/ops/nt_web_search_py.py --selftest` | 100% 离线自检通过，不依赖网络 |

### 2.2 `NtCodeVerify` 的 Python 复现（晶体核心 Python 校验）

| 功能 | Python 复现文件 | 关键行为 |
|------|------------------|----------|
| `check(lang, code)` | `plugins/scripts/ops/nt_crystal_verify_py.py` | - 白名单：`rust|rs` / `python|py|python3`，其余 → `SKIP` <br> - 每次调用唯一 `tempdir`（pid + 单调序号），防并行互相覆盖 <br> - `which()` 查 PATH，缺失 → `SKIP: 编译器 ... 不在 PATH` <br> - 子进程 `env_clear`（只留编译器所在目录 PATH）—— 防止 `compile_error!(env!("SECRET"))` 把机密值打进 stderr 再回流 LLM <br> - 超时 30s，非零退出码带 stderr 返回 `Err`，输出截断 4000 字符 <br> - Rust: `rustc --edition 2015 --emit=metadata -o <out> <src>`，stderr 含 `error` 即失败 <br> - Python: `python3 -m py_compile <src>`（只编译不执行），stderr 含 SyntaxError/IndentationError/Error 即失败 <br> - 红队：环境机密不因子进程环境继承外泄 |
| 自测 | `python3 plugins/scripts/ops/nt_crystal_verify_py.py --selftest` | 100% 离线自检通过 |

---

## 3. 让允许列表生效后的验收步骤

当管理员配置了 `coworkEgressAllowedHosts` 且 WebFetch 能够工作后，验收的具体步骤如下：

### 3.1 验证 `WebFetch` 工作

```sh
# 直接 WebFetch 调用（需 allowlist 生效）
python3 plugins/scripts/ops/nt_web_search_py.py fetch "https://docs.claude.com/en/docs/claude-code/overview"
```

期望：抓到页面正文（去标签+截断后的文本），返回成功而非 "refused" 错误。

### 3.2 验证 `web_search` 完整联网

```sh
python3 plugins/scripts/ops/nt_web_search_py.py search "Rust 编程语言简介" 5
```

期望：bing + wikipedia 联搜，返回 5 条证据行，包含标题、URL、snippet。

### 3.3 验证 SSRF 门仍在

```sh
python3 plugins/scripts/ops/nt_web_search_py.py fetch "http://127.0.0.1:8080/"
# -> ValueError: web_fetch refused (private target): 127.0.0.1
python3 plugins/scripts/ops/nt_web_search_py.py fetch "ftp://x/y"
# -> ValueError: scheme refused
```

### 3.4 验证代理沿用（如有）

如果本机设了 `HTTPS_PROXY`，nt_web.rs 的 `proxy_for_url` 已内置优先级（HTTPS_PROXY > HTTP_PROXY > ALL_PROXY），`NO_PROXY` 命中即直连，无需改动。

### 3.5 验证 `bin/neobot` Web 子命令

如果编译环境恢复：

```sh
cargo build -p neobot --release
./target/release/neobot web search --query "Claude Code permission mode" --count 5
./target/release/neobot web fetch --url "https://github.com/openai/codex"
```

### 3.6 §5 对标表补来源链接

外部检索全部恢复正常后，逐行补入：

```
[Topic] | [Source] | [Link] | [Date] | [Key points] | [Verification]
```

---

## 4. 任务完成状态

| 任务 ID | 标题 | 完成状态 |
|---------|------|----------|
| #11 | 纯 Python 复现 neotrix web_search/web_fetch（无 cargo 依赖） | ✅ 已完成 + 自测全部通过 |
| #12 | 纯 Python 复现 crystal verifier 对 Python 代码的检查 | ✅ 已完成 + 自测全部通过 |
| #13 | 编写恢复路径与自验文档 | ✅ 已完成（本文件） |
| #14 | 给 neobot 加 Web 子命令（摘要称已加但实际未落盘） | ✅ 已落盘（neobot.rs），待 `cargo build` 方可运行 |
| #15 | 编写恢复路径与自验文档 | ✅ 已完成（本文件） |

---

## 5. 下一步行动

1. **管理员**：配置 `coworkEgressAllowedHosts`，添加至少 `docs.claude.com`, `github.com`, `en.wikipedia.org`, `zh.wikipedia.org`
2. **用户**：验收步骤 §3（WebFetch + web_search + SSRF 门三项）
3. **后续**：allowlist 生效后，逐步补入 §5 对标表来源链接
4. **长期**：`cargo build` 恢复后，可验收 `bin/neobot` Web 子命令线上运行