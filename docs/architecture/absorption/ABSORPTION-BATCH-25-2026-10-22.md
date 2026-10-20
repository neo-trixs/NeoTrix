# 吸收批次 25（2026-10-22）：neotrix 运行环境伪装 + 四池融合匿名池

> 用户需求：无论是网络还是系统终端对外，时刻进行随机身份切换，保证 neotrix 运行环境的不确定性。
> 默认走 URL-only 熔炼（NTS-B10.1）：**零克隆，只读 raw + GitHub API 元数据 + `git ls-remote` 钉版**。

---

## §0 吸收声明与范围

**本批新增（无重复源）**：
| 源 | 钉版（2026-10-22） | 许可（raw 实读） | 元数据 | 落点 |
|---|---|---|---|---|
| `daijro/camoufox` | `d8c7acdaa8c493b36f4385b55b205992fa54e5f0` | **MPL-2.0** | 12,710★ · Python · pushed `2026-10-21T09:21:09Z` | `docs/` 引用思想（反检测浏览器），不转代码 |
| `daijro/browserforge` | `a8b798f37460d1dd02aea33f80c83647913a1bbd` | **Apache-2.0** | 1,278★ · Python · pushed `2026-08-29T06:38:25Z` | `anonymity_pool.rs` DeviceEntry/coherence |
| `lexiforest/curl_cffi` | `27794c9ed863884cf34aa8cfd88859e6ab08cb67` | **MIT** | 6,759★ · Python · pushed `2026-10-21T12:24:58Z` | TLS/JA3/impersonate 目标参考 |
| `apify/fingerprint-suite` | `78fa5c2bc85d6a32706fecbfc2a4fb2a11ff4a78` | **Apache-2.0** | 2,633★ · TypeScript · pushed `2026-10-21T13:43:44Z` | header/fingerprint 三层参考 |
| `jhao104/proxy_pool` | `9cc0cad4c47e84e34aaec2eead099421960dcd07` | **MIT** | 23,764★ · Python · pushed `2026-06-15T14:36:35Z` | 匿名等级 elite/anonymous/transparent |

**归类**：**1×B（主提名：四池融合匿名池）+ 4×C（对照/记录）**。0 跨层接线；仅在 `nt_shield_stealth_net`（L3 偏移，feature `stealth-net`）内新增/改代码，不跨层。

**格局**：
- **强化（主提名）**：`neotrix-core/src/l3_embodiment/nt_shield/nt_shield_stealth_net/` 新增 `terminal.rs`（终端伪装）、`anonymity_pool.rs`（四池融合匿名池）、改造 `camouflage_runtime.rs`（融合轮转）+`pool_types.rs`（ProxyNode 增加匿名等级）；`mod.rs`+`l1_facade.rs` re-export。
- **对照（4×C）**：上游源分别为 Python/TypeScript，主体语言不同；仅取「匿名等级分级、贝叶斯/生成网络指纹、三层 header/fingerprint/injector、TLS impersonate、代理 scoring」四种机制，**不引入其依赖**（不装 playwright/selenium/chromedriver，不改 Cargo default-features）。

**记录纪律（B10.4）**：`jhao104/proxy_pool` GitHub API 返回 `spdx_id = MIT`；`daijro/camoufox` MPL-2.0（copyleft，仅取思想不转代码）；`daijro/browserforge`/`apify/fingerprint-suite` Apache-2.0；`lexiforest/curl_cffi` MIT。无 NOASSERTION 源。

---

