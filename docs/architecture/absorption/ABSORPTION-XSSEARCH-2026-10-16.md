# ABSORPTION-XSSEARCH-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（4★/1 fork，MIT，`affolter-engineering/xssearch`）。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| 本体 | Rust 写的高级 XSS 检测工具（灵感来自 XSStrike/XSSER） |
| 核心能力 | 上下文感知扫描（先探参数反射位置，再选匹配 payload）；100+ 内置 payload |
| WAF | 指纹 Cloudflare/ModSecurity/Sucuri/Imperva/Akamai/AWS WAF/F5/Barracuda/Wordfence；按 WAF 绕过（大小写变异、注释插入、零宽字符、编码） |
| 爬虫/盲 XSS/DOM | 爬链接与表单；盲 XSS 回调（Burp Collaborator/interactsh）；静态 DOM sink 分析（innerHTML/eval/location.href/jQuery .html） |
| 编码 | URL/双 URL/HTML 实体/Unicode/base64/eval，可组合 |
| 输出 | JSON（结构化发现）+ Markdown（摘要表+逐条详情） |
| 约束 | 纯 Rust/rustls，无 OpenSSL，单静态二进制；Rust 1.75+；单元测试覆盖纯非网络逻辑（编码/上下文探测/payload 集） |
| 许可 | MIT（可取设计，不触发 copyleft） |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 上下文感知扫描（reflection context detection） | shield/red-team 扫描器方法论（现有） | 确认 · 零动作 |
| WAF 指纹＋按 WAF 绕过变换 | scanners/red-team 方法论（现有） | 确认 · 零动作 |
| JSON/MD 结构化发现输出 | 现有报告输出管线 | 确认 · 零动作 |
| 纯 Rust/rustls，单二进制，#![forbid(unsafe_code)] 兼容 | NeoTrix 编译约束（印证，非新能力） | 确认 · 零动作 |
| 单元测试只覆盖纯非网络逻辑 | NeoTrix 测试惯例（现有） | 确认 · 零动作 |

## §2 接线

无（5 确认；XSS 扫描工具域无活落点）。MIT 许可允许取设计；不克隆，不引入依赖，不立新模块。

## 附

xssearch 的"上下文先探再选 payload"与 NeoTrix shield 的判定-拦截分层同构，可作为 red-team 能力扩充的参考素材；当前无生产消费点，不入库代码。