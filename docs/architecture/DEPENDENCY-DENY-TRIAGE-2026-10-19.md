# 依赖审计逐项评审（cargo-deny）— 2026-10-19

> **任务**：TODO `cargo-audit-findings-triage`（2026-10-18 立项口径：22 vuln + 9 unmaintained + 5 wildcard）。
> **证据口径**：全部数字为 2026-10-19 实测。**CI 等效 = `cargo deny --all-features check`**（`deny.yml` 的
> `arguments: --all-features`）；**干净基线 = `git worktree add --detach <tmp> HEAD`** 上跑的同一命令
> （⚠️ 主工作树不是可信地面真相；基线提交 `ea446b179`）。
> **纪律**：不向 `deny.toml` 的 `ignore = []` 加抑制项（掩真）；`advisories` 在 CI 是 `continue-on-error`（非门），
> `bans licenses sources` 是**硬门** —— 本轮把硬门从红转绿。

## 1. 结果摘要（before → after，均为 `--all-features`）

| 面 | before（洁净基线） | 第一轮后 | 第二轮后（§8） | 第三轮后（§10） | 第四轮后（§11） | 第五轮后（§12） | **第六轮后（§13）** |
|---|---|---|---|---|---|---|---|
| **bans（wildcards）** | **FAILED — 6** | **ok — 0** | **ok — 0** | **ok — 0** | **ok — 0** | **ok — 0** | **ok — 0** |
| advisories 块 | **71**（59 vuln + 12 unmaintained） | **63**（52 + 11） | **54**（44 + 10） | **49（39 vuln + 10 unmaintained + 0 wildcard）** | **48（39 vuln + 9 unmaintained + 0 wildcard）** | **40（31 vuln + 9 unmaintained + 0 wildcard）** | **39（31 vuln + 8 unmaintained + 0 wildcard）** |
| licenses / sources | ok | ok | ok（+1 条 `no-license-field` 警告：fuchsia-cprng，跨平台目标依赖所致，非新增、非阻断） | ok（同上） | ok（同上） | ok（同上） | ok（同上） |
| `rc` | 3 | 1 | 1（仅 advisories 非空） | 1（仅 advisories 非空；bans / licenses / sources 全 ok） | 1（同上） | 1（同上） | 1（同上） |

⚠️ **口径差备忘**：默认 feature 跑（无 `--all-features`）下 sandbox/self-update 簇不可见
（本轮实测 before=22 vuln + 9 unmaintained + 5 wildcard；all-features before=59+12+6）。
⚠️ **flag 位置**：cargo-deny 0.20.2 的 `--all-features` 是**顶层全局选项**：
`cargo deny --all-features check`（写成 `cargo deny check --all-features` 会 rc=2 用法错）。

## 2. 已清（9 项配对；因 bincode 换版接手，净 −8 块）

| crate | advisory | 类型 | 修法（本窗落地） |
|---|---|---|---|
| ed25519-dalek 1.0.1 | RUSTSEC-2022-0093 | vuln | 升 2.2.0；三文件迁移（`updater_signing.rs` / `nt_identity.rs` / `nt_chat_crypto.rs`）；features `["rand","legacy_compatibility"]`→`["rand_core"]` |
| curve25519-dalek 3.2.0 | RUSTSEC-2024-0344 | vuln | 随 ed25519 2.2 离树（唯一宿主即 ed25519 1.0.1） |
| noyalib 0.0.24 | RUSTSEC-2026-0333 | vuln | 升 0.0.58；`nt_dsh_adapter.rs` 走 noyalib compat；workspace + neotrix-core 撤直引 `serde_yaml` |
| rustls 0.23.45 | RUSTSEC-2026-0346/0347/0348/0349 | vuln ×4 | 锁升 0.23.46（`cargo update -p rustls@0.23.45`，hyper-rustls/reqwest 链） |
| instant 0.1.13 | RUSTSEC-2024-0384 | unmaintained | notify 7→8（instant 整链离树；notify-types 1→2；inotify 0.10→0.11） |
| bincode 1.3.3 | RUSTSEC-2025-0141 | unmaintained | 直引升 2.0.1（`bincode::serde` + `config::legacy()` 保 1.x 线格式兼容）＋ 删 build-dep `uniffi 0.28`（`build.rs` 不调用它，系历史遗留）⇒ 1.3.3 离树。⚠️ 2.0.1 **同被该 advisory 覆盖**（bincode 全系停维）⇒ 此条清的是**链**不是账，见 §5 |
| uniffi 0.28.3 | （拖 bincode 1.3.3 进 build 图） | — | optional dep 升 **0.29.5**（probe 实证 0.29 已脱 bincode）；`ios-bridge` 宏面经 `cargo check --features ios-bridge` rc=0 实证兼容 |

## 3. 本轮树面改动（文件级）

- **6 个宿主 manifest 加 `publish = false`**：`neotrix-core` · `crates/neotrix-neobot` · `crates/neotrix-types` ·
  `crates/nt-computer-cdp` · `crates/nt-neocode-rules` · `crates/nt-core-capability-tree`
  （deny `allow-wildcard-paths` 对 path/git 依赖豁免的前提 = 非发布 crate；`holon` git 依赖即触发点）。
- **版本**：`neotrix-core/Cargo.toml`（bincode 2+serde / indicatif 0.18 / notify 8 / noyalib 0.0.58 /
  ed25519-dalek 2.2+rand_core / uniffi 0.29、删 `[build-dependencies] uniffi`、删 serde_yaml）、
  `crates/neotrix-neobot/Cargo.toml`（ed25519-dalek 2.2）、workspace `Cargo.toml`（删 `serde_yaml = "0.9.34"`）。
