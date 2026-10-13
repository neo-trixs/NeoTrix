# 吸收：Tauri updater 加固线（CVE-2026-95625 + updater skill，2026-10-13）

> **入参**：web 搜索补齐（"搜索补齐完善"轮），非用户粘贴 URL。
> **依据**：NTS-B10 · URL-only 熔炼模式。CVE 取自 cvefeed.io 2026-09-23 记录；
> skill 取自 `Elixir-Piloting/tauri-auto-updater-skill` SKILL.md 全文实读（raw）。
> **本篇取清单形态 + 签名纪律**，不取 Tauri 插件代码（我方无 tauri 运行时依赖）。

---

## 0. 信号初筛

| 项 | 值 | 取数方式 |
|---|---|---|
| CVE-2026-95625 | Tauri v2 updater manifest 未签名 → 强制降级（CVSS 5.9）；修复 updater-v2.12.0（`requireSignedVersion` + trusted-comment 版本绑定） | cvefeed.io 实读 |
| tauri-auto-updater-skill | Windows NSIS 自动更新完整实现规约（manifest 形态/minisign/发布流水线） | SKILL.md raw 全文实读 |
| 许可 | 技能仓未核实许可（只取设计思想，不取代码——默认全部版权保留，按 NTS-B10.4 无 LICENSE 处理） | —（⛔ 故本篇零逐字取码） |

## 1. 吸收的是什么

| 源原话 | 落点 |
|---|---|
| CVE："signature covers only the raw binary bytes… manifest … never itself signed" → "Ensure update manifests are cryptographically signed" | 我方 `UpdaterSigner::build_message = hash \|\| version` 已把版本绑进签名体；本篇补**消费侧防回滚**（签名为真 ≠ 允许安装） |
| skill §7 manifest：`{version, notes, pub_date, platforms: {<p>: {url, signature}}}` | `UpdateManifest`/`PlatformUpdate` 结构对位 |
| skill §4：公钥进配置、私钥永不提交、env 优先 | `nt-desktop keygen` 只写文件 + 打印公钥 + 警告（私钥管理纪律进输出文案） |
| skill §9："`tauri build` doesn't always emit the `.sig` — always run `signer sign` explicitly" | 方法论：生成与签名分离不断言——我方 `sign` 即显式签名，无隐式路径，记覆盖 |

## 2. 四字段矩阵

| Source | Pattern | 映射节点 | 判定 | 消费者 |
|---|---|---|---|---|
| CVE-2026-95625（旧签名重放降级） | 防回滚必须独立于密码学验证 | `updater_signing::verify_update`（先验签、再 semver 严格大于）+ `UpdateDecision::{Accept,Reject}` | **强化** | `nt-desktop keygen` 配套；`[updates]` 接线下轮 |
| skill §7 manifest 形态 | `version/platforms/url/signature` | `UpdateManifest` 结构（解析 + 版本裁决输入） | **强化** | 同上 |
| skill §4 密钥纪律 | 公钥贴配置、私钥文件化、env 优先 | `nt-desktop keygen`（`--features desktop` 门后；默认 feature 下诚实报错） | **新增** | bin 即生产面 |
| Tauri 插件本体/updater JS API/NSIS 流水线 | 运行时 + 安装器域 | 无 | **拒绝**（无 tauri 运行时依赖，不引） |
| Dioxus desktop（24.5k★, Rust, <5MB, wry） | Rust 单语言桌面 | 无（引运行时 = 新依赖 + 新域） | **拒绝**（记方向正确：与 house Tauri 遗产同系，待议） |
| Freya（Dioxus+Skia，自述 WIP 非生产可用） | — | 无 | **拒绝**（自述非生产可用；"流行 ≠ 可采纳"的 REA 实例） |

## 3. 验证证据

- `test_verify_update_rejects_replayed_old_signature`：v1 签名在 current=2.0 下 **Reject**，
  在 0.9 下 **Accept**（CVE 形态一正一反）。
- `test_is_upgrade_strict_and_fail_closed`：相等/降级 false，解析失败 Err。
- `keygen` 双分支：`--features desktop` 下真生成；默认下明确报错（不断言、不伪造）。
- 改动面：`updater_signing.rs`（+结构/裁决/测试，他窗 60min 未动）+ `nt_desktop.rs`（keygen/技能表行）。

## 4. 元教训

1. **安全修复的吸收方向是反的**：通常吸收是"抄好的"，这次是"看别人怎么坏的"（CVE）→
   给自己的消费侧加门。`verify() == true` 从"结论"降级为"中间结果"，这是 fail-closed 的标准动作。
2. **许可未核实 = 设计可取、代码不可取**：skill 仓没走 raw 许可核实，就只取形态。
   B10.4 的"记录真伪是唯一硬停"在此兑现为"实现零引用"。
