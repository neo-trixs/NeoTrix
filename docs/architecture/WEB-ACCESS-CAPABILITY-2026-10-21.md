# 通用「网页访问 / 抓取」架构能力（2026-10-21）

> **触发问题（用户原话）**：「**别登陆抖音url访问是个通用架构能力先设计**」
> ⇒ 「访问某个 URL」本身是**通用能力**，必须先把它**设计成通用层**；抓取/采集只是它的一个**消费者**。
> **交付**：`plugins/scripts/ops/nt_web_access.py`（stdlib-only 通用访问层）＋本文（设计）。
> **取证方式**：全部结论来自本机实测（Chrome 155.0.8059.85 / Python 3.14.7 / macOS），命令见 §9。
> ⚠️ 快照纪律：本文数字与状态为 2026-10-21 实测；环境不同（代理/网络/站点）会漂移，判据以**复跑命令**为准。

---

## 0. 结论先行

1. **通用层已落地**：`nt_web_access.py` = 「URL → 统一结果形状」的一层，**不含任何站点专属逻辑**
   （站点名只出现在**文档字符串的否定说明**里——第 10 行「里面没有抖音、没有小红书、没有 B 站」；
   代码路径**零**站点分支 ⇒ 站点专属属于**消费方**）。
2. **两档会话**（`--session self|user`）：档 1 = **自己的** headless 浏览器（持久 profile，账号态留住）；
   档 2 = **用户的**真窗口（需账号时显式声明）。**绝不静默降级**：要 `user` 而不可用 ⇒ 报 `session_unavailable`。
3. **统一结果形状**：20 个键，**两档键集合逐键相等**（实测 + 自检双证）⇒ 消费方只吃一份。
4. **失败可区分**：站点级 8 类（`dns`/`connect`/`timeout`/`http_status`/`requires_account`/`blocked_or_challenge`/`parse`/`budget_exceeded`）
   **各有独立退出码 + 独立文案 + 独立处置建议**；另列 4 类**能力/策略级**扩展，避免把「会话不可用」误当「站点失败」。
5. **礼貌**：同 host **锁覆盖整个请求**（不是只锁「等间隔」）⇒ 绝不并发；限速默认 1.0s/host；
   每次抓取有**页数/字节配额**；`robots.txt` **读取并尊重**，拿不到 ⇒ 如实标 **「未判定」**（不假装尊重）。
6. **内容指纹幂等**：指纹口径复用 `nt_video_digest.fingerprint(mode="sha256")` = `"sha256:"+sha256(归一化内容)[:8]`；
   **先查再用**（按 URL 查缓存 ⇒ 不发网络请求；按**内容指纹**查 ⇒ `duplicate=true` ⇒ **不重复产出**）。
7. **观测**：每次抓取一行 JSONL（`ts/url/final_url/status/ms/bytes/fp/fail/session/cache/dup`）⇒ `~/.neotrix/web_access.log`。
8. **本轮真机抓到 2 个公开站点**（`example.com` / `docs.python.org/3/`）：200 / 标题 / 正文字数 / 指纹见 §7。
9. **⛔ 本能力不含任何登录动作，也不按登录 URL 判定**（2026-10-21 用户指令「移除登陆登陆url」）：
   没有扫码代登、没有填密码、没有绕验证码，也没有「登录 URL 后缀表」；
   页面要账号 ⇒ 判 `requires_account` 并**停下**（处置建议只说「换公开来源或自取」，
   **不引导去用谁的账号态**）。
10. **本能力已登记进脚本插件注册表**（`plugins/scripts/plugin-registry.tsv` 行
   `tool:nt-web-access`，装载锚 = `python3 scripts/ops/nt_web_access.py --url <URL>`）
   ⇒ **模型侧可选用**。（登记前的状态：只有 `tool:ops-nt-toolset` 那条 glob 行覆盖，
   没有指名行 ⇒ 可发现但不可指名。）

---

## 1. 分层：通用层 vs 消费方