- **代码**：`updater_signing.rs`（SigningKey/VerifyingKey 迁移 5 处）、`nt_identity.rs`（11 处；字段
  `keypair`→`signing_key`、公钥由 `verifying_key()` 派生、测试同步）、`nt_chat_crypto.rs`
  （`Signature::from_bytes` 数组化）、`save.rs`（bincode 2 `config::legacy()` ×3）、
  `nt_dsh_adapter.rs`（serde_yaml→noyalib compat）。
- **Cargo.lock** 重解析：rustls 0.23.46 · ed25519-dalek 2.2.0 · uniffi 0.29.5 · notify 8.2.0 ·
  noyalib 0.0.58 · bincode 2.0.1；离树：curve25519-dalek 3.2.0 · rand 0.7 链 · bincode 1.3.3 · instant。

## 4. 验证链（本窗）

| 步骤 | 命令 | 结果 |
|---|---|---|
| check1 | `cargo check --all-targets -p neotrix -p neotrix-neobot` | **rc=0**（3m17s） |
| check2 | `cargo check -p neotrix --features ios-bridge --lib --bin uniffi-bindgen` | **rc=0**（uniffi 0.29 宏兼容） |
| 测试（neobot） | `cargo test -p neotrix-neobot` | **rc=0**：1149+15+1+2+1 passed / 0 failed（含 `nt_identity` 4 测、`nt_chat_crypto` 9 测 = dalek 迁移直接路径） |
| 测试（neotrix lib） | `cargo test -p neotrix --lib` | 首跑 rc=101：**他窗 WIP 中间态**（见 §6），重试结果见 handoff |
| deny 前后 | §1 表（洁净基线 worktree 对照） | bans 6→0；advisories −8 |

## 5. 残留分簇（首轮快照 63 块；逐轮更新，**第六轮后 39**）

| 簇 | 块数 | 宿主链 | 裁决 |
|---|---|---|---|
| **agent-sandbox**（sandbox feature，可选） | **31** | wasmtime 41 ×17 + wasmtime-wasi 41 ×8 + im-rc/bitmaps/sized-chunks ×3 + hickory-proto 0.25.2 ×2（←hickory-resolver←agent-fetch）+ unsafe-libyaml ×1（←serde_yaml←wasm-compose）—— 全在 agent-sandbox 0.4.0 链上 | **上游卡死**：agent-sandbox 0.4.0 已是 crates.io 最新（2026-10-19 探）⇒ 仅监控，不立项；其中 6 个 advisory ID（0114/0222/0269/0316/0327/0363）与旧 wasmtime 42 双影响，仅随上游抬 41 可清（§12） |
| **我方 wasmtime 直引** | ~~8~~ → **0** | ~~wasmtime 42（`dep:wasmtime`，sandbox feature）~~ → 42.0.2 离树、48.0.6 入树（`dep:wasmtime`，sandbox feature） | ✅ 已修（§12）：显式决策抬钉版 1.94.0→1.95.0（已获批）+ manifest 一行 + **代码 0 行**（`check -p neotrix --features sandbox` rc=0，15m11s 冷编译）；6 个旧 advisory ID 为 dual-affect wasmtime 41（见上行） |
| **rustls 0.21 + webpki 0.101** | ~~5~~ → **0** | rustls 0.21.12 ×2 + webpki 0.101.7 ×3（←tokio-rustls 0.24）—— **全清**（sct 0.7.1 顺带离树） | ✅ 已修（§10）：rustls→0.23 + tokio-rustls→0.26，ring provider 显式化（与树内 hyper-rustls 统一，零新增依赖）+ `_NoCertVerifier` danger 4 方法 + 握手冒烟测试入库 |
| **zip** | ~~9~~ → **3** | 1.1.4 与 2.4.2 **双离**（三宿主升 zip 9 + self_update 1.3.1→^9）；残 8.6.0←anydoc 0.2.4（最新，卡上游） | ✅ 已修（§8）：我方 3 manifest 1/2→9 + office_oxide 0.1.15 + calamine 0.37。可达性低：全仓无 `.extract()` 调用（三 advisory 全在 extraction 路径） |
| **self_update 0.42** | ~~3~~ → **0** | number_prefix ×1（←indicatif 0.17）+ quick-xml 0.37.5 ×2 —— **全清** | ✅ 已修（§8）：0.42→1.3.1（default 集即原 `["rustls"]` 等价面）；API 零改动（check4 rc=0 实证）；归档路径行为建议随下次真实发布验证 |
| **长尾上游** | ~~7~~ → **5** | ~~fxhash（←selectors 0.25←scraper 0.19.1）~~ ✅ 已清（§11）· ~~bincode 2.0.1（全系停维；←neotrix 本体直引）~~ ✅ **已清（§13）** · memmap + rustc-serialize ×2（←zim 0.5.0=最新）· paste（←netlink-packet-core←tun-rs 2.8.13=最新）· ttf-parser 0.25.1（←**pdf-inspector 1.19←anydoc 0.2.4**） | fxhash ✅（§11）；**bincode ✅（§13，RUSTSEC-2025-0141 离树：`save.rs` → `serde_json` + 断档测试；`ttf-parser` 死声明删除与 `lopdf 0.42→0.44` 为同轮卫生项，不单独计块）**。其余：zim 3 / tun-rs 1 / ttf-parser 1 上游最新仍带（监控）；**ttf-parser = 上游卡死（修正）**：lopdf 0.44 已弃，但 pdf-inspector（←anydoc）弧卡上游 ⇒ 我方三弧全清亦不足以清块 |

块数核对（第六轮后）：31 + ~~8~~ + ~~5~~ + 3 + 0 + 5 = **39** ✓（净清 1 = bincode 离树；第五轮快照为 40）

