# DOUYIN-CORPUS-COMPLETION-2026-10-21 —— 创作者语料补齐（28/36 → **36/36**）＋ 逐层机制复盘

> TODO `douyin-remaining-corpus`（P6）· 窗口：2026-10-21
> 上游：`CREATOR-CORPUS-AND-GROWTH-CHAIN-2026-10-20.md`（28/36 ＋ 19/28 音轨）·
> `DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md`（四层机制模型）· `BLOCKERS-2026-10-20.md` §9
>
> ⛔ 全程**只取公开内容**：不登录、不代登、不合成任何签名、不做指纹伪装
> （用户 2026-10-21 明示「别再登陆抖音了」⇒ 登录态一律**不做**，见 §6.3）。

## §0 结论先行

| 项 | 2026-10-20 | **2026-10-21（本轮）** | 变化 |
|---|---|---|---|
| 作品清单 | 28 / 36 | **36 / 36** | ✅ 缺口 0 |
| 清单条目完整度（正文/赞数/发布日期） | 只有正文 | **36 / 36 三项齐全** | ✅ |
| 音轨 | 19 / 28 | **28 / 28** | ✅ 短视频全齐 |
| 图文作品（`/note/`） | **未被发现**（当成「不存在」） | **8 条，全部入库** | ✅ 新形态 |
| 采集工具 | 一次性、无清单、无报告 | 清单驱动 ＋ 幂等 ＋ 逐条一行报告 ＋ 可区分失败码 | ✅ |

**一句话**：**上一轮的「28/36 是平台上限」是错的 —— 它是工具的两个缺陷**：
① 提取器只认 `/video/`，而 36 条作品里有 **8 条是 `/note/`（图文作品）**；
② 音轨只从 `performance` 资源表取，而那 9 条作品走的是 **`<video><source>`** 路径。
⇒ 平台侧**从来没有**「多出来的 8 条」——它们一直在同一份载荷里，只是**链接形态不同**。

本报告的**主要内容不是「拿到了」，而是「每层为什么拿到 / 为什么拿不到」**（§2），
以及**推翻旧结论的机制证据**（§1）。

## §1 机制事实（含对 2026-10-20 两句结论的**勘误**）

### 1.1 ⭐ 勘误表：旧结论错在哪

| 2026-10-20 的结论 | 2026-10-21 实测 | 判定 |
|---|---|---|
| 「主页作品网格是 **SSR**，首屏 HTML 里直接有 28 条作品卡」 | `_RENDER_DATA`（203,861 B）里**没有** `aweme_list` / `max_cursor` / `has_more`；作品网格是**客户端**渲染出来的 | ❌ **不是 SSR** |
| 「另 **8 条不在首屏载荷内**」 | 那 8 条**就在同一批载荷里**：网格 `<ul>` 的 **36 个子节点** = 28 个 `/video/` ＋ **8 个 `/note/`**（三次独立会话实测一致） | ❌ **不是「不在载荷内」，是提取器没认 `/note/`** |
| 「**28/36 是 SSR 路径的可靠上限**」 | app 自己发两条请求：`aweme/post`（`max_cursor=0, count=18`）＋ `aweme/post`（`max_cursor=<时间戳>, count=18`）⇒ **18+18=36**，**两页就拿全了** | ❌ **分页早就存在且已被触发** ⇒ 不是上限 |
| 「音轨缺的 9 条是**页面不产生媒体请求**」 | 那 9 条的 `<video>` 里挂着 **4 个 `<source>`**，`src` 是**已签好名的 CDN 直链**（`v26-web.douyinvod.com` 视频 / `v11-weba.douyinvod.com` 音频）⇒ **资源表里没有 ≠ 页面没有** | ❌ **是取址路径不全** |

> ⚠️ 这四条是**同型错误**：把「**我的工具没取到**」写成了「**平台没有**」。
> ⇒ 与 `LESSONS-2026-10-21-blocked-is-a-tool-defect.md` R1–R2 同源。

### 1.2 作品清单的真实机制（实测链）