```
┌─ 消费方（站点专属，不在本文件）──────────────────────────────┐
│  「抓哪些 URL」「怎么解读正文」「怎么入库」= 抖音/小红书/文档站各自的策略 │
└───────────────┬────────────────────────────────────────────┘
                │ 只依赖**结果形状**（§3），不依赖任何站点知识
┌───────────────▼────────────────────────────────────────────┐
│  nt_web_access.py（通用访问层）                              │
│  ├ 会话层：SessionAdapter（self / user）—— 同一接口、同一形状   │
│  ├ 礼貌层：HostGate（同 host 串行 + 限速）· Budget（页/字节）   │
│  ├ 政策层：RobotsClient（读 + 尊重 + 未判定如实）              │
│  ├ 幂等层：WebCache（内容寻址 + 按档隔离）+ 指纹                │
│  ├ 判定层：classify_* / detect_obstacle（失败可区分）          │
│  └ 观测层：_log（每抓一行 JSONL）                             │
└───────────────┬────────────────────────────────────────────┘
                │ 复用（**不重写**）
┌───────────────▼────────────────────────────────────────────┐
│  nt_cdp_exec.py（CDP 求值/导航/网络事件）· nt_chrome_real.py（用户真窗口）│
└────────────────────────────────────────────────────────────┘
```

**判据**：`nt_web_access.py` 的 `SessionAdapter.fetch()`（`plugins/scripts/ops/nt_web_access.py`，类 `SessionAdapter`）
是**两档唯一的共同入口**；`SelfSession`/`UserSession` 只实现 `_transport()`，其余（抽取 JS、字段整形、判定、缓存、日志）**全在基类/编排器**。

---

## 2. 两档会话策略（判据 + 实测）

### 2.1 判据（按「要不要人的账号」选，**接口显式声明**，不猜）

| 档 | `--session` | 用谁的浏览器 | 何时用 | 代价 | 实测状态（2026-10-21） |
|---|---|---|---|---|---|
| 档 1（默认） | `self` | **agent 自己的** headless Chrome（`--headless=new`，持久 profile `~/.neotrix/chrome-profile`） | 公开页面、无需账号 | 无 UI；账号态**持久** | ✅ **跑通**（§7） |
| 档 2（显式） | `user` | **用户的**真窗口（AppleScript 导航 + JS 取 DOM） | 需要账号 / 人工验证 | 占用用户窗口；取 DOM 需用户**一次性**开关 | ⚠️ **跑通但降级**（JS 开关未开 ⇒ 只取标题/URL，§7.3） |

**三条硬纪律**：

- **不猜**：调用方必须显式 `--session self|user`（默认 `self`，因为公开页面不需要账号）。
- **不静默降级**：档 2 不可用 ⇒ `error.kind="session_unavailable"`、`session=null`；**绝不偷偷换成档 1**
  （否则调用方会误判「已用用户的登录态」）。
- **如实报告**：结果里 `session` = **实际**用的档，`session_requested` = 请求的档；两者不同即可发现降级。

### 2.2 档 1（self）的生命周期

- **复用优先**：先找**活着的 headless** 实例（`Browser.getVersion` 的 UA 含 `HeadlessChrome` 才算）
  ⇒ **绝不**把用户自己的 GUI 浏览器当成档 1 去驱动。
- **否则自己起**：`--headless=new --user-data-dir=~/.neotrix/chrome-profile`（**持久** ⇒ 账号态留住，不用每次重新建立）
  ⇒ 冷启动等 DevTools 端口 `--boot-timeout`（默认 60s；**首启建 profile 实测 >30s**，这是把 30 当超时会被打脸的原因）。
- **收工**：只杀**自己**启动的那个（`ps -o comm=` 核对进程是 Chrome 再 SIGTERM）⇒ 实测**无残留**。

### 2.3 档 2（user）的边界（**用户的一次性开关怎么如实表达**）

| 情形 | 接口怎么表达 |
|---|---|
| 用户的 Chrome **没在跑** | `error.kind="session_unavailable"`，文案：「用户的 Chrome 没在运行 ⇒ 档 2 不可用（本能力不代为启动用户的浏览器；要启动请显式 `--allow-launch-user-chrome`）」 |
| Chrome 在跑但**一个窗口都没有** | 像人按 Cmd+N：**开一个新窗口**并打开 URL（记下窗口序号，收工**关掉**） |
| Chrome 的「允许 Apple 事件中的 JavaScript」**没开** | **降级而非硬失败**：`degraded` 追加 `js_via_apple_events_disabled：…（一次性开关：查看 > 开发者 > 允许 Apple 事件中的 JavaScript）⇒ 本档只能取标题/URL，取不到正文`；`status=null`、`text=""`、`links=[]`，**并在 `status_source="unknown"` 里说明** ⇒ 消费者一眼能看出「这一档没拿到正文」 |
| 取 DOM 时才发现开关没开 | 同上（`_looks_js_disabled()` 识别 `-1743` / 「执行 JavaScript 的功能已关闭」）⇒ 仍然**降级**并把标题/URL 交出来 |

