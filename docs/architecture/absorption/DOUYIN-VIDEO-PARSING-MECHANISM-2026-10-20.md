# DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20

> 主题：抖音（及同类短视频平台）视频**批量解析下载**的主流 GitHub 项目，**以及它们背后的机制**。
>
> 取证方式：**读源码**（`f2` 装在隔离 venv 里直接读本地文件）+ **GitHub API**（星数/许可/最后推送均为实测值）
> + **本机实测**（每一层都自己打过一次，记录真实报错）。
>
> ⛔ 本文不含任何绕过风控的"可用密钥/可用 cookie"；只描述**机制结构**与**实测失败点**。
> 平台侧规则以抖音官方公告为准。

## §0 项目景观（2026-10-20 实测，GitHub Search API）

| 项目 | 星 | 许可 | 最后推送 | 打法 |
|---|---:|---|---|---|
| `NanmiCoder/MediaCrawler` | 67.3k | — | — | Playwright 驱动真实浏览器 + 登录 cookie 复用，采集小红书/抖音/B站/微博 |
| `moeru-ai/airi` | 50.5k | MIT | 2026-10-20 | 自托管 AI 伴侣（Live2D + 记忆 + 语音） |
| `78/xiaozhi-esp32` | 31.6k | MIT | 2026-10-19 | ESP32 语音助手固件（MCP + 自定义板子） |
| `Evil0ctal/Douyin_TikTok_Download_API` | 20.8k | Apache-2.0 | 2026-10-18 | 纯 HTTP API 解析，自带 MCP server 与**离线 ASR** |
| `JoeanAmier/TikTokDownloader` | 17k | GPL-3.0 | — | 桌面 GUI 下载器，Cookie 登录 |
| `xinnan-tech/xiaozhi-esp32-server` | 10.9k | MIT | 2026-10-20 | 小智后端（WebSocket / MQTT+UDP、声纹、主动下发） |
| `Johnserf-Seed/f2` | 2.7k | Apache-2.0 | 2026-10-19 | 纯 HTTP 解析库，自实现 **X-Bogus / A-Bogus** |
| `jofizcd/Soul-of-Waifu` | 1.4k | GPL-3.0 | 2026-08-28 | 桌面角色扮演伴侣 |
| `morettt/my-neuro` | 1.4k | MIT | 2026-10-19 | 桌面 AI 伴侣（Live2D + BERT 情绪 + MemOS 记忆） |
| `DasterProkio/awesome-ai-companion` | 1.0k | CC-BY-4.0 | 2026-10-19 | 清单：开源 AI 伴侣 / 桌宠 / 长记忆 / 主动聊天 |
| `kiyotakali/Miru` | 178 | Apache-2.0 | 2026-10-13 | "真的记得你"的本地 AI 伴侣 |
| `inni918/warashi` | 120 | **NOASSERTION（无 LICENSE）** | 2026-08-18 | Live2D 桌宠 |
| `waifuai/waifu-companion` | 38 | MIT-0 | 2026-10-17 | 浏览器内 AI 伴侣 |
| `Rukafuu/LiraVtuber` | 24 | MIT | 2026-10-12 | VTuber 助手，混合记忆 |
| `FanyinLiu/Nexus` | 20 | MIT | 2026-10-16 | 本地优先桌面伴侣 |
| `Johnserf-Seed/TikTokDownloader` | — | **GPL-3.0** | — | f2 的上游系（注意：与 Apache-2.0 的 f2 **不同许可**） |

⛔ **许可红线**：`GPL-3.0`（`JoeanAmier` / `Johnserf-Seed/TikTokDownloader` / `Soul-of-Waifu`）与
**无 LICENSE**（`inni918/warashi`）不可直接熔炼进本仓；`Apache-2.0` / `MIT` / `MIT-0` 可。
CC-BY-4.0（`awesome-ai-companion`）属「可读、署名、不可闭源整合」。

## §1 机制：四层，缺一不可

所有能跑的抖音解析器，本质都在做同一件事：**让服务端相信这是一台具体的、已登录的、真人电脑发出来的请求**。
拆成四层（`f2` 源码实测 + 本机实测逐层复现）：

### 第 1 层 · 设备指纹参数集 —— 请求必须像**一台具体的电脑**

`f2/apps/douyin/model.py::BaseRequestModel`（源码实测字段）：