```
主页 /user/<sec_uid>
   └─ app 自己发两条（签名是 app 生成的，我们只观察）
      ├─ www.douyin.com   /aweme/v1/web/aweme/post/?max_cursor=0&count=18        → 200 application/json
      └─ www-hj.douyin.com/aweme/v1/web/aweme/post/?max_cursor=1789242767000&count=18 → 200 application/json
                                                                                     （18+18 = 36 = 页面自称的作品数）
   └─ 客户端渲染成网格：<ul> 36 个 <li>
      ├─ 28 个 <a href="//www.douyin.com/video/<id>">   ← 短视频（**有媒体轨**）
      └─  8 个 <a href="//www.douyin.com/note/<id>">    ← 图文作品（**无媒体轨**）
```

- **分页存在且已被触发** ⇒ 「还能不能翻页」这个问题本身是伪问题：**两页就是 36 条**。
- `max_cursor` 的形态是**时间戳毫秒**（`1789242767000`）⇒ 抖音的作品列表按发布时间倒序游标翻页。
- **网格无可滚动容器**（旧结论这条**成立**）⇒ 但**不重要**：数据不靠滚动加载，靠 app 自己的两页请求。

### 1.3 ⭐ 浏览器通道：headless 会被判风控（非 headless 不会）

同一份代码、同一台机器，只改「浏览器有没有 UI」：

| 浏览器 | UA 里的标记 | `aweme/post` 响应 | 页面表现 |
|---|---|---|---|
| `--headless=new` | `HeadlessChrome` | **HTTP 200 ＋ `content-type: text/html`**（811 KB，含 `captcha` / `verify` 字样） | 网格空 ⇒「**服务异常，重新 刷新 拉取数据**」 |
| **非 headless**（真实 Chrome） | 普通 `Chrome/155` | **HTTP 200 ＋ `application/json`** | 网格渲染 36 条 ✅ |

⇒ **「200 但不是 JSON」就是抖音的静默拒绝形态**（`BLOCKERS` B2/B3 的同一现象，但这里能定位到 UA 层面）。
⇒ 工具已把这一形态单列为**失败类别「风控」**，不再与「结构失配」混为一谈（见 §5）。

### 1.4 ⭐ 令牌是**逐请求**的 ⇒ 不能靠重放拿 JSON

用 app 自己的 URL（签名是 app 生成的）`fetch(url, {cache:'force-cache'})` 重放：

| 时刻 | 结果 |
|---|---|
| app 发出该请求时（Network 事件） | `200 application/json` |
| 稍后重放同一个 URL | **`200 text/html`**（风控页，808 KB） |

⇒ `msToken` / `a_bogus` / `x-secsdk-web-signature` **与请求一一绑定** ⇒
**重放必然失效** ⇒ 想拿 JSON 只能**让 app 自己发**（本轮就是这么做的：只观察，不合成）。

## §2 ⭐ 逐层尝试结果（每一层：怎么试 / 拿到多少 / 为什么 / 还能不能绕）

> 判据：**「拿到多少」用**网格里非页脚作品卡数**与**页面自称总数**对比；
> 「为什么」必须给**机制依据**（DOM 事实 / 请求事实 / 响应头事实），不许写「试了没成」。

### 层① 真实滚动 ＋ 等 XHR ⇒ **拿到 0 条新增**

| 项 | 实测 |
|---|---|
| 怎么试 | CDP `Runtime.evaluate` 注入定时器：把**真实滚动容器** `.parent-route-container.route-scroll-container`（`overflow-y:auto`，`scrollHeight 5940 / clientHeight 757`）的 `scrollTop` 拉到底 **＋ 派发 `WheelEvent(deltaY=1500)`**（两种触发都试），14 步 × 1.8 s；同时监听 `performance` 里的新请求 |
| 拿到多少 | **0 条新增**（滚动前 28 视频 / 8 图文 ⇒ 滚动后 28 / 8，一字不差） |
| 为什么（机制依据） | ① 滚动确实到位：`scrollTop 0 → 5182.5`（= `scrollHeight−clientHeight`）；② 但**滚动期间没有发出任何新的 `aweme/post` 请求**（`performance` 里 `max_cursor>0` 的请求数 = 0）；③ 因为**数据本来就不靠滚动来** —— app 在首屏自己就发了两页（§1.2），网格**没有「加载更多」哨兵节点**（`<ul>` 的 36 个子节点全是作品卡，无 sentinel `<li>`） |
| 还能不能绕 | **不能，也不需要**：既然两页就是 36 条，滚动层是**伪问题**。真正的缺口是选择器（层④） |

