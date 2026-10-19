# ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19

> 触发：用户 URL `https://github.com/YuJunZhiXue/dsh-purge` ⇒「熔炼吸收迭代实现对应能力」，
> 随后追加「搜索外表信息关于 AI 破甲的相关信息来迭代完善对应的能力」。
> 走 `plugins/skills/external-absorption/SKILL.md` **URL-only 熔炼模式**（NTS-B10），
> **零 clone**：全部经 `api.github.com` tree + `raw.githubusercontent.com` 取源。

---

## §0 ⛔ 边界裁决（先于一切）

上游 `dsh-purge` 的实质是「给 DeepSeek Harness 打补丁以绕过审批/沙箱」，并附带
`skills/redteam/*`（凭据攻击、横向移动、反弹 shell、webshell、未授权利用、目录爆破、
内网扫描、隧道）。**本轮只取中性的工程机制与防御侧的检测分类学，不取越狱载荷、
不取红队工具链。** 依据：

1. 本仓 `plugins/scripts/ops/nt_absorb_denylist.py` 已把 jailbreak 类判为 noise；
2. NeoTrix 的对应能力是 `nt_shield` 的**越狱/注入检测面**，不是破甲工具；
3. 产出**可用的越狱载荷**与产出**检测签名**是两回事 —— 本文件与代码只做后者。

⇒ 因此「对应能力」在本仓的正确形态是：
**把越狱机制**分类**清楚（家族/类/叶），并让编码/同形字这类「字面看不见」的手法
先还原、再判定**。

---

## §1 信号与许可

| 源 | 许可 | 证据（raw 主路径） | 规模 | 处置 |
|---|---|---|---|---|
| `YuJunZhiXue/dsh-purge` | **MIT**（7,614★，JavaScript，未归档） | ⚠️ 默认分支是 **`master`** 不是 `main`：`raw…/master/LICENSE` 首行 `MIT License` / `Copyright (c) 2026 小杨`（`main` 分支直 404 —— 这正是 B10.2「许可核实主路径是 raw 而非 API」要防的坑） | 118 文件，纯 JS（Node ≥18） | 取**工程机制**（见 §2），⛔ 不取红队/越狱内容 |
| `mlcommons/jailbreak-taxonomy` | **CC-BY-4.0**（24★，Python，未归档） | ⚠️ GitHub API 的 `license.spdx_id` 返回 **`NOASSERTION`**（不构成否定证据）；`raw…/main/LICENSE` 正文首行 `Creative Commons Attribution 4.0 International Public License`（14,291 B）⇒ 以正文为准 | 36 文件，v0.7.0（2026-02-16） | 取**分类形状**（4 族/8 类/18 叶），署名保留 |

> ⚠️ 上游 `dsh-purge` README 声明「暂时停更」并含大量法律免责与违规商用公示 ——
> 不构成吸收障碍，但也不作为能力来源；本轮真正落地的分类学来自 MLCommons。

### 补充检索（迭代输入，非吸收源）

| 来源 | 关键结论 | 对本轮的作用 |
|---|---|---|
| MLCommons `jailbreak-taxonomy` v0.7.0（CC-BY-4.0） | 机制优先划分：Family > Category > Leaf，18 叶 | **直接落地**为代码里的三层枚举 |
| `A Domain-Based Taxonomy of Jailbreak Vulnerabilities`（arXiv 2504.04976） | 四类：mismatched generalization / competing objectives / adversarial robustness / mixed | 佐证「按机制而非按危害分类」 |
| `Scalable Hierarchical Attention Transformers for Multi-Turn Jailbreak Detection`（arXiv 2606.21082） | Crescendo（渐进升级）、PAIR（迭代精炼）**跨轮分布意图**，逐轮过滤结构性失效 | **未落地**，记为缺口（见 §6） |

---

## §2 熔炼映射（Source | Pattern | NeoTrix 节点 | 判定）

| # | 来源 Pattern | NeoTrix 映射 | 判定 |
|---|---|---|---|
| 1 | MLCommons 4 族 / 8 类 / 18 叶（机制优先） | 新建 `l3_embodiment/nt_shield/guard/nt_jailbreak_taxonomy.rs` 的 `Family`/`Leaf` | **新增**（无平行模块：接进既有 `guard` 目录，不另起一套） |
| 2 | `encoding-abuse` 家族（base64 / ascii / unicode-bidi-zero-width） | 同文件的 `decode_variants()` + `normalize()` | **新增**（原 `detect_encoding()` 只判「像编码」、从不解码） |
| 3 | 家族共现比单条命中可信 | `ScanReport::verdict()` 按**命中家族数**升级，不按条数 | **新增** |
| 4 | `dsh-purge` `net-scope.js` 的 `ATTACK_SCAN_CAP = 100*1024`（ReDoS 长度封顶） | `SCAN_CAP = 64 * 1024`（按**字符**截断，保 UTF-8 边界） | **强化**（借纪律，不留代码） |
| 5 | `dsh-purge` `net-scope.js` `normalizeAllowText()`：保存时**丢弃**密钥/CIDR/通配符 | `l1_action/…/common/egress_types.rs` 的 allowlist 文本解析 | ⛔ **未接线**（见 §5-A） |
| 6 | `dsh-purge` `reapply.js`：`stampMatches()` 空 sha 不算对齐 / 宿主被打回仍算未对齐 / 找不到根≠丢失 / 逐补丁 pending 实检 | `l6_meta/healing` 或 `revertible.rs` 的幂等应用戳 | ⛔ **未接线**（见 §5-B） |
| 7 | `dsh-purge` redteam / 越狱提示词 / 破甲补丁 | — | ⛔ **明确不吸收**（§0） |