⚠️ **两条实测坑（已修，写下来防止重踩）**：

1. **AppleScript 问 Chrome 会把它拉起来** ⇒ 探活**必须**用 `pgrep`（本实现如此），不能用 AppleScript 问「在不在跑」。
2. **`nt_chrome_real.list_tabs()` 的配对在 N>1 标签时会串位**：实测 Chrome 的
   `get {title, URL} of every tab of every window` 在 2 标签时返回的是
   **「标题们…, URL们…」**（`Example Domain, 小凌的创造者的抖音 - 抖音, https://example.com/, https://www.douyin.com/…`）
   ⇒ 按「两个一组」配对会拿到 **`final_url=标题`**（本轮实测踩到）。
   ⇒ 本模块**自取**标签：逐个标签 `title & "|||" & URL`（无歧义），**不改** `nt_chrome_real.py`（不在本任务文件清单内）。

---

## 3. 统一结果形状（两档同形）

**20 个键**（`RESULT_KEYS`，判据：`plugins/scripts/ops/nt_web_access.py` 常量 `RESULT_KEYS`）：

| 键 | 含义 | 备注 |
|---|---|---|
| `url` | 请求的 URL（已归一化补 scheme） | |
| `final_url` | 落地 URL（重定向后） | 档 2 降级时 = AppleScript 读到的标签 URL |
| `status` | HTTP 状态码 | **拿不到就是 `null`**（不猜） |
| `title` | 标题 | |
| `text` | 正文可见文本 | 截断到 `--max-text` |
| `links` | `[{"text","href"}]` | 截断到 `--max-links` |
| `fetched_at` | ISO8601 UTC | |
| `session` | **实际**用了哪档（`self`/`user`/`null`） | |
| `session_requested` | 请求的档 | 与 `session` 不同 ⇒ 发生过降级 |
| `degraded` | 降级说明**列表** | 如实列，不假装完美 |
| `error` | `{"kind","code","message","hint"}` 或 `null` | |
| `fingerprint` | `"sha256:xxxxxxxx"` | 内容指纹 |
| `bytes` | 正文 utf-8 字节数 | |
| `duration_ms` | 本次耗时 | |
| `from_cache` | 是否来自缓存 | 缓存命中 ⇒ **没发网络请求** |
| `duplicate` | 内容指纹是否已存在 | ⇒ **不重复产出** |
| `duplicate_of` | 已存在时的首个 URL | |
| `robots` | `{"status","rule"}` | status ∈ allowed/disallowed/unknown/not_checked |
| `status_source` | `cdp`/`navigation-timing`/`unknown`/`cache` | 状态码**从哪来** |
| `browser` | `{"headless","ua"}` | 档 1 实测 `HeadlessChrome/155.0.0.0` |

**形状保证是构造性的，不是约定**：
抽取 JS（`extraction_js()`）与字段整形（`normalize_raw()`）**在基类** ⇒ 两档走同一条路；
自检逐键比对两档键集合，并与 `RESULT_KEYS` 比对 ⇒ 漂移即红。

**实测两档键集合**：各 20 键，**完全相等**（§7.4）。

---

## 4. 失败分类（枚举，别都叫 failed）

**站点级 8 类**（`SITE_FAILURE_KINDS`）—— 每类**独立退出码 + 独立文案 + 独立处置建议**（`FAILURE_KINDS`）：