## §1 外部引文（证据段）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `daijro/camoufox` | README.md | "Camoufox is an open source anti-detect browser built for webscraping & AI agents" | MPL-2.0 | 仅思想参考，未引入代码 | INFERRED |
| E2 | `daijro/browserforge` | `browserforge/headers/generator.py:55` | `HeaderGenerator` 生成基于贝叶斯网络的浏览器指纹 (UA/OS/设备/语言/HTTP 版本) | Apache-2.0 | `anonymity_pool.rs:100` DeviceEntry::new_random + `coherence_with` | EXTRACTED |
| E3 | `daijro/browserforge` | `browserforge/fingerprints/generator.py` | `Fingerprint` dataclass：screen/navigator/headers/videoCard/pluginsData/fonts 等 | Apache-2.0 | `anonymity_pool.rs` FusedIdentity/DeviceEntry | EXTRACTED |
| E4 | `lexiforest/curl_cffi` | `curl_cffi/requests/impersonate.py:26` | BrowserTypeLiteral 含 chrome99…152 / edge99/101 / safari153…270 / firefox / tor，DEFAULT_CHROME=chrome152 | MIT | TLS 目标列表仅做文档对照，未接线 | PROSE-ONLY |
| E5 | `apify/fingerprint-suite` | README.md | `fingerprint-suite` = header-generator + fingerprint-generator + fingerprint-injector 三层 | Apache-2.0 | `camouflage_runtime.rs` rotate_fused：设备指纹 + 语言头注入 HTTP 客户端 | EXTRACTED |
| E6 | `jhao104/proxy_pool` | `helper/proxy.py:25` | Proxy 对象含 `region/anonymous/source/https`，匿名分级 elite/anonymous/transparent | MIT | `pool_types.rs:78` ProxyNode.anonymity；`anonymity_pool.rs:30` AnonymityTier | EXTRACTED |

**全部仓内落点文件存在**（`git show HEAD:<path>` 核实），`file:line` 取仓内路径，满足 `nt_absorption_evidence_gate` 判据 ①②③。

---

## §2 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `daijro/camoufox` | 反检测浏览器（Playwright fork，对抗 bot mitigation） | neotrix 仅用纯 Rust reqstead 做 header 级伪装，不接入浏览器自动化（`nt_shield_stealth_net` 系需 chromiumoxide，受 feature 门控） | C（对照） | 不引入浏览器；采用 `camouflage_runtime` 的 header+TLS 轮转 |
| `daijro/browserforge` | 贝叶斯生成网络按真实流量频率生成指纹；约 0.1ms | `SystemFingerprintGenerator`（现有） + `DeviceEntry::new_random`；沿用 `rand` 高斯/均匀抽样 | B（提名） | `anonymity_pool.rs` DeviceEntry + `coherence` |
| `lexiforest/curl_cffi` | TLS/JA3/HTTP2 impersonate 目标列表（chrome152/safari270 等） | 现有 `TlsVariant`/`H2SettingsProfile` + `ComboArm`（bandit），未加 impersonate 绑定 | C（记录） | 文档对照，不改 Cargo（避免 native 依赖） |
| `apify/fingerprint-suite` | header-generator + fingerprint-generator + injector 三层 | `SystemFingerprintGenerator::to_headers` + `build_headers`（nt_shield_comm） + `set_extra_headers`/`set_system_fingerprint`（StealthHttpClient） | C（对照） | 现有三层已覆盖，新增 `rotate_fused` 统一注入 |
| `jhao104/proxy_pool` | Proxy 匿名等级 elite/anonymous/transparent + Redis hash 存储 + scoring | `ProxyNode.anonymity`（新增） + `FusionPool.score()`（proxy score × coherence × anonymity weight） | B（主提名） | `pool_types.rs`+`anonymity_pool.rs` |

---

## §3 本批核心能力

### 3.1 系统终端伪装（`terminal.rs`）
- `TerminalCamouflage`：随机抽样 USER/HOST/HOME/CWD/LANG/TZ/SHELL/TERM/PATH/PWD/USERNAME/进程名，每 `new()`/`rotate()` 重新抽样，保证对外终端身份不确定性。
- `CamouflagedCommand`：封装 `std::process::Command`，注入伪装环境，在 `spawn`/`output`/`status` 前追加高斯时序抖动（钳位到契约区间 [0.05, 2.0]s）。
- `strip_value()`：剥离环境变量值中的 `nt_`/`neotrix`/`NEOTRIX` 内部标识、UUID-like、/Users/<name>/ 泄露。
- 纯 Rust，无 `unsafe`，无 shell 依赖（抖动用 `std::thread::sleep` / tokio::time::sleep）。

### 3.2 持续伪装运行时（`camouflage_runtime.rs`）
- `CamouflageRuntime`：后台 Tokio 任务，按六个网络域（HttpHeaders/TlsFingerprint/ProxyChain/SourceIp/TorCircuit/TimingPattern）独立 Gaussian 间隔轮转网络身份，并独立相位轮转终端身份。
- `start_continuous_camouflage(client, coordinator)`：一站式入口，将 coordinator 注册到 `StealthHttpClient` 并启动后台循环；返回 `(runtime, join_handle)`；`abort` 即停止。