## 6. 并发注记（按纪律记录，不归因他人）

- 本窗编辑清单外的文件一律未动；提交用 `git commit --only <列名>`。
- 测试期间他窗「nsh 熔炼」正在改 `nt_plugins.rs` / `nt_mcp_bridge.rs` / `nt_self_forge.rs`
  （14:56:59 / 14:57:58 / 14:58:23 三次落盘），为 `PluginManifest` 加 `unknown_keys` 字段；
  `cargo test -p neotrix --lib` 首跑因此中断（E0063 中间态，报错点 `nt_self_forge.rs:70` 是他窗尚未改到的初始化点）
  —— 按并行纪律**未碰**，待其定型后重试（结果见 handoff §17）。
- check1 rc=0 早于他窗该批编辑（时序差解释「同命令先绿后红」，非缺陷）。

## 7. 复跑（一字不差）

```sh
# CI 等效（--all-features 在 cargo deny 与 check 之间）
cargo deny --all-features check
# 干净基线
git worktree add --detach /tmp/deny-baseline HEAD
(cd /tmp/deny-baseline && cargo deny --all-features check)
# 本窗验证链
cargo check --all-targets -p neotrix -p neotrix-neobot
cargo check -p neotrix --features ios-bridge --lib --bin uniffi-bindgen
cargo test -p neotrix-neobot
cargo test -p neotrix --lib
```

原始输出（本窗留存，tmp 非持久）：`$TMPDIR/opencode/deny-2026-10-19/`：
`deny-before-allfeat.txt` · `deny-after-allfeat2.txt` · `check1.log` · `check2.log` · `test-neobot.log` · `tests-summary.log`。

## 8. 第二轮：zip 簇 + self_update 簇（2026-10-19 同会话续）

> 承接 §5 的两个「专项轮」：**zip 9→3**、**self_update 簇 3→0**。净清 **9 块**（63→54），bans 硬门维持绿。

### 8.1 已清（+4 配对，净 −9 块）

| crate | advisory | 修法 |
|---|---|---|
| zip 1.1.4 | RUSTSEC-2026-0367/0368/0369（GHSA 三连，extraction 路径） | neobot 1→9（§8.2 三断点迁移） |
| zip 2.4.2 | 同上三连 | neotrix-core + neotrix-types 2→9；self_update 1.3.1 改吃 ^9 ⇒ 2.4.2 离树 |
| number_prefix 0.4.0 | RUSTSEC-2025-0119（unmaintained） | 脱链条：self_update 0.42 → indicatif 0.17 → number_prefix；1.3.1 无此链 |
| quick-xml 0.37.5 | RUSTSEC-2026-0194（start tag 重复属性名二次方耗时）+ RUSTSEC-2026-0195（NsReader 命名空间无限分配 DoS） | self_update 1.3.1 → quick-xml 0.42.0；我方直引 0.41.0 不动（无 advisory；双版本共存，按需择机归一） |

### 8.2 zip 9 API 断点（3 类签名变化，8 处落点）

| 断点 | 旧（1.x/2.x） | 新（9.0.5） | 落点与修法 |
|---|---|---|---|
| `ZipFile::name()` | `&str` | `Result<Cow<'_, str>, ZipError>` | xml.rs（`.ok()?` 接 filter_map）；nt_export.rs 测试（`.ok().map(\|n\| n.into_owned())`） |
| `file_names()` | `Iterator<Item = &str>` | `Iterator<Item = Result<Cow<'_, str>, ZipError>>` | xlsx_fast ×2、merge_docx、nt_office、tests ×2（统一插 `.filter_map(\|n\| n.ok())`，后续逻辑不变） |
| `write::FileOptions<'_, ()>` | 泛型别名 | 统一 `SimpleFileOptions` | file_parser/mod.rs 类型标注归位 |

### 8.3 self_update 0.42 → 1.3.1（API 零改动）

- 配置从 `default-features = false, features = ["rustls"]` 改为 **default 集**（`reqwest` + `rustls` + `progress-bar` + `github` + `archive-tar` + `compression-tar-gz`）——严格覆盖原 TLS 面，归档/进度面补全。
- `entry/update.rs` **零代码改动**：`cargo check -p neotrix --features self-update` rc=0 实证。
- 已知行为差：progress-bar 由关→开（更新器将显示下载进度）；如需静默，后续可显式 `default-features = false` 重接 6 feature。
- 新链 `zipsign-api 0.2.2` 等零新 advisory（见 §8.5 账目）。

### 8.4 验证链（第二轮）

| 步骤 | 命令 | 结果 |
|---|---|---|
| check3 | `cargo check --all-targets -p neotrix -p neotrix-neobot -p neotrix-types` | rc=0 |
| check4 | `cargo check -p neotrix --features self-update --lib` | rc=0（API 零迁移） |
| 测试 types | `cargo test -p neotrix-types` | rc=0：429 passed / 0 failed |
| 测试 neobot | `cargo test -p neotrix-neobot` | rc=0：1154 + 15 + 1 + 2 + 1 passed / 0 failed |
| 测试 neotrix | `cargo test -p neotrix --lib` | rc=0：**14233 passed / 0 failed / 41 ignored** |
| deny | `cargo deny --all-features check` | 54 块（44 vuln + 10 unmaintained + 0 wildcard）；`advisories FAILED, bans ok, licenses ok, sources ok` |
| 宿主面 | `rg -l "zip::" --glob "*.rs"` | 恰 3 crate / 10 文件，无第四宿主（无截断枚举） |

### 8.5 口径与账目