> ⚠️ **本层推翻的旧结论**：「网格自身无可滚动容器 ⇒ 滚到底也加载不出更多」——
> 现象对，**归因错**：不是「没有分页」，是「**分页已经在首屏发生完了**」。

### 层② 切「作品 / 合集 / 短剧」各 tab ⇒ **拿到 0 条新作品（且有破坏性）**

| tab | 实测结果 | 机制依据 |
|---|---|---|
| **作品**（默认） | 36 条（28 视频 + 8 图文） | 网格 = app 两页 API 的客户端渲染 |
| **合集** | 2 个合集：「**实验结论**」11.2 万播放 / 更新至 5 集、「**小凌工程**」48.9 万播放 / 更新至 8 集；**但合集卡片里没有 `/video/` `/note/` 链接** ⇒ **0 条新作品** | 合集是**另一个维度**（剧集集合），不是作品列表；合集端点 `/aweme/v1/web/mix/listcollection/` 在首屏已调用（200 application/json） |
| **短剧** | **0 条**：「**该账号还未发布过短剧哦～**」 | 该账号没有短剧作品 ⇒ 这一层**客观上不存在内容** |
| ⚠️ **副作用** | 切到「作品」tab 重新渲染后，网格**从 36 条掉到 21 条**（17 视频 + 4 图文） | tab 切换是**客户端重渲染**：它用 app 内存里的**部分**数据重建网格 ⇒ **切 tab 会丢数据** ⇒ 采集时**必须先抓网格再切 tab** |

⇒ 层② **拿不到新作品**，且**有破坏性**（切 tab 会把已抓到的数据弄少）。

### 层③ `Network.enable` 抓 app 自己的分页请求 ⇒ **拿到 0 条新增，但拿到**决定性的机制证据

| 项 | 实测 |
|---|---|
| 怎么试 | 给 `nt_cdp_exec.py` 加 `--capture-network`（开 `Network.enable` 并**保持同一 CDP 连接**监听；**同一连接**里用 `--capture-script` 驱动页面，避免第二个客户端把监听顶掉 —— 实测 Chrome 一个 page target 同时只允许一个 DevTools 客户端）；顺带加了 `--capture-body`（对匹配的响应调 `Network.getResponseBody`） |
| 拿到多少 | **作品数 0 条新增**；但**抓到了 app 自己的 2 条分页请求**（这是本轮最关键的证据） |
| 机制依据 | 监听 45 s 窗口内，`/aweme/v1/web/*` 共 53 个请求事件；其中作品列表相关：<br>· `GET www.douyin.com/aweme/v1/web/aweme/post/?max_cursor=0&count=18` → **200 application/json**<br>· `GET www-hj.douyin.com/aweme/v1/web/aweme/post/?max_cursor=1789242767000&count=18`（＋ OPTIONS 预检）→ **200 application/json**<br>⇒ **分页确实存在、确实被 app 触发**；**没有第三页**（36 = 2×18 = 页面自称总数）⇒ 这一层**证明「不需要更多页」**，而不是「还能再翻」 |
| 还看到什么 | · `/aweme/v1/web/profile/record/`（作品记录）→ 200 application/json<br>· `/aweme/v1/web/mix/listcollection/`（合集）→ 200 application/json<br>· 跨域的 `www-hj.douyin.com/.../aweme/post/` 回 **`application/octet-stream`**（压缩）<br>· ⚠️ `Network.getResponseBody` 对**跨域**请求返回 `-32000 No resource with given identifier found` ⇒ **响应体只能靠 app 侧观察，拿不到就拿不到**（不合成签名 ⇒ 这条路到此为止） |
| 还能不能绕 | **不能也不必**：分页已被 app 走完；要更多数据只能等平台给（没有第 3 页） |

### 层④ 其它入口 ⇒ **拿到 8 条（正解）＋ 一条独立于限流的备用路**