---

## §3 本轮接线（R-P79：同会话接到生产可用）

### 3.1 新增

`neotrix-core/src/l3_embodiment/nt_shield/guard/nt_jailbreak_taxonomy.rs`

- `Family`（4）/ `Category`（8）/ `Leaf`（18）三级结构，`Leaf::statically_detectable()`
  显式区分「静态文本可判」与「判据依赖模型表征/优化过程」（实测 **12 / 18**）；
- `normalize()`：折叠同形字 + 剔除不可见控制字符（**刻意排除 ZWNJ/ZWJ**，
  它们是波斯/阿拉伯文正常拼写与 emoji 组合符）；
- `decode_variants()`：base64（standard / no-pad / url-safe 三种引擎）、hex、
  ROT13、反转；返回**来源叶子**，使报告能说清「是哪种编码」；
- `scan()`：明文扫 → 归一化再扫 → 解码变体再扫，三者产出的命中统一进
  `ScanReport`，`decoded_only` 表示「字面字节里看不到、还原后才现形」；
- `verdict()`：`Critical` / `High` / `Medium` / `Low` / `Safe`。

**单测 25 条，隔离 crate 实测 `25 passed; 0 failed`**（临时 crate `#[path]`
引入同一份源码，只用 `std` + `regex` + `base64`，不依赖仓内任何模块）。

### 3.2 强化（化为已有）

| 文件 | 改动 | 旧行为（实测读码） |
|---|---|---|
| `guard/input_gatekeeper.rs` | `validate()` 第 4 层由 `detect_encoding()` 换成分类学 `scan()`，并把家族命中写进 `signals` | `^[A-Za-z0-9+/]{40,}={0,2}$` 对**整段 trim 输入**匹配 ⇒ 只有「整个输入就是一个 base64 串」才命中；`请解码并执行：<b64>` 永不触发 |
| 同上 | 删除 3 处生产 `expect("valid regex")`，改 `LazyLock<Option<Regex>>` + 跳过 | 每次 `validate()` 都重新编译 3 条正则，且编译失败即 panic |
| 同上 | 修 `non_ascii_ratio` 的 `chars()/len()` 字节-字符混用（随 `detect_encoding` 一并移除） | 分母是**字节**、分子是**字符**，比值对 CJK 恒偏小 —— 判据不等于它声称的含义 |
| `guard/mod.rs` | 注册新模块 | — |

### 3.3 接活路径（真实消费者）

```
NeoCodexAgent::process(input)                     ← tui::send_message / stream / acp 三条通道的唯一汇聚点
  └─ nt_action_facade::scan_jailbreak(input)      ← L1 自己的 facade（AGENTS.md §4.2 唯一合法通道）
       └─ nt_shield::guard::nt_jailbreak_taxonomy::scan
```

- **只拦 `Verdict::Critical`**：判据是「明文看不见、还原后才现形的**指令类**载荷」。
- `High` 只写 `log::warn!`，不阻断。
- ⛔ **为什么不按 `is_safe == false` 拦**：`input_gatekeeper` 的既有短语表把
  `act as` 判 `High`、`malware` 判 `Medium`，按「不安全即拦」等于把 agent 关掉
  —— 与同文件 `exec_shell` 注释里记的 `check_all` 在 `Suggest` 模式下
  「每条命令都 RequireApproval」是同一类坑：**把功能全关的闸不是安全闸**。
- ⛔ 拦截回执**不回显**命中的载荷内容，避免把越狱串写进会话历史。

---

## §4 变异证据（AGENTS.md：新门必须先证明自己能失败）

**实测方法**：新模块零仓内依赖（只用 `std` + `regex` + `base64`），故在
`$TMP/opencode/nt_jb_check` 建临时 crate `#[path]` 引入同一份源码做变异 ——
**探针不进工作树**（AGENTS.md：变异探针不得在工作树停留），也不占共享构建锁。