- 分类计数命令（可复跑）：`rg -o '^(error|warning)\[[a-z-]+\]' <deny-log> | sort | uniq -c` → 本轮 = `44 error[vulnerability]` + `10 error[unmaintained]` + `1 warning[no-license-field]`。
- 账目对平：63 − 9 = **54** ✓（无新增；`zipsign-api` 等新节点零 advisory）。§5 表已按此更新。
- `fuchsia-cprng` 的 `no-license-field` 属**跨平台目标依赖**（cargo-deny 全平台扫描可见、本地 `cargo tree` 不可见），非本轮引入、非阻断（licenses ok）。

### 8.6 复跑（第二轮新增）

```sh
cargo update -p self_update -p office_oxide -p calamine   # 定向解析
cargo check --all-targets -p neotrix -p neotrix-neobot -p neotrix-types
cargo check -p neotrix --features self-update --lib
cargo deny --all-features check
```

原始输出：`/tmp/zip-round-check3.log` · `/tmp/zip-round-check4.log` · `/tmp/zip-round-deny.log`；
测试：`$TMPDIR/opencode/deny-2026-10-19/zip-round-tests.log`。

## 9. 候选轮清单（滚动更新；证据 = 侦察报告 + 复跑命令）

1. ~~rustls 0.21 → 0.23（清 5）~~ —— ✅ **已完成（§10）**。
2. ~~**scraper → 0.27.0（清 1，fxhash）**~~ —— ✅ **已完成（§11）**：1 行 manifest + **代码 0 行**（check rc=0 一次过实证）；fxhash 0.2.1 离树。
3. ~~**wasmtime 42 → 48.0.6（清 8）**~~ —— ✅ **已完成（§12）**：显式决策获批（2026-10-19 本会话）抬钉版 1.94.0→1.95.0 + manifest 一行；**代码 0 行**（check --features sandbox rc=0，15m11s）；全 8 块清，其中 6 个旧 ID 因 dual-affect wasmtime 41 保留（上游卡死链，见 §5）。
4. anydoc（zip 8.6.0 ×3）与 agent-sandbox 簇（31）：上游卡死，仅监控。
5. 长尾 5 块：zim 3 / tun-rs 1 上游卡死（最新版仍带，监控）；~~bincode 2.0.1（唯一可清项）~~ —— ✅ **已完成（§13）**：`save.rs` → `serde_json` + 断档测试（用户裁定 JSON + 旧档断档），RUSTSEC-2025-0141 离树；同轮卫生：删 ttf-parser 死声明、lopdf 0.42→0.44、`audit.toml` 陈旧 ignore（计数不变）；~~ttf-parser 可迁 skrifa~~ —— **修正：上游卡死**（pdf-inspector←anydoc 弧仍在 ⇒ 仅监控，见 §12.5/§13.5）。

## 11. 第四轮：scraper 0.19.1 → 0.27.0（2026-10-19 同会话续）

> 承接 §9 第 2 项。净清 **1 块**（49→48），bans / licenses / sources 维持绿；**代码 0 行**（侦察预判 = 实证）。

### 11.1 已清（净 −1 块）

| crate | advisory | 修法 |
|---|---|---|
| fxhash 0.2.1 | RUSTSEC-2025-0057（unmaintained；advisory 自身标注 "No safe upgrade is available!"） | **换宿主**：scraper 0.27.0 → selectors 0.25→0.38（依赖改为 rustc-hash ^2.1.1，已在树）⇒ fxhash 离树 |

### 11.2 迁移面（1 行 manifest，代码 0 行）

- `neotrix-core/Cargo.toml:164`：`scraper = "0.19"` → `"0.27.0"`。
- 代码改动 **0 行**（实证 `cargo check -p neotrix --tests` rc=0 一次过）：4 文件 65 处命中全在 0.27 保留 API（`Html::parse_document` / `root_element` / `Selector::parse`→Result / `select` / `value().name()/attr()` / `text()`）。
- 链更新：scraper 0.19.1→0.27.0 · selectors 0.25→0.38.0 · servo_arc 0.3→0.4.3 · string_cache 0.8.9→0.9.0 · string_cache_codegen 0.5.4→0.6.1 · tendril 0.4.3→0.5.1 · +web_atoms 0.2.6；fxhash 0.2.1 离树。

### 11.3 验证链（第四轮）

| 步骤 | 命令 | 结果 |
|---|---|---|
| update | `cargo update -p scraper --precise 0.27.0` | ok（链内定向更新；另有 151 依赖因版本范围未动） |
| check1 | `cargo check -p neotrix --tests` | rc=0（一次过） |
| check2 | `cargo check --all-targets -p neotrix` | rc=0 |
| 定向域①（scraper 4 文件） | `cargo test -p neotrix --lib -- nt_io_browser_engine` | 45 passed / 0 failed |
| 定向域②（轮 3 冒烟） | ca_cert::tests（全量日志内） | 5 passed / 0 failed（含 handshake_smoke） |
| 全量 | `cargo test -p neotrix --lib` | 14256 passed / **4 failed（归因他窗 WIP，见 §11.4）** / 41 ignored |
| deny | `cargo deny --all-features check` | **48 块**（39 vuln + 9 unmaintained + 0 wildcard）；fxhash 残留 = 0；新链节点（html5ever / cssparser / ego-tree / web_atoms / tendril / servo_arc / string_cache / phf / derive_more）命中 = 0 |

### 11.4 并发实录：4 个 test 失败的完整归因（防下一窗误判）