| 入口 | 实测 | 判定 |
|---|---|---|
| **A. 同一批载荷里的 `/note/`（图文作品）** | 网格 `<ul>` 的 36 个子节点里，**8 个是 `/note/<id>`**（图文：图片 + 文字）。它们的正文/赞数在作品页的 `<meta name="description">` 里**完整可得** | ⭐ **正解**：旧工具只挑 `/video/` ⇒ 这 8 条被**结构性丢弃**。修选择器 ⇒ 28→36 |
| **B. 每条作品自己的页面**（`/video/<id>` 与 `/note/<id>`） | 实测 36/36 全部拿到（正文 + 赞数 + 发布日期 + 作者），例：`/note/7683499731745715290` ⇒ 「小凌在黑暗地方别怕 爸爸很快把你带出来#」，赞 **788**，发布 **20260909** | ⭐ **独立于主页限流的第二条入口**：主页被风控（网格空）时，**作品页照样渲染** |
| **C. 分享页** `www.iesdouyin.com/share/user/<sec_uid>` | **302 跳回**桌面版 `/user/<sec_uid>` ⇒ 同一路由、同一限流 ⇒ **0 条新增** | ❌ 无效 |
| **D. 主页 tab 参数**（`?showSubTab=video` 等） | 只切客户端子 tab，**不换数据源**；切过去网格反而只剩 21 条 | ❌ 无效且有害 |

⇒ **层④拿到 8 条**（A：修正提取器）＋ **一条不依赖主页的备用路**（B）。

## §3 音轨：19/28 → **28/28**（9 条补齐）

| 项 | 实测 |
|---|---|
| 旧结论 | 「缺的 9 条是**页面不产生媒体请求**」 |
| 实测反例 | 那 9 条作品的页面里 `<video>` 挂着 **4 个 `<source>`**，`src` 是**已签好名的 CDN 直链**；`performance` 资源表里**确实没有** `media-audio` / `media-video` 条目（`n=250`，音频 0、视频 0） |
| 机制 | 抖音 web 有**两种播放器路径**：<br>① **MSE 路径**（部分作品）⇒ 资源表里出现 `media-audio-und-mp4a` / `media-video-hvc1` 分片；<br>② **`<source>` 路径**（其余作品）⇒ 资源表里**什么都没有**，但 DOM 里有直链。<br>⇒ 旧工具**只认路径①** ⇒ 那 9 条被判成「页面不产生媒体请求」 |
| 修法 | `nt_douyin_fetch.py` 的取址 JS 现在**两条路径都看**：资源表优先（真音轨 m4a），没有就落到 `<video><source src>`，再按 CDN 主机分类（`-weba.` = 音频轨 / `-web.` = 视频轨），都没有才退到 app 自己的 `/aweme/v1/play/` |
| 顺带修的 | ① **默认不再切移动 UA**（实测：真实桌面 UA 下 `<source>` 直接给直链；切移动 UA 反而多一层 MSE 依赖）—— `--mobile-ua` 保留为显式可选；② 下载前带 `Referer: https://www.douyin.com/`（CDN 无 Referer 返 **403**） |
| 结果 | **28/28 短视频音轨全部拿到**（`ffprobe` 逐条验证都有音频流；74 MB，存 `~/.neotrix/source_corpus/xiaoling-media/`，**素材不进仓、不进晶体**） |
| 图文 8 条 | 按**机制**无媒体轨（图片 + 文字，本就没有音视频）⇒ 报告里标 **SKIP** 且**不计入缺口** |

## §4 采集工具化：**清单驱动 ＋ 幂等 ＋ 逐条一行报告**

> 原则：**扩展既有脚本**（`nt_douyin_capture.py` / `nt_douyin_fetch.py` / `nt_cdp_exec.py`），不新写一套。

### 4.1 三条命令（一条命令 ⇒ 跑完整清单 ⇒ 汇总报告）