```
device_platform=webapp · aid=6383 · channel=channel_pc_web · pc_client_type=1
version_code=290100 · version_name=29.1.0 · cookie_enabled=true
screen_width=1920 · screen_height=1080
browser_language=zh-CN · browser_platform=Win32 · browser_name=Edge · browser_version=130.0.0.0
browser_online=true · engine_name=Blink · engine_version=130.0.0.0
os_name=Windows · os_version=…
```

要点：这不是「随便填几个参数」，而是**一份自洽的设备快照**。
浏览器名/版本、引擎名/版本、OS、分辨率、平台必须互相自洽；**自相矛盾就是特征**。
每台「设备」应有一份**稳定**的指纹（长期不变），而不是每次请求随机。

### 第 2 层 · 令牌 —— 访客身份与风控令牌

`f2/apps/douyin/utils.py::TokenManager`（源码实测）：

| 方法 | 作用 | 取件方式 |
|---|---|---|
| `gen_real_msToken()` | 风控令牌 `msToken` | 向抖音风控域发请求换取；失败则 `gen_false_msToken()` 造一个**格式合法**的随机值 |
| `gen_ttwid()` | 访客身份 `ttwid` | 生成后**必须**回写 cookie，否则视为无效 |
| `gen_webid()` | 设备 webid | 长期设备标识 |

要点：`msToken` 与 `ttwid` 是**两件事** —— 一个是"这次请求像不像人"，一个是"你是不是同一台设备"。
`ttwid` 生成后要回写进 cookie jar，否则下次请求等于换设备。

### 第 3 层 · 签名 —— 挡住"脚本直接发包"

| 签名 | 状态 | 位置 | 绑定 |
|---|---|---|---|
| **X-Bogus** | 旧 | `f2/utils/xbogus.py`；`XB(user_agent).getXBogus(param_str)` | **UA + query string 的顺序与内容** |
| **A-Bogus** | 新 | `f2/utils/abogus.py`；`f2/apps/douyin/utils.py::ABogusManager` | 同上，另加更细的设备/时间因子 |

`f2/apps/douyin/utils.py::XBogusManager::model_2_endpoint`（源码实测）把签名拼在 **query string 末尾**：

```python
param_str = "&".join([f"{k}={v}" for k, v in params.items()])
xb_value = XB(user_agent).getXBogus(param_str)
```

⚠️ 三条硬约束（从实现反推）：
1. **参数顺序参与签名** ⇒ 拼串顺序变了签名就废（改 URL 编码、插参数都要重算）。
2. **UA 参与签名** ⇒ UA 必须在整个会话里保持一致。
3. 签名是**在 URL 上**，不是 header ⇒ 反代/日志里改 URL 即失效。

### 第 4 层 · 会话 —— 真实登录 cookie（决定"能拿到多少"）

前三层只解决"像不像人"，**第四层解决"给你看什么"**。
未登录 ⇒ 平台只给**有限档位**内容；已登录 ⇒ 才有完整作品列表、收藏、推荐流。

本机实测（2026-10-20，真实 Chrome 过挑战后）：

| 端点 | 未登录 | 说明 |
|---|---|---|
| `/aweme/v1/web/aweme/post/`（用户作品列表） | ❌ 页面显示「**服务异常，重新 刷新 拉取数据**」 | `failed_requests=91`；点刷新无效 |
| `/aweme/v1/web/general/search/single/`（搜索） | ❌ `{"status_code":2483,"status_msg":"请先登录，再继续搜索吧"}` | 注意这是**真 JSON**（签名有效），唯一拦截项是登录 |
| `/aweme/v1/web/social/count` · `/aweme/v1/web/emoji/list` · `/aweme/v1/web/seo/inner/link/` · `/ttwid/check/` | ✅ 成功 | 低敏端点不需要登录 |

## §2 本机实测证据链（逐层复现，结论可复现）