| kind | 退出码 | 触发判据 | 处置建议（hint） |
|---|---|---|---|
| `dns` | 10 | `net::ERR_NAME_NOT_RESOLVED` / `socket.gaierror` | 检查域名拼写/本机 DNS |
| `connect` | 11 | `ERR_CONNECTION_REFUSED/RESET/…`、`ERR_ADDRESS_UNREACHABLE` | 检查网络/代理/目标是否在线 |
| `timeout` | 12 | `ERR_TIMED_OUT`、socket 超时、CDP 命令超时 | 加大 `--timeout` 或换更快的站点 |
| `http_status` | 13 | `status < 200 或 ≥ 400` | 看 status：404=不存在；403/429=被限/被禁 |
| `requires_account` | 14 | 标题/正文含「请先登录 / 登录后查看 / sign in / log in」等**账号提示** | 本能力只取公开内容 ⇒ 换公开来源或自己取（**不代登录、不处理登录 URL**） |
| `blocked_or_challenge` | 15 | 标题/正文含「验证码/人机验证/captcha/just a moment/checking your browser…」 | 降速（`--rate`）/换档；勿硬刚风控 |
| `parse` | 16 | 抽取脚本抛错 / 返回不是 JSON / 拿不到正文 | 该站可能纯前端渲染；检查 `--wait` |
| `budget_exceeded` | 17 | 页数或字节配额用尽 | 提高 `--max-pages/--max-bytes` 或分批抓 |

**能力/策略级扩展**（**明确不属于站点失败**，单列以便调用方分辨）：

| kind | 退出码 | 含义 |
|---|---|---|
| `session_unavailable` | 18 | 会话通道不可用（档 1 浏览器起不来 / 档 2 用户浏览器或 JS 开关） |
| `robots_disallowed` | 19 | robots.txt 不允许抓该路径（**尊重它**，未发页面请求） |
| `cache_miss` | 20 | `--offline` 且缓存未命中 |
| `usage` | 3 | URL 非法/参数缺 |
| `unclassified` | 1 | 未分类（带原文） |

⚠️ `requires_account`/`blocked_or_challenge` 是**启发式**（`detect_obstacle()`）⇒ 结果里带 `detected_by="heuristic"`，
调用方据此**降级**处理，**别据此做风控决策**。自检里正例/反例都有（正常页**不得**被误判）。

**退出码口径**：单 URL ⇒ 就是该 URL 的失败码；批量 ⇒ 0 全成 / 2 部分失败 / 全灭取首个失败码。

---

## 5. 礼貌与配额

| 项 | 判据 | 默认值 | 默认值的**依据** |
|---|---|---|---|
| 同 host 不并发 | `HostGate.slot(host)` —— **锁覆盖整个请求** | — | 见下方 ⚠️ |
| 限速 | 同 host 相邻请求最小间隔 `--rate` | **1.0s** | 公开爬虫的通行礼貌下限（Googlebot 公开文档的 crawl rate 为 1 req/s）；**可配**，站点有 `Crawl-delay` 时以站点为准（`RobotsRules.crawl_delay()` 已实现，**尚未自动采用**，见 §8 G4） |
| 每次抓取上限 | `--max-pages` / `--max-bytes` | **20 页 / 2 MB** | 单次任务的合理规模；超了是 `budget_exceeded`（**不静默截断**）；**缓存命中不消耗配额**（没发请求就不该占配额） |
| 单页正文上限 | `--max-text` / `--max-links` | 200k 字符 / 200 链接 | 防单页撑爆内存 |
| robots.txt | 默认**读取并尊重** | — | 被禁 ⇒ `robots_disallowed` 且**不发页面请求**（自检用「请求计数」证明） |

⚠️ **踩过的坑（变异探针 M3 抓出来的）**：早先把「等间隔」放在 `acquire()` 里、**请求在锁外** ⇒
两个线程可以「都等完了、都拿到许可」然后**同时**打同一个 host ⇒ 「同一 host 不并发」**形同虚设**。
⇒ 现在锁在**整个请求**的临界区内（`with gate.slot(host):` 包住 `session.fetch()`）。

---

## 6. 内容指纹幂等 + 缓存

- **指纹口径**：`"sha256:" + sha256(normalize(title+"\n"+text)).hexdigest()[:8]`
  ⇒ 与 `nt_video_digest.fingerprint(mode="sha256")` **同口径**（同格式、同长度）。
  **归一化**：去行首尾空白、**去掉空行** ⇒ 只差排版的两个页面**同指纹**。
- **先查再用**（两级）：
  1. **按 URL 查缓存**（`scope`=档位）⇒ 命中且未过期 ⇒ **不发网络请求**（实测 `duration_ms=1`）。
  2. **按内容指纹查** ⇒ 不同 URL 同内容 ⇒ `duplicate=true` + `duplicate_of` ⇒ **不重复产出**。