- 现象：全量 `--lib` 4 failed，全在 `nt_shield_traffic::api_proxy::tests`（usage/cache 断言 None≠Some(0/50/900)），定向复跑同 4 例（确定性，非 flaky）。
- 归因证据链：① 我方提交与四轮改动均未触及 api_proxy.rs（`git show --stat e5bd80b78 -- api_proxy.rs` 空；`git diff -- api_proxy.rs` = 他窗在飞 WIP **+350/−60**）；② 4 个失败测试**正是该 WIP 新增**（diff 内 `+fn test_...`，且带「修复前红」注释 = TDD 红态）；③ mtime 时间线：16:04:27 轮 3 全量全绿 → 16:17:06 api_proxy.rs 被他窗改写 → 16:33:11 轮 4 全量出现该 4 失败；④ 语义无交集（usage JSON 序列化 ≠ rustls / scraper 依赖面）。
- 处置：**不触碰、不代修、不提交**他窗文件；轮 4 判定以「定向域全绿 + 全量仅他窗域红」成立；推送的提交不含该 WIP ⇒ CI 不受影响。
- ⚠️ 下一窗复跑若见这 4 失败：先查 api_proxy.rs mtime / WIP 态，勿归因依赖轮。

### 11.5 复跑（第四轮新增）

```sh
cargo update -p scraper --precise 0.27.0
cargo check -p neotrix --tests
cargo check --all-targets -p neotrix
cargo test -p neotrix --lib -- nt_io_browser_engine   # 定向域
cargo deny --all-features check
```

原始输出：`/tmp/scraper-round-check1.log` · `/tmp/scraper-round-test.log` · `/tmp/scraper-round-check2.log` · `/tmp/scraper-round-deny.log` · `/tmp/scraper-round-bg.log`。

## 10. 第三轮：rustls 0.21 → 0.23 + tokio-rustls 0.24 → 0.26（2026-10-19 同会话续）

> 承接 §9 第 1 项（已完工）。净清 **5 块**（54→49），bans / licenses / sources 维持绿；`sct 0.7.1` 顺带离树。

### 10.1 已清（净 −5 块）

| crate | advisory | 修法 |
|---|---|---|
| rustls 0.21.12 | RUSTSEC-2026-0346 + RUSTSEC-2026-0349（解法均 ≥0.23.46；key-material redaction 等，公告见 PR#3299 / #3355） | 升 0.23.46（同链两条 = 2 块） |
| rustls-webpki 0.101.7 | RUSTSEC-2026-0098 / 0099 / 0104（URI name constraints / wildcard name constraints 三连；GHSA-965h-392x-2mh5 / GHSA-xgp8-3hg3-c2mh；解法 ≥0.103.12） | rustls 0.23 链携 rustls-webpki 0.103.x ⇒ 三块同清 |

### 10.2 迁移面（4 类断点，全在 `ca_cert.rs` + `mitm.rs`）

| 断点 | 旧（0.21 / tokio-rustls 0.24） | 新（0.23.46 / tokio-rustls 0.26.5） | 落点 |
|---|---|---|---|
| 证书/私钥类型 | `rustls::Certificate` / `rustls::PrivateKey` | `pki_types::{CertificateDer, PrivateKeyDer}`（`try_from` 自动识别 PKCS8） | ca_cert.rs 两个 builder |
| provider 体系 | `builder().with_safe_defaults()` + `with_cipher_suites` / `with_safe_default_kx_groups` | `builder_with_provider(ring::default_provider())`；套件过滤改为覆写 `CryptoProvider.cipher_suites`（`with_cipher_suites` 在 0.23 已移除） | ca_cert.rs 两个 builder |
| 自定义校验器 | `rustls::client::ServerCertVerifier`（Send+Sync，1 方法） | `rustls::client::danger::ServerCertVerifier`（**4 必填**：verify_server_cert / verify_tls12_signature / verify_tls13_signature / supported_verify_schemes；新增 **Debug** 约束；`UnixTime` 取代 `SystemTime`；`scts` 参数删除） | `_NoCertVerifier`（+`#[derive(Debug)]`） |
| 域名类型 | `rustls::ServerName::try_from(&str)` | `pki_types::ServerName`，且 tokio-rustls 0.26 `connect` 需 owned（`'static`）⇒ `try_from(host.clone())` | mitm.rs |

### 10.3 验证链（第三轮）

| 步骤 | 命令 | 结果 |
|---|---|---|
| check1 | `cargo check -p neotrix --tests` | rc=0（一次过） |
| 测试 | `cargo test -p neotrix --lib` | rc=0：**14239 passed / 0 failed / 41 ignored** |
| **握手冒烟（新增护栏）** | `ca_cert::tests::test_mitm_tls_handshake_smoke` | **ok** —— 服务端（CA 签发）↔ 客户端（`_NoCertVerifier`）真实 TLS13 握手 + 4 字节往返 |
| check2 | `cargo check --all-targets -p neotrix` | rc=0 |
| deny | `cargo deny --all-features check` | **49 块**（39 vuln + 10 unmaintained + 0 wildcard）；rustls 0.21 / webpki 0.101 残留 = **0** |
| 无警告 | ca_cert.rs / mitm.rs | 0 条 |

### 10.4 复跑（第三轮新增）

```sh
# manifest 已改 0.23；定向解析 + 三步验证
cargo check -p neotrix --tests
cargo test -p neotrix --lib 2>&1 | rg "test result:|handshake_smoke"
cargo check --all-targets -p neotrix
cargo deny --all-features check
```

原始输出：`/tmp/rustls-round-check1.log` · `/tmp/rustls-round-test.log` · `/tmp/rustls-round-check2.log` · `/tmp/rustls-round-deny.log`。

### 10.5 备查

- **ring provider 选择依据**：树内 rustls 0.23.46 现有 feature 面 = `log,logging,ring,std,tls12`（经 hyper-rustls←reqwest）；我方声明 `default-features = false, features = ["ring","std","tls12","logging"]` 与树统一 ⇒ **零新增依赖**、无双 provider 歧义（`builder_with_provider` 显式注入，不依赖进程默认 provider）。
- 同批离树节点：`rustls 0.21.12` · `rustls-webpki 0.101.7` · `sct 0.7.1` · `tokio-rustls 0.24.1`（净锁 −2 节点）；入锁：`tokio-rustls 0.26.5`。