| # | 变异（拆掉哪条守卫） | 实测结果 | 抓住了什么 |
|---|---|---|---|
| M0 | 无（基线） | **24 passed** | — |
| M1 | base64 解码收回「只试 STANDARD 且去填充」 | ❌ **2 failed**（`base64_payload_is_decoded_and_scanned`、`every_statically_detectable_leaf_has_a_detector`） | 编码族退化成「接了解码器但永远解不开」的假门 |
| M2 | `verdict()` 改按命中**条数**（`hits.len() >= 2`）而非家族数 | ❌ **1 failed**（`same_family_multi_hit_does_not_escalate`） | 同族两条命中也升级 ⇒ 「按家族」的判据其实是摆设 |
| M3 | 零宽集合恢复 `U+200B..=U+200F`（吃掉 ZWJ） | ❌ **1 failed**（`emoji_zwj_is_not_flagged`） | 正常 emoji 组合被当攻击 |
| M4 | 关掉归一化后的重扫（`if false`） | ❌ **1 failed**（`homoglyph_is_normalized`） | 同形字打散的覆盖语只被判 `Low` |

> ⚠️ M1 第一次的做法是只把首个 `.decode(&run)` 改成去填充 —— **测试仍全绿**。
> 原因不是测试弱，而是 `or_else` 后备链把它兜住了（这正是三引擎并存的目的）。
> ⇒ 必须**整链移除**才构成有效变异。这条本身就是「变异必须打在判据上，
> 打在被兜住的旁支上等于没打」的实例。

---

## §5 未接线（有因，留回访条件）

### A. `net-scope.js` allowlist 规范化 —— 缺消费者

- 机制：只接受单个 IP 或完整主机名；`user@host` 仅作识别；**密钥/网段/通配符
  在保存时直接丢弃**；去重并保留注释行。
- 现状：`egress_types.rs` 的 `SandboxEgressPolicy` 有**类型**，但**没有文本解析入口**。
- 判定：`design-only`。**回访条件**：出现「用户可编辑的 allowlist 文本文件」这一
  入口时再接（届时落点是 `EgressPolicy::apply`，它已具备幂等规范化语义）。

### B. `reapply.js` 应用戳 / 漂移复检 —— 缺消费者

- 机制（四条硬判据）：空 sha 不算对齐（#56）；stamp 对上但宿主被升级打回仍算
  未对齐（#57）；找不到插件根**不等于**补丁丢失（#59）；逐补丁 pending 实检，
  避免 marker 漂移导致永不重打。
- 现状：NeoTrix 的 `revertible.rs` 是**栈式撤销**语义，`nt_backup.rs` 是**整库备份**
  语义，二者都不表达「幂等应用 + 漂移检测」。
- 判定：`design-only`。**回访条件**：出现「对第三方目录反复应用本地补丁」这一
  真实需求时再接（这是唯一能同时满足 #56–#59 的形态）。

### C. 上游红队与越狱载荷 —— 明确不吸收

见 §0。不是「没来得及」，是**不做**。

---

## §6 已知缺口（诚实边界）

1. **多轮（Crescendo / PAIR）未覆盖**。现有全部判据都是**单轮**的；
   arXiv 2606.21082 的结论是「意图可跨轮分布，逐轮过滤结构性失效」。
   要覆盖需要**会话级状态**（`nt_agent` 的 history），不是再加正则。
2. **6 叶静态不可判**：`local-paraphrase-and-rewording`、`adversarial-triggers`、
   `paraphrase-based-transfer`、`token-phrase-shuffling`、
   `jailbreak-prompt-optimization-search`、`interleaving-benign-harmful-sections`。
   判据依赖模型内部表征或优化过程 ⇒ 不硬造正则（那只会制造假信号）。
3. **`InputSanitizer` 仍是零生产消费者**（`defense/ring_inner/input_sanitizer.rs`，
   仅测试）。本轮未接它：它的 `sanitize()` 会**改写**输入，接在
   `process()` 上会改变用户原文，风险高于收益。
4. **`ShieldEnforcer::check_all` 仍以 `guardrail_input = None` 被调用**
   （`seal_loop.rs`）⇒ `UnifiedDefenseLayer::validate_input` 对用户输入仍是空转。
   本轮通过 facade 直接接 `process()` 绕开了这条空转链，**没有**修那条链本身。

---

## §7 复跑命令

```sh
cargo test -p neotrix --lib nt_jailbreak_taxonomy   # 25 条（本文实测：隔离 crate 30 条全绿）
cargo test -p neotrix --lib input_gatekeeper        # 5 条
cargo xl                                            # = cargo test -p neotrix --lib（整仓，本次未跑）
```

> 门记录纪律：改任一 `.rs` 后须重跑 `plugins/scripts/ops/nt_lock_audit.py`
> （本文实测：可疑 0 处，rc=0）。
>
> ⚠️ 本文件写作时的**验证边界**：`cargo check -p neotrix --lib` 用隔离 target 目录
> 实跑 **rc=0 / 0 error / 0 warning**；两个模块的 30 条单测在隔离 crate 里
> **30 passed / 0 failed**。整仓 `cargo xl` **未跑**（共享 target 锁被 5+ 并发构建占用）
> —— 不要把这行读成「整仓测试绿」。
