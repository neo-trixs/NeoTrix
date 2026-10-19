# ABSORPTION-USER-BATCH-13-2026-10-19 —— 单源熔炼裁决（openbao/openbao）

> 用户指令：吸收 `openbao/openbao`。
> 战果：单源四字段裁决完成 —— **1×C（强化对照）**，0 接线；台账两件套落账（`repos.csv` +1 · `LICENSES.md`「第七批」）；KB 1 节点（§6）。
> 协议：URL-only 熔炼（**零克隆**：raw 首证 + `git ls-remote` 钉版）；主代理直取。
> 证据分级：`LICENSE`/`go.mod` 全文 + `README` 头部 + **concepts/audit 目录清单**（contents API）+ 仓内符号面 grep + 浅读 2 件（`shield_core/vault.rs` 头 45 行 / neobot `nt_token_guard.rs` 头 45 行）。⚠️ 证据边界：README 正文截断（特性段未取全文）⇒ 特征面以目录清单 + go.mod + API description 为准（⛔ 不用 Vault 家族记忆补全）。

## §0 钉版与许可（一手核实）

| 源 | 钉版（2026-10-19） | 许可 | 核实方式 / 备注 |
|---|---|---|---|
| `openbao/openbao` | `0f2cb984cc230ee775611d8f3f10125ccba406a5`（main，`git ls-remote`） | **MPL-2.0** | raw `LICENSE` 全文直读（标准 Mozilla Public License v2.0 文本，`Copyright (c) 2015 HashiCorp, Inc.`）+ API `spdx_id: mpl-2.0` 双证；**8,530★** / 634 fork；Go；OpenSSF 治理（scorecard/best-practices 徽标 + openssf.org 邮件列表 + LF Zulip） |

**MPL-2.0 处置口径**：文件级弱 copyleft —— 抄码须保留被抄文件声明、其修改文件须同许可发布（不传染更大作品其余部分）⇒ 与 AGPL 档（DESIGN-ONLY）不同。**本批零抄码**仅设计参考；Go 栈不引（`ADR-RUST-PYTHON-SEAM` 语言分工）。

## §1 openbao/openbao —— 秘密管理/密钥分发（Hashicorp Vault 的 MPL 社区分叉）

**它是什么**（API description 直引）：*"software solution to manage, store, and distribute sensitive data including secrets, certificates, and keys"*；OpenSSF 治理（README 徽标 + 邮件列表 + Zulip 社区）。

**概念面（`website/content/docs/concepts/` 目录清单，首屏 26 件）**：`seal`（封印）/ `recovery-mode` / `lease`（租约）/ `tokens` / `policies` + `cel`（CEL 表达式策略）/ `response-wrapping`（响应包装）/ `control-groups` / `namespaces` / `identity` / `user-lockout` / `password-policies` / `external-keys` / `pgp-gpg-keybase` / `username-templating` / `oidc-provider` / `auth` / `integrated-storage`（raft）/ `storage` / `ha` / `consistency` / `mount-migration` / `resource-quotas` / `profiles` / `duration-format` / `dev-server`。

**审计面（`website/content/docs/audit/`）**：`file` / `http` 等多 sink 后端。

**栈（`go.mod` 实证）**：Go 1.27.0；模块 `github.com/openbao/openbao/v2`；`replace` 暴露子模块 `api/v2`、`sdk/v2`、`api/auth/{approle,kubernetes,userpass}`（可导入双库 + auth 方法插件面）；依赖首屏含 `cel.dev/cel-go v0.32.0`、`ProtonMail/go-crypto`、`armon/go-radix`、云监控 SDK。

**对照（仓内接地 · 符号面 + 浅读）**：