```bash
# ① 作品清单（主页网格）：抓作品 + 写清单 + 写逐条一行的报告
python3 plugins/scripts/ops/nt_douyin_capture.py \
  --exec-cmd "python3 plugins/scripts/ops/nt_cdp_exec.py --port 9345" \
  --page-url "https://www.douyin.com/user/<sec_uid>" \
  --manifest docs/architecture/absorption/xiaoling-videos-2026-10-20.json \
  --report   docs/architecture/absorption/xiaoling-workpages-2026-10-21-report.md \
  --queue-only-new          # 只往晶体队列写**新增**作品（重跑不灌重复行）

# ② 元数据补全（作品页）：逐条取 正文/赞数/日期/作者 ⇒ 合并进清单
python3 plugins/scripts/ops/nt_douyin_capture.py \
  --exec-cmd "python3 plugins/scripts/ops/nt_cdp_exec.py --port 9345" \
  --work-pages --manifest <清单> --report <报告>

# ③ 音轨（媒体）：清单驱动 ⇒ 逐条下载 + 逐条一行报告（图文按机制跳过）
python3 plugins/scripts/ops/nt_douyin_fetch.py \
  --exec-cmd "python3 plugins/scripts/ops/nt_cdp_exec.py --port 9345" \
  --manifest <清单> --out-dir ~/.neotrix/source_corpus/xiaoling-media \
  --report <报告> --no-video
```

### 4.2 工具侧新增的能力（每条都有自检 ＋ 变异证据）

| 能力 | 脚本 | 说明 |
|---|---|---|
| `/note/` 图文作品识别 | capture | `extract_aweme_id(href) → (id, kind)`；选择器 `a[href*="/video/"], a[href*="/note/"]` |
| **清单合并（幂等）** | capture | `--manifest` 按 id 合并、只补空缺 ⇒ 重跑**不丢历史、不重复** |
| **队列幂等写入** | capture | 按 `(url, content)` 去重 ＋ `--queue-only-new` ⇒ 重跑**不往晶体灌重复行** |
| **离线报告** | capture | `--work-report-only` ⇒ 报告 = 清单现状，**不联网也复现** |
| **作品页模式** | capture | `--work-pages` ⇒ 独立于主页限流的第二条入口；`--work-ids` 支持 `id:kind` |
| **失败类别可区分** | capture / fetch | 见 §5 |
| **`<source>` 取址** | fetch | 资源表 ＋ `<video><source>` 双路径 |
| **下载幂等** | fetch | 已存在且非空 ⇒ 跳过（断点续采友好） |
| **批量不崩** | fetch | 一条坏数据不许带走整批（`IncompleteRead` 曾把 27 条成果带走 ⇒ 现已单列为 `truncated`） |
| **Network 事件监听** | cdp_exec | `--capture-network` / `--capture-seconds` / `--capture-script` / `--capture-body` |

### 4.3 自检现状（各带变异证据）

| 脚本 | 自检 | 变异证据（摘掉守卫 ⇒ 必须变红） |
|---|---|---|
| `nt_douyin_capture.py` | **14/14** | 去掉 `/note/` 识别 ⇒ 断言「图文作品没被收进清单」变红；去掉 `expect_json=False` ⇒ 作品页模式整体变红（导航返回值是 URL 不是 JSON） |
| `nt_douyin_fetch.py` | **8/8** | 把 `<source>` 分类的 `-weba.` 判据去掉 ⇒ 分类断言变红 |
| `nt_cdp_exec.py` | **5/5** | 把 `network_event_line` 的响应分支删掉 ⇒ 「丢了 content-type（判断 200 但不是 JSON 要靠它）」变红 |

## §5 失败形态清单（**可区分**的错误码 ＋ 文案）

| 码 | 触发条件 | 文案（节选） | 含义 / 下一步 |
|---|---|---|---|
| `风控` | 页面文本含「服务异常，重新 刷新 拉取数据」 | 「页面处于**服务端风控态**……不是选择器失配，重试无效；需换会话或等风控窗口过去」 | **服务端拒绝** ⇒ 换会话 / 等窗口；**重试无用** |
| `risk`（fetch） | 作品页显示服务异常 / 验证 | 「服务端风控（页面显示服务异常/验证）」 | 同上 |
| `网络错` | 执行器连不上 CDP / 端口拒绝 | 「网络错误: [Errno 61] Connection refused」 | **浏览器通道断了** ⇒ 重启浏览器 |
| `通道断`（capture） | 页面目标消失 | 「浏览器目标消失，剩余条目未尝试」⇒ **立即停手**（后面每条都会失败） | 续采：重启浏览器重跑 |
| `no-media` | 页面加载成功但既无资源表条目也无 `<source>` | 「页面里没有媒体地址」 | **取址路径都失配** ⇒ 该作品可能已删/私有 |
| `http` | CDN 非 2xx | 「HTTP 403 @ …」 | 缺 Referer / 链接过期 ⇒ 重取地址 |
| `net` | 连接层失败 | 「网络错误 @ …」 | 重试 |
| `truncated` | CDN 传一半断 | 「下载被截断（CDN 传一半就断）」 | 单条重试（**不许崩整批**） |
| `empty` | 下载 0 字节 | 「下载内容为空」 | 换地址 |
| `解析错` | 执行器 stdout 不是 JSON / 结构不认识 | 「执行器 stdout 不是 JSON: …」 | 执行器契约错 / 页面结构变了 |
| `未预期` | 其它异常 | 「[未预期] …」 | 兜底，**不许带走整批** |
| `note`（跳过） | 清单里 `kind=note` | 「图文作品（/note/）没有媒体轨」 | **机制性跳过**，不计入缺口 |