- **按档隔离**：`scope`（`self`/`user`）进缓存键 ⇒ 档 2（用户浏览器那一档）**不**吃档 1 的匿名内容（否则跨档拿到错内容 = 静默错答）。
- **判定一起缓存**：404 的判定也写进缓存 ⇒ 缓存命中时**结论一致**（404 仍是 404，不会变成成功）。
- **落盘位置**：`~/.neotrix/web_cache/<指纹>.json` + `index.json`（**不在仓内**）。
- **`--offline`**：只读缓存 ⇒ 未命中即 `cache_miss`（**不发任何网络请求**）。

---

## 7. 真机实测（2026-10-21）

### 7.1 档 1（自己的 headless 浏览器）— 2 个公开站点

命令：
```bash
python3 plugins/scripts/ops/nt_web_access.py --url https://example.com/ --url https://docs.python.org/3/ --output json
```

实测输出（节选自 stdout，字段名与 §3 一致）：

```json
{
 "url": "https://example.com/", "final_url": "https://example.com/",
 "status": 200, "title": "Example Domain", "session": "self", "session_requested": "self",
 "degraded": [], "error": null,
 "fingerprint": "sha256:251a552b", "bytes": 1315,
 "from_cache": false, "duplicate": false, "duplicate_of": null,
 "robots": {"status": "allowed", "rule": "404: no robots.txt (no restrictions)"},
 "status_source": "cdp",
 "browser": {"headless": true, "ua": "…HeadlessChrome/155.0.0.0 Safari/537.36"},
 "duration_ms": 1213
}
  text_chars = 917 | links = 1
```
```json
{
 "url": "https://docs.python.org/3/", "final_url": "https://docs.python.org/3/",
 "status": 200, "title": "3.15.0 Documentation", "session": "self", "session_requested": "self",
 "degraded": [], "error": null,
 "fingerprint": "sha256:e155e395", "bytes": 3023,
 "from_cache": false, "duplicate": false, "duplicate_of": null,
 "robots": {"status": "allowed", "rule": "* allow (no rule matched)"},
 "status_source": "cdp",
 "browser": {"headless": true, "ua": "…HeadlessChrome/155.0.0.0 Safari/537.36"},
 "duration_ms": 2350
}
  text_chars = 2943 | links = 97
```

| 站点 | 状态 | 标题 | 正文字数 | 指纹 | 失败分类 |
|---|---|---|---|---|---|
| `https://example.com/` | **200** | `Example Domain` | **917** | `sha256:251a552b` | — |
| `https://docs.python.org/3/` | **200** | `3.15.0 Documentation` | **2943** | `sha256:e155e395` | — |

### 7.2 幂等与失败分类（实测）

| 场景 | 实测结果 | 退出码 |
|---|---|---|
| 同 URL 再抓一次 | `from_cache=true`、`fingerprint` 不变、`duration_ms=1`、**未发网络请求** | 0 |
| 不同 URL 同内容（`http://example.com/`） | `duplicate=true`、`duplicate_of="https://example.com/"` | 0 |
| 不存在的路径 | `kind=http_status`、`message="HTTP 404"`、**退出码 13** | 13 |
| 同一条 404 再抓（缓存命中） | **仍是 `http_status`**（判定随缓存一起存） | 13 |
| 本机关闭端口 | `kind=connect`、`net::ERR_CONNECTION_REFUSED` | 11 |
| `--max-pages 1` 抓 2 个 URL | 第 2 个 `kind=budget_exceeded`、**未发网络请求**（须 `--no-cache`：缓存命中**不消耗**配额，因为没发请求） | 2（部分失败） |
| `--offline` + 未命中 | `kind=cache_miss` | 20 |
| `--session user`（用户 Chrome 未跑） | `kind=session_unavailable`、`session=null` | 18 |

⚠️ **`dns` 类在本机无法真机复现**：本机 DNS 被透明代理接管（任意域名解析到 `198.18.31.54`）⇒ Chrome 报的是
`net::ERR_CONNECTION_CLOSED`（⇒ 判 `connect`），**不是** `ERR_NAME_NOT_RESOLVED`。
⇒ `dns` 分类由**自检**覆盖（`classify_net_error("net::ERR_NAME_NOT_RESOLVED") == "dns"`），**真机未验**（如实声明）。

### 7.3 档 2（用户真窗口）— 跑通但**如实降级**

命令（用户 Chrome 未运行 ⇒ 显式允许代为启动）：
```bash
python3 plugins/scripts/ops/nt_web_access.py --url https://example.com/ --session user --allow-launch-user-chrome --no-cache --output json
```