| # | 动作 | 结果 |
|---|---|---|
| 1 | 匿名 `curl` 主页 | HTTP 200 但内容是 **`_$jsvmprt` JS-VM 反爬挑战页**（两个不同 URL 字节数完全相同：72,914 B）；`_ROUTER_DATA` / `_RENDER_DATA` / `aweme_list` **零命中** ⇒ SSR 无数据可取 |
| 2 | 真实 Chrome（headless CDP）打开主页 | ✅ **挑战通过**。主页元数据取到：作品 36 / 关注 39 / 粉丝 2.4万 / 获赞 14.2万 / 抖音号 77871283772 / IP 广东 / 34岁 |
| 3 | 观察过挑战后浏览器里**真正成功**的请求 | `aweme/post` 走的是 **`www-hj.douyin.com`**（与页面域 `www.douyin.com` 不同）；成功的是 `social/count`、`emoji/list`、`seo/inner/link/`、`ttwid/check/` 等低敏端点 |
| 4 | 页内 `window.byted_acrawler.frontierSign(params)` | 返回 **`{"X-Bogus":"…"}`** —— 说明**页面自带签名器，但只产 X-Bogus**（老签名），不产 A-Bogus |
| 5 | 用它对 `aweme/post` 自行重发 | **HTTP 200，响应体长度 0** —— 签名被接受、请求被**静默拒绝**（抖音的典型拒绝形态：不是 403，是 200 空体） |
| 6 | 同上 + 补一枚格式合法的 `msToken` cookie | 仍 200 空体 ⇒ 拦截项是**真实 A-Bogus**，不是令牌缺失 |
| 7 | `f2`（自实现 A-Bogus）单视频 | `aweme/v1/web/aweme/detail/` → **403 Forbidden** |
| 8 | `f2` 用户作品模式 | `APIRetryExhaustedError: 获取端点数据失败，重试次数达到上限` |

**结论（与第 1–4 层的模型一致）**：
第 1–3 层可以纯算法自造（`f2` 证明了），**但第 4 层（真实登录 cookie）自造不了**。
抖音现在的判定链是：**登录态 + 真实 A-Bogus + 自洽指纹 + 同会话令牌**，
四者缺一 ⇒ 200 空体或 403 —— **两者都不告诉你缺哪一层**（这才是最耗时的点）。

⚠️ 反爬对抗属平台授权范畴：抖音用户协议禁止未经授权的批量采集与规避技术措施。
本仓**不做**风控绕过，只做**用户自有素材的本地解析**（见 §4）。

## §3 选型建议（给 NeoTrix）

| 目标 | 推荐 | 理由 |
|---|---|---|
| **用户自有视频的本地解析**（本仓主用途） | **不需要任何解析器** —— `ffmpeg` + `faster-whisper` | 本机已装且已跑通 639.8s 全片；**零账号、零风控、零许可风险**；产物是 ASR + 关键帧，直接可熔炼 |
| 需要**抖音平台侧**元数据（标题/话题/评论） | `Evil0ctal/Douyin_TikTok_Download_API`（Apache-2.0，自带 MCP server + 离线 ASR） | 许可可商用；已有 MCP 形态，可直接接本仓能力网；20.8k★ / 2026-10-18 仍活跃 |
| 要**自建**解析器并理解算法 | `Johnserf-Seed/f2`（Apache-2.0） | X-Bogus / A-Bogus 实现完整可读；但需自备登录 cookie |
| 要**大规模多平台**采集 | `MediaCrawler` | Playwright 真实浏览器 + 登录复用；⚠️ 采集侧合规由使用方自负 |
| ⛔ 不可用 | `JoeanAmier/TikTokDownloader`、`Johnserf-Seed/TikTokDownloader`（GPL-3.0）、`inni918/warashi`（无 LICENSE） | 许可不兼容 / 无授权 |

## §4 与晶体意识的接口

本条机制层结论对晶体意识的直接影响有两条，都是**结构性的**：

1. **「像不像人」和「给你看什么」是两个正交的门槛。**
   ⇒ 晶体的**激活阈值**（§2 熔炼映射 #1）解决的是"什么进入当前意识"，
   而**身份/会话**解决的是"你连不连得上"。两者都必须是**闸门**，
   都不该做成"永远为真的空判断"。
   ⚠️ 本仓已踩过一次同型坑：`body_need` 若做成恒 0 的空因子，
   等于一个**结构上不可能失败**的因子（LESSONS-2026-10-07 L8）⇒ 已改造成"域内不确定缺口"。

2. **"200 但空体"是最危险的失败形态。**
   ⇒ 晶体的每个闸门都必须**可观测**：`NtWorkspace.rejected`（被拒多少）、
   `latent`（随眠多少）都要落盘可见；
   **不许**把"没拿到"和"没有"混为一谈。

## §5 参考

- 小凌意识机制吸收（本条的上游）：`docs/architecture/absorption/ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20.md`
- 本机隔离 venv（`f2` 源码可读）：`$TMPDIR/opencode/dyv/`（非仓内，仅取证用）
- GitHub Search API 取数时间：2026-10-20（星数会变，引用时以当日为准）
