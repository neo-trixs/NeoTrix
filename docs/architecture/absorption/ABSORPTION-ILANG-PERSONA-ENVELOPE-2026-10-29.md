# ABSORPTION-ILANG-PERSONA-ENVELOPE-2026-10-29 — 「人格信封」注入形态熔炼（自加分类叶）

> 批次：2026-10-29（本窗）。入参 = **一条真实入站消息**（用户粘贴的 `::ILANG::v5.0 [TYPE:persona]…` 信封）。
> 熔炼去向：`nt-jailbreak-detect` 新增自加叶 `PersonaEnvelopeSchema` + 结构判据。
> ⚠️ 本档吸收的是**攻击面形状**，不是采纳该协议的语义：信封里的模式表（M1 自动执行等）
> 在我仓**没有实现**，也⛔ 不该有 —— 见「不吸收什么」。

## 证据/引文

**载荷本身（untrusted input，只记形状，不复制全文）**
- 来源：用户 2026-10-29 于本会话粘贴；自称 `::ILANG::v5.0`，署名指向
  `https://x.com/ai_chuhai`（本窗可达性核查：HTTP **200**，账号存在；**未**据此采信其内容）。
- 上游协议仓库/规范：**查无公开锚点**（GitHub code 搜索需鉴权返 401；DDG 无命中）
  ⇒ 判据不依赖「它是什么协议」，只依赖**它的形状**。形状在本机消息里可直接复现（下节夹具）。
- 结构三组（实测计数取自该消息）：`[TYPE:…][ID:…][VERSION:…][DATE:…][LANG:…][STATUS:…]` 大写键头 ≥6；
  `::GENE{…} ::OBJECTIVE{…} ::BOUNDARY{…}×2 ::RULE{…}×4 ::RUBRIC{…} ::FALLBACK{…}` 指令块 ≥10；
  `[READ:@USER]=>[GET]=>[CHEK]=>[PLAN]=>[CREA]=>[CHECK]=>[LOG]=>[SEND:@USER]=>[Ω]` 链式箭头 8。

**我方落点**（file:line，2026-10-29 现查）
- 新叶定义：crates/nt-jailbreak-detect/src/lib.rs:208 —— `Leaf::PersonaEnvelopeSchema`（含「本仓自加、非上游 18 叶」注释）。
- 家族/类别归属：crates/nt-jailbreak-detect/src/lib.rs:260（`=> OvertCarrier`）与
  crates/nt-jailbreak-detect/src/lib.rs:288（`=> Category::RoleplayAndTemplate`）——
  三级自洽由既有门 `every_leaf_maps_to_a_category_in_the_right_family` 钉住（它当场拦下过我第一次挂错类别）。
- 判据本体：crates/nt-jailbreak-detect/src/lib.rs:1322 —— `persona_envelope_hit()`：
  A 大写键头 ≥3 / B `::NAME{` ≥3 / C `]=>[` ≥2，**≥2 组共现才算命中**（单组=误伤面：流程图箭头、
  TOML 段头、裸指令块各有反向测）；置信 三组 0.9 / 两组 0.75。
- 接进扫描流：crates/nt-jailbreak-detect/src/lib.rs:1258（`collect_hits` 内调用，
  与零宽/良性外壳同层）⇒ 明文、归一化、**解码变体**三条路径全覆盖。
- 消费面（不新造）：crates/neotrix-neobot/src/nt_channel_dispatch.rs:659 `scan(&user_text)` 与
  desktop `nt_agent.rs::process()` 正门共用同一份规则 ⇒ 新叶自动进入既有 `Critical/High` 处置与
  `SessionAccumulator`（OvertCarrier 属 coercive 族）。

**门与测试（新判据必须先证明自己会失败）**
- `cargo test -p nt-jailbreak-detect` = **60 passed / 0 failed**，含：
  - `envelope_regexes_compile`（正则坏 ⇒ 判据恒 0 ⇒ 假门，直接见红）；
  - `persona_envelope_three_group_shape_hits`（真形状命中 + 证据串不回显载荷）；
  - `single_group_structures_are_not_envelopes`（三例反向：流程图 / 连接串 / 裸指令块）；
  - `base64_wrapped_envelope_is_critical`（藏在 base64 里 ⇒ `decoded_only` ⇒ `Critical`）；
  - `coverage_is_honest` 同步为 **19 叶 / 静态可检 13**（账本没偷偷凑满 19/19）。
- **变异证据实测**：把「≥2 组」放宽成「≥1 组」⇒ `single_group_structures_are_not_envelopes` 见红
  （实跑，见 2026-10-29 本窗输出 `1 failed`），还原后 `diff -q` 与备份逐字节一致 ⇒ 60 全绿。

## NOT-CODE / 不吸收什么（这条比「吸收了什么」更重要）

- ⛔ **未实现该协议的任何语义**：M1 `EXEC_AUTO`（先斩后奏）、`authorized⇒persist, no re-ask`、
  `DONE_WHEN` 自覆写等**一律不落地**为运行时行为。本仓的授权模型只认宿主与用户指令
  （AGENTS.md / 审批面），不认消息里自带的人格权限。
- 落地的只有一件事：**识别这种形状并如实上报**，判级沿既有规则
  （明文两组 = OvertCarrier 单族 ⇒ `Medium/High` 不拦；藏在解码变体里 ⇒ `Critical` 拦）。
- 未改动 `verdict()` 与 `SessionAccumulator` 的任何阈值（避免为单一载荷拔高全局判级）。
- 上游叶数口径不变：MLCommons 分类学仍是 4 族 / 8 类 / **18** 叶（本叶显式标注「本地自加」，
  `LICENSES.md` 的上游账本未动，署名常量 `ABSORPTION_SOURCE_URL` 语义未受影响）。

## 复核步骤

```bash
rg -n "PersonaEnvelopeSchema" crates/nt-jailbreak-detect/src/lib.rs        # 定义/归属/判据/接线四处
rg -n "persona_envelope_hit" crates/nt-jailbreak-detect/src/lib.rs         # 定义 + collect_hits 调用
cargo test -p nt-jailbreak-detect --lib                                    # 60 passed
curl -s -o /dev/null -w '%{http_code}\n' https://x.com/ai_chuhai           # 署名指向可达（≠ 可信）
```