```json
{
 "url": "https://example.com/", "final_url": "https://example.com/",
 "status": null, "title": "Example Domain",
 "session": "user", "session_requested": "user",
 "degraded": [
  "js_via_apple_events_disabled：Chrome「允许 Apple 事件中的 JavaScript」没开（一次性开关：查看 > 开发者 > 允许 Apple 事件中的 JavaScript）⇒ 本档只能取标题/URL，取不到正文",
  "status_unknown：没拿到 HTTP 状态码（如实留空，不猜）"
 ],
 "error": null, "fingerprint": "sha256:162b8154", "bytes": 14,
 "status_source": "unknown", "duration_ms": 2693
}
```

⇒ **导航是真的**（用户的 Chrome 真的打开了 example.com，`title`/`final_url` 都对），
**正文没拿到**（用户没开「允许 Apple 事件中的 JavaScript」）⇒ **如实降级**、**不假装尊重**、**不索要账号**。

**收工纪律实测**：跑完后 `count of windows = 0`、我们开的标签已关、
`--allow-launch-user-chrome` 启动的 Chrome **自动退出** ⇒ 用户桌面恢复原状。

### 7.4 两档接口一致（**同一份调用代码 ⇒ 同形结果**）

同一 URL、同一命令、只换 `--session`：

```
档1 键数: 20  档2 键数: 20
键集合完全一致: True
仅档1有: set()  仅档2有: set()
```
（逐字段对照：`url`/`final_url`/`title`/`error`/`from_cache`/`duplicate`/`robots` **同**；
`status`/`text`/`links`/`status_source` **异**——因档 2 未开 JS 开关 ⇒ **如实降级**，不是形状不同。）

⇒ **形状一致由构造保证**：两档共用基类的 `fetch()`、`extraction_js()`、`normalize_raw()`；
自检逐键比对两档键集合并与 `RESULT_KEYS` 比对（漂移即红）。

### 7.5 观测（日志）

```json
{"ts": "2026-10-21T04:46:46Z", "url": "http://127.0.0.1:59999/", "final_url": "", "status": null, "ms": 36, "bytes": 0, "fp": "-", "fail": "connect", "session": "-", "cache": false, "dup": false}
{"ts": "2026-10-21T04:46:47Z", "url": "https://example.com/", "final_url": "https://example.com/", "status": 200, "ms": 862, "bytes": 1315, "fp": "sha256:251a552b", "fail": "-", "session": "self", "cache": false, "dup": true}
{"ts": "2026-10-21T04:46:48Z", "url": "https://docs.python.org/3/", "final_url": "", "status": null, "ms": 0, "bytes": 0, "fp": "-", "fail": "budget_exceeded", "session": "-", "cache": false, "dup": false}
```
（`~/.neotrix/web_access.log`，JSONL；`fp` 已是「指纹前 8 位」——`sha256:` + 8 位十六进制。）

---

## 8. 已知缺口与取舍（诚实清单）