- `l3_embodiment/nt_shield/shield_core/vault.rs`（432 行，**浅读头 45 行**）＝ **AES-256-GCM 加密凭据库**（`~/.neotrix/vault.enc`）；主钥＝`NEOTRIX_VAULT_KEY` env（32B hex），未设则首跑随机生成打印 ⇒ **静态单钥解锁**。密钥材料面：`keyvault.rs`(482) / `key_encryption.rs`(273) / `nt_secrets.rs`(153)。
- 审批/时限散点：`nt_shield/nt_shield_approval/`（`human_approval` / `confirmation_gate`）、`nt_shield_ztnet/policy/session_manager.rs`。
- 策略/扫描面：neobot `nt_policy.rs` + `l6_meta/nt_agents_guard.rs` + `nt_secret_scan.rs`。⚠️ **同名不同物实例**：neobot `nt_token_guard.rs`（379 行，浅读头 45 行）＝ **LLM token 成本门**（EVO-01），**非**凭据令牌制。
- 审计面：`shield_core/audit.rs` + `nt_shield_audit/`（符号面，未读实现体）。

**判定**：**C（强化对照）**。五对照点：

1. **封印仪式**（seal：默认封印，unseal keys 门槛解封；`recovery-mode` 旁路）↔ 我方 env 静态单钥解锁（无门槛仪式、无分片托管）——**密钥解锁的门槛模型**差异；
2. **租约**（lease：凭据带期生命周期）↔ 我方 TTL 散点（approval/session）——无「凭据租约全环」（续约/吊销语义全文未取，重评时补）；
3. **response-wrapping**（交付**一次性包装令牌**而非敏感值本体）↔ 符号面无对应——「交付即令牌化」姿态；
4. **策略**（路径级 ACL + CEL 表达式 + 模板化身份）↔ `nt_policy`（符号面）；
5. **审计设备**（file/http 多 sink 可插）↔ `nt_shield_audit`（符号面，未读实现体）。

**动作/落点**：登记台账（MPL-2.0）；KB 节点；备忘 §8-1（复评条件＝vault/shield 面下一迭代启动深吸收时按 §0 钉版重取源）。

## §6 落账与钩子

- **台账**：`repos.csv`（openbao/openbao +1 行；星数 GitHub API 实测 8,530）；`LICENSES.md`（「2026-10-19 追加（第七批：用户补充——openbao）」表）。**已落**。
- **KB（nodes）**：1 节点 payload 备于 `/tmp/nodes_batch13_2026-10-19.json`（node_type=repository；judgment=C；doc=本文件）。**实写完成（2026-10-19，固定态 bin sha256 `d6a2364e…`，三段式）**：dry-run `1 would_insert / 0 dup` → 实跑 **1 inserted / 0 duplicated**（收据 `smelt_node_1792411798_1`，written=1, conf=0.60）→ 复跑 dry-run `0 would_insert / 1 would_duplicate`（忠实镜像闭环）。
- **R-P79 四元组**：单源完成 原语→对照→判定→动作；判定「记录/对照」⇒ 无跨会话接线义务。
- **TODO 新录**：无（未达立项线；备忘 §8-1）。
- **复访标记**：`repos.csv` 全表 grep `openbao` ＝ 0 命中（本轮实查）；KB dry1 ＝ `would_insert` ⇒ 全新入列。

## §7 方法论注记

- **证据边界诚实化**：README 正文截断 ⇒ 特征面以 **concepts/audit 目录清单 + go.mod + API description** 三件取证；⛔ 不用 Vault 家族记忆补全（「家族常识 ≠ 本仓证据」）。
- **同名不同物**：`nt_token_guard.rs`（LLM 成本门）若配「凭据令牌」会造伪对照——浅读 45 行即避（R-GRAN 同族教训）。
- **零克隆**：仓 ~320MB（API `size`）且 Go 工具链不适用 ⇒ raw 四件 + contents 两清单即足；深吸收若启动按 §0 钉版重取。
- **MPL-2.0 处置差**：弱 copyleft 不禁抄码；本批仍零抄码（仅设计参考），不占 AGPL 档 DESIGN-ONLY。

## §8 未达立项线备忘（重评条件）

1. **seal / lease / wrapping 三点**：①封印仪式（门槛解封 + recovery-mode 旁路）②租约全环（期/续/到期吊销，语义待取全文）③response-wrapping（交付令牌化）——重评条件：`nt_shield` / `shield_core/vault.rs` 面下一轮迭代（解封模型或凭据时限功能立项时），按 §0 钉版（`0f2cb984…`）重取源（concepts 六 mdx 全文）。