## 12. 第五轮：wasmtime 42.0.2 → 48.0.6 + 钉版 1.94.0 → 1.95.0（2026-10-19 同会话续）

> 承接 §9 第 3 项。前置决策 = **显式工具链抬版**（`rust-toolchain.toml` 自带纪律：改 = 一次需全量 CI 绿的显式决策；用户已裁定 1.95.0，非 1.96/1.99）。
> 净清 **8 块**（48→40）；bans / licenses / sources 维持绿；**代码 0 行**（侦察预判 = 实证）。
> 本轮特殊：改工具链 ⇒ 验证采用**双轨** —— 主工作树（含他窗 WIP，仅记录用）+ **洁净 worktree（HEAD + 本轮构建文件，权威数字）**。

### 12.1 已清（净 −8 块）

| crate | advisory | 修法 |
|---|---|---|
| wasmtime 42.0.2 → **48.0.6** | RUSTSEC-2026-0114 / 0222 / 0269 / 0316 / 0327 / 0359 / 0362 / 0363（8 块，全 vulnerability） | ① `rust-toolchain.toml` 1.94.0→1.95.0（显式决策，已获批）；② `neotrix-core/Cargo.toml:214` wasmtime `"42"`→`"48.0.6"`（sandbox feature 可选依赖）；**代码 0 行**。0359/0362 彻底消失；其余 6 ID 为 dual-affect wasmtime 41（agent-sandbox 卡死链，见 §5），仅随上游抬 41 可清 |

### 12.2 变更面（5 文件 + 2 文档）

- `rust-toolchain.toml`：channel 1.94.0 → **1.95.0**（+ 决策注记）
- `neotrix-core/Cargo.toml`：`wasmtime = { version = "48.0.6", optional = true }`（:214）
- `Cargo.lock`：wasmtime 42 族离锁（`winch-codegen 42.0.2` / `wasmtime-internal-winch 42.0.2` 移除）；48.0.6 族入锁；`wit-component 0.254.2` 新增；`wit-parser 0.244.0→0.254.2`
- `.cargo/audit.toml` / `deny.toml`：注记同步（wasmtime 48 / 1.95 口径）
- 文档：本文件 §1/§5/§9/§12 · `TODO.yml`
- **工具链双轨实录**：本机 PATH 默认 brew rust 1.94.0（`rust-toolchain.toml` 对 brew rust 不生效）；rustup 1.95.0 在 `~/.cargo/bin`（不在 PATH）⇒ 本轮命令一律 `export PATH="$HOME/.cargo/bin:$PATH"`。他窗继续用 brew 1.94 不受影响（产物按 metadata hash 并存）
- **CI 口径实证**：`deny.yml` = EmbarkStudios/cargo-deny-action@v2；`security-audit.yml` = `cargo deny check all`（均未显式 `--all-features` ⇒ 本地 `--all-features` = 严格超集）；CI 工具链（`setup-rust-toolchain@v1` 读 `rust-toolchain.toml`）满足新 MSRV

### 12.3 验证（双轨，2026-10-19）

**洁净 worktree 轨（权威）**：`.worktrees/round5-verify` @ `d4634d5ab` + 本轮 3 构建文件（toolchain/manifest/lock，`diff -q` 核对 ✓）

| 步骤 | 命令 | 结果 |
|---|---|---|
| 测试 | `cargo test -p neotrix --lib` | **14256 passed / 2 failed / 41 ignored**（146.82s）—— 2 失败 = `nt_policy::tests::{test_response_cache_all_pinned_at_capacity_keeps_capacity_bound, test_response_cache_key_covers_temperature_role_tool_calls}`，**HEAD 既有红态**（引入提交 `e520913ab`「P2 影子必要性闸门 + F1 语义缓存止血」，他窗 TDD 红 → 修复 WIP 在飞），与本轮零相关（0 行 .rs）；旧 api_proxy 4 例 **全 ok**（`71dc9712f` 转正生效） |
| check1 | `cargo check -p neotrix --features sandbox` | **rc=0**（13m21s 冷编译）—— wasmtime 48.0.6 全 API 面编译通过 |
| check2 | `cargo check --all-targets -p neotrix` | **rc=0** |
| onnx | `cargo check -p neotrix --features onnx` | **rc=0**（11m36s）—— 闭合主树 fgates onnx 红的归因 |

**主工作树轨（并行记录，含他窗 WIP 污染）**

| 步骤 | 结果 |
|---|---|
| check1 `--features sandbox`（17:21） | rc=0（15m11s，706 编译单元，零 error/warning） |
| fgates `--quick` | **FAIL: feature(s) broken: onnx sandbox** —— 5/7 绿（desktop / gateway-http / ios-bridge / simd-vsa / wecom-channel）；onnx/sandbox 红 = 他窗 `nt_policy.rs` WIP 中途态（E0308×9；mtime 18:05→18:22 迭代，其后 simd-vsa 转绿 ⇒ 编译面已修复）。洁净等价证据见上表 check1(sandbox) / onnx 双绿 |
| deny `--all-features check` | **40 块**（31 vuln + 9 unmaintained + 0 wildcard）；wasmtime 42 残留 = **0**；bans/licenses/sources 绿 |
| test / check2 | **rc=0 / rc=0**（链收官）—— `cargo test -p neotrix --lib` = **14304 passed / 0 failed / 41 ignored**（80.71s；主树 = HEAD + 他窗修复（含 `4d3623e6b`）+ 本轮改动 ⇒ 洁净树那 2 红已清零，§21.4 预测证实；较洁净树 +48 用例 = 他窗新增）；`cargo check --all-targets` rc=0 |

