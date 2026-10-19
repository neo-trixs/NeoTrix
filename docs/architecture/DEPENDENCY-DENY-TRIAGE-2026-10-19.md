# 依赖审计逐项评审（cargo-deny）— 2026-10-19

> **任务**：TODO `cargo-audit-findings-triage`（2026-10-18 立项口径：22 vuln + 9 unmaintained + 5 wildcard）。
> **证据口径**：全部数字为 2026-10-19 实测。**CI 等效 = `cargo deny --all-features check`**（`deny.yml` 的
> `arguments: --all-features`）；**干净基线 = `git worktree add --detach <tmp> HEAD`** 上跑的同一命令
> （⚠️ 主工作树不是可信地面真相；基线提交 `ea446b179`）。
> **纪律**：不向 `deny.toml` 的 `ignore = []` 加抑制项（掩真）；`advisories` 在 CI 是 `continue-on-error`（非门），
> `bans licenses sources` 是**硬门** —— 本轮把硬门从红转绿。

## 1. 结果摘要（before → after，均为 `--all-features`）

| 面 | before（洁净基线） | after（本窗） | 说明 |
|---|---|---|---|
| **bans（wildcards）** | **FAILED — 6** | **ok — 0** | CI 硬门转绿（`publish = false` ×6） |
| advisories 块 | **71**（59 vuln + 12 unmaintained） | **63**（52 vuln + 11 unmaintained） | 净清 **8** 块；advisories 非门 |
| licenses / sources | ok | ok | — |
| `rc` | 3 | 1 | 残 rc=1 仅因 advisories 非空 |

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

## 5. 残留 63 块分簇（blocking 宿主 → 裁决）

| 簇 | 块数 | 宿主链 | 裁决 |
|---|---|---|---|
| **agent-sandbox**（sandbox feature，可选） | **31** | wasmtime 41 ×17 + wasmtime-wasi 41 ×8 + im-rc/bitmaps/sized-chunks ×3 + hickory-proto 0.25.2 ×2（←hickory-resolver←agent-fetch）+ unsafe-libyaml ×1（←serde_yaml←wasm-compose）—— 全在 agent-sandbox 0.4.0 链上 | **上游卡死**：agent-sandbox 0.4.0 已是 crates.io 最新（2026-10-19 探）⇒ 仅监控，不立项 |
| **我方 wasmtime 42.0.2 直引** | **8** | `neotrix-core` → wasmtime 42（`dep:wasmtime`，sandbox feature） | **候选轮**：最新 49.0.3 / 48.0.6（探），跨 6 个大版本 ⇒ 需专项评估沙箱 API 面 |
| **rustls 0.21 + webpki 0.101** | **5** | 我方直引 rustls 0.21（`mitm.rs` / `ca_cert.rs`）+ tokio-rustls 0.24（stealth-net） | **专项轮**：0.21→0.23 迁移（CryptoProvider 体系）+ tokio-rustls 0.26；现不动：stealth-net 有他窗 WIP + 中风险 |
| **zip** | **9** | 1.1.4←neobot；2.4.2←neotrix+neotrix-types+self_update 0.42；8.6.0←anydoc 0.2.4+calamine+office_oxide | **专项轮**：我方 3 manifest 1/2→9 + office_oxide 0.1.15 + calamine 0.37（probe 实证均接受 zip 9）⇒ 可清 3~6；anydoc（最新 0.2.4 仍锁 8.6.0）留上游。可达性低：全仓无 `.extract()` 调用（三 advisory 全在 extraction 路径） |
| **self_update 0.42** | **3** | number_prefix ×1（←indicatif 0.17）+ quick-xml 0.37.5 ×2 | **专项轮**：1.3.1 已发布（脱 serde_yaml/indicatif0.18/zip9 ⇒ 三块全清），但 feature 面需重接（`default-features=false` 下须显式 `github`/`rustls`/`progress-bar`/`archive-tar`/`compression-tar-gz`）+ 归档行为需真实 release 资产验证 |
| **长尾上游** | **7** | fxhash（←selectors 0.25←scraper 0.19.1）· memmap + rustc-serialize ×2（←zim 0.5.0=最新）· paste（←netlink-packet-core←tun-rs 2.8.13=最新）· ttf-parser（←lopdf 0.42 + 我方直引 0.25；lopdf 0.45 仍带）· bincode 2.0.1（全系停维） | fxhash：**候选轮**（scraper→0.27，selectors API 迁移 4 位点）⇒ 清 1。其余 **卡死/需换库**：zim/tun-rs 上游最新仍带；bincode 清账需换库（非升版）；ttf-parser 可选迁 skrifa |

块数核对：31 + 8 + 5 + 9 + 3 + 7 = **63** ✓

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