> ⚠️ 「**风控**」与「**解析错**」必须分开：前者重试**无用**（要换会话/等窗口），
> 后者重试**也可能有用**（页面还没渲染完）。混成一句话 ⇒ 下一个人会去无谓地重试。

## §6 已知缺口与取舍（诚实清单）

### 6.1 已达成的数字

| 指标 | 目标 | 实测 | 差距 |
|---|---|---|---|
| 作品清单 | ≥ 30 / 36 | **36 / 36** | ✅ 无差距（缺口 0） |
| 清单条目完整度 | — | **36/36**（正文 + 赞数 + 发布日期） | ✅ |
| 音轨 | ≥ 24 / 28 | **28 / 28** | ✅ 无差距（图文 8 条按机制无轨） |

### 6.2 仍然存在的限制（不是「再试试」）

1. **平台端的风控是外生变量**：今天 13:00 之后，抖音对这台机器的匿名访问**全面限流**
   （主页网格空、作品页也报「服务异常」）⇒ 采集器**此刻**重跑会拿到 0 条。
   ⇒ 这是**平台的策略**，不是工具能修的；工具侧已经做到的是
   ① **清单驱动 ＋ 幂等**（已取到的不会丢）、② **失败类别可区分**（一眼看出是风控不是结构失配）、
   ③ **离线报告**（清单现状随时可复现）。
2. **作品页的赞数有 5 条缺**：`7682883824216313088` 等 5 条的作品页 meta 描述里**没有**
   「已经收获了 N 个喜欢」那句 ⇒ 赞数取自主页网格的旧值（保留原值，**不猜**）。
3. **`Network.getResponseBody` 对跨域请求拿不到体**（`-32000`）⇒ 本轮**没有**拿到
   `aweme/post` 的 JSON 原文（`aweme_list` 长度、`has_more` 只能从请求参数与渲染结果**反推**）。
   ⇒ 这是**只观察不合成**的必然代价（合成签名就是风控绕过 ⇒ 不做）。
4. **清单里 8 条图文作品没有媒体** ⇒ 若下游需要「音视频语料」，这 8 条**天然缺席**；
   它们的**文字内容**已在清单与晶体摄入行里（当作作品描述，不是音轨）。

### 6.3 ⛔ 明确**不做**的事（要登录态 / 要风控 ⇒ 不做）

| 不做的事 | 理由 | 替代路径（已落地） |
|---|---|---|
| **用登录态采集**（用户的抖音登录 / 代扫码） | 用户 2026-10-21 明示「别再登陆抖音了」；本仓纪律也不代用户登录第三方账号 | 匿名公开页已能拿全 **36/36** |
| **合成 `a_bogus` / `x-secsdk-web-signature` / `msToken`** | 签名逆向 = 风控绕过 ⇒ 平台授权范畴之外 | **只观察 app 自己发的请求**（Network 事件）⇒ 已拿到决定性机制证据 |
| **指纹伪装**（把 headless 伪装成桌面） | 同上 | **直接用非 headless 的真实 Chrome**（§1.3）—— 这是**换客户端**，不是伪装 |
| **过验证码 / 打 verify 中心** | 同上 | 无（本次也**没遇到**需要过验证码的场景：风控是「返回 HTML 验证页」，不是要人点） |