### 3.3 四池融合匿名池（`anonymity_pool.rs`，主提名）
- 四池：ProxyPool（反代理池）/IpPool/DevicePool/GeoPool，各自独立采样。
- `FusionPool::fuse_one()`：一次性从四池抽样，合并为 `FusedIdentity`（proxy + ip + device + geo + terminal），并做一致性校验（geo region vs ip country，geo tz vs ip tz，匿名等级取最低）。
- 匿名等级 `AnonymityTier`：Elite / Anonymous / Transparent；代理 scoring 含匿名权重（elite ×2.0 / anonymous ×1.0 / transparent ×0.3）。
- `FusedIdentity.to_headers()`：设备指纹 + 地理语言 + 匿名等级头，注入 HTTP 客户端。
- `CamouflageRuntime::rotate_fused()`：融合轮转，一次性切换代理出口/源 IP/设备指纹/地理语言/终端身份，保证同一时刻对外呈现的是**同一个真实用户**的所有特征（避免单轴轮转导致 UA/语言/出口 IP 互相矛盾）。

---

## §4 落点与接线

| 文件 | 新增/改动 | 职责 |
|---|---|---|
| `nt_shield_stealth_net/terminal.rs` | 新增 | 终端伪装 |
| `nt_shield_stealth_net/anonymity_pool.rs` | 新增 | 四池融合匿名池 |
| `nt_shield_stealth_net/camouflage_runtime.rs` | 改造 | 融合轮转，四池 + 终端同步 |
| `nt_shield_stealth_net/pool_types.rs` | 改动 | `ProxyNode.anonymity` 字段 |
| `nt_shield_stealth_net/mod.rs` | 改动 | 声明 `terminal`、`camouflage_runtime`、`anonymity_pool`；re-export |
| `l2_perception/nt_world/l1_facade.rs` | 改动 | re-export `CamouflagedCommand`、`TerminalCamouflage`（L2→L3 sanctioned channel） |

跨层引用：`l1_facade` 是 L2 的 facade，消费方经本层门面调用，不直引 `l3_embodiment`，符合 §4.2 分层门规范。

---

## §5 单元测试（内联）

- `terminal.rs`：终端随机性、rotate 变化、env 设置、strip_value 内部标识/UUID/路径剥离、抖动边界、CamouflagedCommand 参数/环境。
- `anonymity_pool.rs`：匿名等级解析/权重、空池融合、batch 融合、从代理构建、validate 不 panic、score ≥0、to_headers 含 Accept-Language、best 排序。
- `camouflage_runtime.rs`：rotate_once 改变终端身份、轮转终端改变 env、start_continuous_camouflage 接线 coordinator。

**注意**：`cargo test -p neotrix --lib` 因工作树中 `crates/neotrix-gateway`（另一窗口 WIP，未被本批触碰）存在 29 个预编译错误而无法全量编译；`terminal.rs`、`anonymity_pool.rs`、`camouflage_runtime.rs`、`pool_types.rs`、`mod.rs`、`l1_facade.rs` 在 `cargo check` 中**不产生任何错误引用**。待 gateway 窗口解决其 WIP 后，本模块即可通过 `cargo test -p neotrix --lib nt_shield_stealth_net` 验证。

---

## §6 接下来（由本窗口不触碰）

1. 等待另一窗口修复 `crates/neotrix-gateway` 预编译错误（`AtomicU64: Clone`、`MemberState` 索引等）。
2. 干净检出后运行 `cargo test -p neotrix --lib nt_shield_stealth_net`。
3. 生产接入：调用方经 `l1_facade::{TerminalCamouflage, CamouflagedCommand}` 构造已伪装终端命令；经 `start_continuous_camouflage(client, coord)` 启动持续网络+终端身份轮转。

---

*本批结束，台账三件套（repos.csv +5 · LICENSES.md · `.neotrix/absorption-audited.json`）待 `TODO.yml` 静默后由下一窗登记（同文件不要两个窗口并行改）。*