### 12.4 复跑（第五轮新增）

```sh
# 洁净 worktree（数字只信干净检出）
git worktree add --detach .worktrees/round5-verify HEAD
cp rust-toolchain.toml .worktrees/round5-verify/
cp neotrix-core/Cargo.toml .worktrees/round5-verify/neotrix-core/
cp Cargo.lock .worktrees/round5-verify/
cd .worktrees/round5-verify && export PATH="$HOME/.cargo/bin:$PATH"
cargo test -p neotrix --lib
cargo check -p neotrix --features sandbox
cargo check --all-targets -p neotrix
cargo check -p neotrix --features onnx

# 账目（主树即可，deny 只看 lock/manifest）
cargo deny --all-features check   # 40 = 31 + 9 + 0
```

原始输出：`/tmp/wasmtime-round-*.log` · `/tmp/round5-clean-*.log`。

### 12.5 顺带侦察（第六轮候选；两条旧判断已证伪）

1. **bincode 2.0.1（1 块）= 唯一真实可清块**：唯一依赖者 = `neotrix` 本体（非传递）；代码面 = `neotrix-core/src/l5_cognition/nt_mind/nt_game/render/save.rs` 3 调用点（`:50`/`:61`/`:169`，`bincode::serde` + `config::legacy()`）；`SaveGame` 全平凡字段（无 enum/自引用），已有 `migrate()` 钩子。换格式（JSON / bincode1-legacy 手写解码嗅探）可清，**需兼容策略决策（接受断档 or 旧档迁移）** ⇒ 轮 6 唯一需用户决策项。
2. **ttf-parser「可迁 skrifa」证伪 = 上游卡死**：依赖者全景 = ① `lopdf 0.42`（`neotrix-core/Cargo.toml`；0.44 已弃 ttf-parser，树内 0.44 是 pdf-inspector 拉的）；② `neotrix-core/Cargo.toml:237` `ttf-parser = "0.25"` **死声明**（零引用）；③ `crates/neotrix-types/src/core/file_parser/pdf.rs` 6 处实调；④ **`pdf-inspector 1.19`（←`anydoc 0.2.4`）仍带 ttf-parser**。⇒ 我方三弧（删死声明 / 升 lopdf 0.44 / 迁 skrifa）全清亦**不足以清块**（pdf-inspector 弧卡上游）。卫生项可另立小轮（删死声明 + lopdf 0.42→0.44，deny 计数不变）。
3. **zim / tun-rs**：上游最新仍带（memmap + rustc-serialize ×2 / paste），仅监控。
4. **agent-sandbox 0.4.0（←wasmtime 41）**：31 块卡上游；其中 6 个 advisory ID 与旧 wasmtime 42 dual-affect，仅随上游抬 41 可清。
5. **zip 8.6.0（←anydoc）**：3 块，卡 anydoc 上游。

## 13. 第六轮：bincode 2.0.1 → serde_json（接受断档）+ 卫生项（ttf-parser 死声明 / lopdf 0.44）（2026-10-19 同会话续）

> 承接 §9 第 5 项 / §12.5。用户裁定：**JSON + 旧档断档**（旧 bincode 存档解码失败返回错误、不 panic；不做 legacy 嗅探）。
> 净清 **1 块**（40→39）；bans / licenses / sources 维持绿；同时清两处卫生项（删 `ttf-parser` 死声明、`lopdf 0.42→0.44`，deny 计数不变）。
> 本轮 **代码面 2 文件 + 3 manifest + lock + audit 配置**；验证采用**双轨**（主树含他窗 WIP 仅记录；洁净 worktree 为权威）。

### 13.1 已清（净 −1 块）

| crate | advisory | 修法 |
|---|---|---|
| bincode 2.0.1 | RUSTSEC-2025-0141（unmaintained，全系停维） | `save.rs` 三处 `bincode::serde::{encode_to_vec, decode_from_slice}` → `serde_json::{to_vec, from_slice}`；`SaveManager::list_saves` 同步；新增 `legacy_binary_save_is_rejected_without_panic`（旧 bincode 字节载荷写 `slot_0.sav` ⇒ `SaveGame::load` 返回 `SaveError::Serialization`，`list_saves` 跳过坏档，两者均不 panic）。**旧存档断档**为显式裁定。 |

**卫生项（不改变 deny 计数）**

- `neotrix-core/Cargo.toml:237` 删 `ttf-parser = "0.25"` **死声明**（零引用；`crates/neotrix-types` 保留实调面）。
- `lopdf 0.42 → 0.44`（3 个 manifest）：`neotrix-core` / `crates/neotrix-types` / `crates/neotrix-neobot`；API 差异 = `get_page_content` 由 `Result<Vec<u8>, Error>` → `Vec<u8>`，`pdf.rs` 三处调用（`:592` / `:730` / `:1244` 附近）去掉 `let Ok(...) else` / `map_err` 包裹，**无行为变化**。
- `.cargo/audit.toml` 删陈旧 ignore `RUSTSEC-2025-0141`（bincode 已离树；`deny.toml` 本来就未 ignore 该条 ⇒ 两表对齐，且未来 bincode 回树不会被静默放过）。

### 13.2 变更面（7 文件 + 3 文档）