| # | 缺口 / 取舍 | 现状 | 影响 |
|---|---|---|---|
| G1 | **已登记进脚本插件注册表**（本轮由主代理补） | `plugins/scripts/plugin-registry.tsv` 行 `tool:nt-web-access`（kind=tool，真源=脚本路径，装载锚=命令行，gate=—）⇒ `nt_plugins.py list` 可列出、`check-plugin-manifest.sh` 的 C2/C3 通过 | **指名行**比 glob 行强：glob 只保证「可发现」，指名行才让调用方知道**该用哪个**。⚠️ `gate` 列留 `—`（本能力靠自己的 `--selftest` 自证，没有独立外壳门）
| G2 | **robots 只做到「读 + 尊重」** | 解析的是 RFC 9309 子集（UA 组 / Allow / Disallow / 最长匹配）；`Crawl-delay` **解析了但未自动采用**；`Sitemap` 未用；`robots.txt` 取不到 ⇒ 判「未判定」并**继续抓**（不假装尊重，但也没有因此拒抓） | 「未判定时继续抓」是**取舍**（拒抓会让大量正常站点不可用）；如需保守可加 `--require-robots` |
| G3 | **`--ignore-robots` 是显式开关** | 默认尊重；用 `--ignore-robots` 时结果 `robots.status="not_checked"`（**如实标注**，不假装尊重） | 需审计时看 `robots.status` 即可区分 |
| G4 | **限速默认值 1.0s 的依据是「通行礼貌下限」** | 无权威标准；站点有 `Crawl-delay` 时未自动采用 | 高频抓取应显式 `--rate`；`Crawl-delay` 自动采用列入待办 |
| G5 | **档 2 的 JS 开关** | 需要用户**一次性**手动开关（Chrome「查看 > 开发者 > 允许 Apple 事件中的 JavaScript」）⇒ 开关未开时档 2 **只能取标题/URL** | 已如实表达：`degraded` + `status=null` + `text=""`；**不索要登录**、不代为改设置 |
| G6 | **档 2 默认不代为启动用户 Chrome** | 需显式 `--allow-launch-user-chrome`（会在用户桌面弹窗） | 保守取向；启动后我们**自动退出**它 |
| G7 | **`requires_account`/`blocked_or_challenge` 是启发式** | 基于标题/正文关键词；可能误报（正文里提到「登录」也算） | 已标 `detected_by="heuristic"`；别据此做风控决策。⛔ **已移除按登录 URL 判定**（`/login|/signin|/passport|/auth` 那张表）：URL 带 login 字样不等于要账号，按 URL 判会误伤正常页面，而「登录路径怎么处理」不属于本能力 |
| G8 | **`dns` 类本机未真机复现** | 本机 DNS 被透明代理接管 ⇒ Chrome 报 `ERR_CONNECTION_CLOSED`（判 `connect`） | `dns` 判据由自检覆盖；真机需在无透明 DNS 的网络复测 |
| G9 | **单页正文/链接有上限** | `--max-text` 200k / `--max-links` 200 | 超长页面会截断（**截断长度**在结果里未单列字段，靠 `bytes` 可看出是否触顶；属已知取舍） |
| G10 | **无跨进程限速** | `HostGate` 只在**单次进程内**生效；多次运行之间不共享节流状态 | 频繁起进程批量抓 ⇒ 可能突破站点期望的速率（**用 `--rate` 显式压低**） |
| G11 | **不实现 HTTP 直连抓取** | 只走浏览器（渲染后 DOM） | 慢、吃资源；但**统一**且能过前端渲染；直连 HTTP 抓取属**另一种能力**（可另加一个传输实现，不改形状） |
| G12 | **档 2 的 `status` 拿不到** | `status_source="navigation-timing"` 或 `unknown` | 依赖 HTTP 状态码的消费者在档 2 要能接受 `null` |
| G13 | **缓存无淘汰策略** | `~/.neotrix/web_cache` 只增不减 | 长期运行会涨；需后续加 LRU/上限 |

---

## 9. 命令与复跑

```bash
# 纯逻辑自检（**不需要网络/浏览器**）
python3 plugins/scripts/ops/nt_web_access.py --selftest
#   末行：=== 19/19 通过 ===

# 档 1 真机（自己的 headless）
python3 plugins/scripts/ops/nt_web_access.py --url https://example.com/ --url https://docs.python.org/3/ --output text

# 档 2 真机（用户真窗口；需要 JS 开关才有正文）
python3 plugins/scripts/ops/nt_web_access.py --url https://example.com/ --session user --allow-launch-user-chrome --output json

# 离线只读缓存
python3 plugins/scripts/ops/nt_web_access.py --url https://example.com/ --offline --output json
```

**变异探针**（判据必须**能红**）：13 个探针全部把自检打红（基线 19/19 绿）。
探针跑在**临时副本**上（共享工作树零污染），逐条结果见交付说明。

---

## 10. 复用与未改动声明

| 复用的零件 | 怎么用 | 是否改动 |
|---|---|---|
| `nt_cdp_exec.py` | **复用**它的 ws 客户端（`ws_connect`/`WsClient`）、目标选择、`find_chrome`、`wait_for_devtools` ⇒ 不重写 CDP 握手 | **未改** |
| `nt_chrome_real.py` | **复用**它的 `osa()`（AppleScript 执行）；标签读取**自取**（见 §2.3 坑 2） | **未改** |
| `nt_video_digest.py` | **复用**指纹口径（`"sha256:"+hex[:8]`） | **未改** |
| `config/**`、`.neotrix/**`、`crates/**`、`neotrix-core/**`、其他 `plugins/scripts/ops/*.py` | — | **未改** |
| `docs/architecture/misc/misc/README.md` | — | **未改**（按任务要求） |