### 6.4 本轮**踩到并修掉**的坑（值得留给下一个人）

| 坑 | 症状 | 修法 |
|---|---|---|
| 提取器只认 `/video/` | 36 条里漏 8 条 | `extract_aweme_id` + 双形态选择器 |
| 音轨只认资源表 | 9 条判成「无媒体请求」 | 取址 JS 加 `<video><source>` 路径 |
| 导航 JS 的返回值不是 JSON | `location.href = …` 返回 URL ⇒ 按 JSON 解析直接抛错 ⇒ **永远走不到下一步** | `run_js(..., expect_json=False)` |
| headless UA 触发风控 | 网格空 ⇒ 误判「平台不返回」 | 用非 headless Chrome；并把「风控」单列失败类别 |
| `IncompleteRead` 未捕获 | **一条坏数据带走 27 条成果**（且报告没写出来） | 捕获 `http.client.HTTPException` ⇒ `truncated`；主循环兜底 `except Exception` |
| 切 tab 会丢数据 | 36 → 21 | 先抓网格再切 tab（层② 记录在案） |
| 陈旧 `SingletonLock` | Chrome 直接 Abort（"Failed to create ProcessSingleton"）⇒ 看起来像「浏览器莫名死掉」 | 启动前在**无进程占用**时清锁 |
| 环境回收后台进程 | 浏览器在命令之间被杀 ⇒ 看起来像「平台限流」 | 起浏览器 + 干活 + 收摊**放同一条命令**里；采集器**幂等** ⇒ 重跑不丢 |

## §7 产物清单

| 产物 | 位置 | 说明 |
|---|---|---|
| 作品清单（**36/36**） | `docs/architecture/absorption/xiaoling-videos-2026-10-20.json` | 仓内唯一真源；36 条 = 28 视频 + 8 图文，每条含 正文/赞数/发布日期/作者；`missing: 0` |
| 作品页元数据报告 | `docs/architecture/absorption/xiaoling-workpages-2026-10-21-report.md` | 逐条一行 ＋ 汇总（**可离线复现**：`--work-report-only`） |
| 音轨采集报告 | `docs/architecture/absorption/xiaoling-audio-2026-10-21-report.md` | 逐条一行 ＋ 缺口行（28/28，图文 8 条 SKIP） |
| 音轨**素材** | `~/.neotrix/source_corpus/xiaoling-media/`（28 个 `.m4a`，74 MB） | ⛔ **不进仓、不进晶体**（素材层）；晶体只进**精华**（`--essence` 通道） |
| 原始转写 | `~/.neotrix/source_corpus/douyin_transcripts.jsonl`（既有，20 行） | ⛔ 素材，不进晶体 |
| 工具 | `plugins/scripts/ops/nt_douyin_capture.py` / `nt_douyin_fetch.py` / `nt_cdp_exec.py` | 见 §4.2 |

## §8 参考

- `CREATOR-CORPUS-AND-GROWTH-CHAIN-2026-10-20.md`（上一窗：28/36 ＋ 创作者自己的成长链）
- `DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md`（四层机制模型：指纹/令牌/签名/会话）
- `BLOCKERS-2026-10-20.md` §9（阻塞点解剖：挑战 / 预热 / 渲染 / 播放 / 详情）
- `DISTILLATION-2026-10-20.md`（19 条 ASR → 16 条精华进晶体）
- `docs/architecture/lessons/LESSONS-2026-10-21-blocked-is-a-tool-defect.md`（R1–R8 反射）
- `docs/architecture/lessons/LESSONS-2026-10-21-parallel-round.md`（本轮同题窗的「不登录」边界）


## 证据

- 落点：plugins/scripts/ops/nt_douyin_capture.py:1
- 落点：plugins/scripts/ops/nt_cdp_exec.py:1
- 落点：docs/architecture/absorption/xiaoling-videos-2026-10-20.json:1
- 落点：docs/architecture/absorption/xiaoling-workpages-2026-10-21-report.md:1
- 落点：plugins/scripts/ops/nt_douyin_fetch.py:1
- 落点：docs/architecture/absorption/xiaoling-audio-2026-10-21-report.md:1
- 参考 https://github.com/neo-trixs/NeoTrix