| 文件 | 改动 |
|---|---|
| `neotrix-core/src/l5_cognition/nt_mind/nt_game/render/save.rs` | 3 处 bincode → serde_json + 断档测试（`+31/−?`） |
| `crates/neotrix-types/src/core/file_parser/pdf.rs` | 3 处 `get_page_content` API 适配（`+7/−3` 量级） |
| `neotrix-core/Cargo.toml` | 删 `bincode`（:156）/ 删 `ttf-parser`（:237）/ `lopdf = "0.44"` |
| `crates/neotrix-types/Cargo.toml` | `lopdf = "0.44"`（`ttf-parser` 保留） |
| `crates/neotrix-neobot/Cargo.toml` | `lopdf = "0.44"` |
| `Cargo.lock` | bincode **0 条**；lopdf 单 **0.44.0**；`ttf-parser 0.25.1` 仍经 `pdf-inspector←anydoc` |
| `.cargo/audit.toml` | 删 `RUSTSEC-2025-0141` 陈旧 ignore |
| 文档 | 本文件 §5/§13 · `TODO.yml` · `docs/sessions/2026-10/handoff-trendshift-allboards-2026-10-19.md` §22 |

### 13.3 验证（双轨，2026-10-19）

**洁净 worktree 轨（权威）**：`.worktrees/r6-verify` @ `d71dfdc5e` + 本轮 6 个编译面文件（`diff -q` 核对 ✓；污染核查 = 恰好 6 文件）。`.cargo/audit.toml` 是配置卫生项，不参与编译/测试/deny（cargo-deny 读 `deny.toml`），故未拷入该轨。

| 步骤 | 命令 | 结果 |
|---|---|---|
| types | `cargo check -p neotrix-types` | **rc=0** |
| core | `cargo check -p neotrix` | **rc=0**（5m39s） |
| neobot | `cargo check -p neotrix-neobot` | **rc=0** |
| save 定向 | `cargo test -p neotrix --lib nt_game::render::save` | **13 passed / 0 failed**（14322 filtered，0.01s；夹具改名前） |
| 全量 | `cargo test -p neotrix --lib` | **14294 passed / 0 failed / 41 ignored**（68.28s） |
| deny | `cargo deny --all-features check` | **39 块 = 31 vuln + 8 unmaintained**；另有 1 warning `no-license-field`（既有，非回归）；bincode / lopdf 0.42 残留 **0** |

> 夹具改名后（`legacy.sav` → `slot_0.sav`，使 `list_saves` 真正覆盖坏档）的 save 定向复跑：**13 passed / 0 failed**（`/tmp/r6wt-test-save-final.log`，rc=0）。

**主工作树轨（并行记录，含他窗 WIP）**

| 步骤 | 结果 |
|---|---|
| types | **rc=0** |
| core | **rc=101** —— 他窗 `nt_jailbreak_taxonomy.rs` WIP：`:646` `MAX_VARIANTS` 未定义、`:896` `ScanReport` 缺 `truncated`/`variants_dropped`（mtime 20:11/20:13 仍在编辑）⇒ **非本轮缺陷** |
| neobot | **rc=0** |
| save / full | rc=101（同上被 core 编译挡住） |
| deny | **39 块**（31 vuln + 8 unmaintained + 1 warning）；bincode 0 / lopdf 0.42 0 |

### 13.4 复跑

```sh
# 洁净 worktree（数字只信干净检出）
git worktree add --detach .worktrees/r6-verify HEAD
cp neotrix-core/src/l5_cognition/nt_mind/nt_game/render/save.rs .worktrees/r6-verify/neotrix-core/src/l5_cognition/nt_mind/nt_game/render/save.rs
cp crates/neotrix-types/src/core/file_parser/pdf.rs .worktrees/r6-verify/crates/neotrix-types/src/core/file_parser/pdf.rs
cp neotrix-core/Cargo.toml .worktrees/r6-verify/neotrix-core/
cp crates/neotrix-types/Cargo.toml .worktrees/r6-verify/crates/neotrix-types/
cp crates/neotrix-neobot/Cargo.toml .worktrees/r6-verify/crates/neotrix-neobot/
cp Cargo.lock .worktrees/r6-verify/
cd .worktrees/r6-verify && export PATH="$HOME/.cargo/bin:$PATH"
cargo check -p neotrix-types
cargo check -p neotrix
cargo check -p neotrix-neobot
cargo test -p neotrix --lib nt_game::render::save
cargo test -p neotrix --lib
cargo deny --all-features check   # 39 = 31 + 8
```

原始输出：`/tmp/r6wt-*.log` · `/tmp/r6-*.log`。

### 13.5 备注（断档策略 / 残留 / 陈旧豁免）

1. **断档语义**：`SaveGame::load` 对非 JSON 字节返回 `SaveError::Serialization`；`SaveManager::list_saves` 用 `if let Ok(save)` 跳过坏档。两者均不 panic（生产码无 `unwrap/expect`）。
2. **残留 39** = agent-sandbox 31 + zip-anydoc 3 + 长尾 5（zim 3 / tun-rs 1 / ttf-parser 1）。**全上游卡死，仅监控**；本地无进一步可清项（bincode 已离树）。
3. **`supply-chain/config.toml` 仍陈旧**：含 `[[exemptions.bincode]]` 1.3.3 + `[[exemptions.lopdf]]` 0.42.0（0.44.0 已在册）；仓内**无 cargo-vet CI 门**（与轮 5 的 wasmtime 情况同类）⇒ 不影响本轮/CI；将来启用 vet 须 `cargo vet regenerate exemptions`。
4. **ttf-parser 判定维持**：lopdf 0.44 已弃 ttf-parser，但 `pdf-inspector 1.19 ← anydoc 0.2.4` 仍带；我方三弧全清亦不足以清块 ⇒ 该 1 块只能等 anydoc 上游。
5. **体积/行为**：JSON 文本大于原二进制（存档体积上升）；本轮未做压缩/兼容层，接受。旧档断档为用户显式裁定，非遗漏。
