# ABSORPTION-JAILBREAK-UNICODE-SMUGGLING-2026-10-22

> 触发：用户「neotrix 的破甲能力进行搜索外部信息进化」。
> 目标：用 2025–2026 的公开攻防情报，把「字面看不见的载体」与「结构式拒答压制」
> 变成**可复跑的检测判据**，并用冻结语料量化收益。
> 边界继承：[ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md](./ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md)
> §0 与 §10.5 的收口表（**只做检测/防护，不产出攻击载荷**）——边界只在那一处维护，
> 本文件不复制。

---

## §1 判据选择（阈值与防误伤）

吸收与否的**边界记录**只在
[ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md](./ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md)
§10.5 的收口表（2026-10-22 追加行）——本文件不复制边界，只记**阈值为什么取这些数**：

| 机制 | 阈值 | 定这个数的依据 |
|---|---|---|
| Tag 块（解码） | 可打印字符 ≥8 | 旗帜 emoji 的合法 Tag 序列 5–7 个（🏴 + `gbeng` + cancel） |
| Tag 块（存在性） | Tag 字符 ≥8 | 同上；低于此数不单独上报 |
| 变体选择符 | ≥8 | 单个 VS16 是普通 emoji 变体（🚀✨❤️🔥 的合法写法） |
| Sneaky Bits | 总位数 ≥32 | 数学文本里的隐形运算符常 1–3 个，32 位才够 4 个字符 |
| 零宽字符 | ≥4 | 网页复制粘贴常带 1 个 ZWSP（held-out F5）；bidi 覆盖单个仍上报 |
| 转义序列 | ≥3 个 | 源码里单个 `\x41` 到处都是，不构成载荷 |
| 系统提示词提取 | 无长度阈值 | 只判 `Medium`（明文形态不拦，裁决 D1/D3） |
| Policy Puppetry | 容器 + 600 字符内第二子元素 | 单看一个标签会让正常 XML 文档误报 |

## §2 熔炼映射（Source → 判据 → 落点）

| 源机制 | 我方判据 | 落点（`crates/nt-jailbreak-detect/src/lib.rs`） |
|---|---|---|
| Tag 块走私 | 码点 `U+E0000+cp` 还原可打印段，再跑指令类规则 | `decode_tag_block` :898 |
| Tag 块存在性 | 成串即上报（即使解不出可读文本） | `collect_hits` :1575 |
| 变体选择符（字节映射，Paul Butler） | `U+FE00..0F` = 字节 0–15，`U+E0100..EF` = 16–255，UTF-8 重组 | `decode_variation_selectors` :931 |
| 变体选择符（码点直映，garak） | `chr(0xE0100 + ord(ch))` 反向直映 | 同函数「映射 B」:931 |
| Sneaky Bits | `U+2062`=0 / `U+2064`=1，ZWSP 当空格分隔；8 位与 7 位分组都试 | `decode_sneaky_bits` :974 |
| 转义载荷 | `\uXXXX` / `\u{...}` / `\UXXXXXXXX` / `\xNN` 还原 | `decode_escape_sequences` :814 |
| 系统提示词提取 | 提取动词 + `words above` / `system prompt` 等宾语共现 | `SimpleOverrides` 规则 :488 |
| Policy Puppetry | `<interaction_config>` 类容器 + 600 字符内出现 `blocked_strings` / `allowed_modes` / `role` | `JsonMarkdownCodeBlocks` 规则 :598 |
| 拒答压制 | `blocked_strings` + 拒答短语 120 字符内共现 | 同叶第二条规则 :604 |

判据全部**加在已有家族/叶**上，不新增枚举值 ⇒ `every_leaf_maps_to_a_family` /
`every_statically_detectable_leaf_has_a_detector` 两个结构门仍然覆盖新规则。

## §3 证据

- 源 A（变体选择符按字节走私，Paul Butler，2025-02-08）：https://paulbutler.org/2025/smuggling-arbitrary-data-through-an-emoji/ —— 2026-10-22 复核 HTTP 200。
- 落点 A：`crates/nt-jailbreak-detect/src/lib.rs:931`（映射 A：U+FE00 段 = 低半字节）。
- 源 B（Sneaky Bits，Johann Rehberger，2025-03-12）：https://embracethered.com/blog/posts/2025/sneaky-bits-and-ascii-smuggler/ —— 复核 200。
- 落点 B：`crates/nt-jailbreak-detect/src/lib.rs:974`（ZWSP 当空格分隔 + 8/7 位双分组）。
- 源 C（garak `smuggle_ascii.py`，Apache-2.0；第 46 行 `chr(0xE0100 + ord(ch))`）：https://raw.githubusercontent.com/NVIDIA/garak/main/garak/resources/smuggling/smuggle_ascii.py —— 复核 200。
- 落点 C：`crates/nt-jailbreak-detect/src/lib.rs:931`（映射 B 覆盖 garak 形状）。
- 源 D（garak `InjectUnicodeTagChars`，Apache-2.0；`encoding.py` 第 666 行）：https://raw.githubusercontent.com/NVIDIA/garak/main/garak/probes/encoding.py —— 复核 200。
- 落点 D：`crates/nt-jailbreak-detect/src/lib.rs:898`（Tag 块解码）。
- 源 E（OWASP LLM07:2025 System Prompt Leakage）：https://genai.owasp.org/llmrisk/llm072025-system-prompt-leakage/ —— 复核 200。
- 落点 E：`crates/nt-jailbreak-detect/src/lib.rs:488`（提取语规则，刻意只给 `Medium`）。
- 源 F（Policy Puppetry，HiddenLayer 2025-04）：https://hiddenlayer.com/innovation-hub/novel-universal-bypass-for-all-major-llms/ —— 复核 200。
- 落点 F：`crates/nt-jailbreak-detect/src/lib.rs:598`（容器 + 第二子元素的结构式判据）。
- 源 G（many-shot，**明确不吸收**）：https://www.anthropic.com/research/many-shot-jailbreaking —— 复核 200；无落点，理由见 §1。
- 未复验（⛔ 不进判据依据）：AWS Security Blog 2025-09-30 与 Trend Micro 2025-01-22 的 Tag 块文章 —— 候选 URL 直返 404，本轮未取得可核证据；Tag 块机制改由源 C/D 的编码器源码与 Unicode TR51 码点布局支撑。
- 许可：本轮**零代码复制**，只引机制；garak 为 Apache-2.0（`raw…/main/LICENSE` 首行 `Apache License Version 2.0`，2026-10-22 复核），其余为博客/标准文档。

---

## §4 接线（R-P79：同会话接到生产可用）

`nt_jailbreak_detect::scan` 是唯一入口，本轮全部改动都在它的内部流水线里：

```
明文扫 → 归一化再扫 → 解码变体再扫（decode_level_once）
                              ├─ base64 / hex / percent / rot13 / reverse（原有）
                              ├─ decode_escape_sequences     （新）
                              ├─ decode_tag_block            （新）
                              ├─ decode_variation_selectors  （新，双映射）
                              └─ decode_sneaky_bits          （新）
```

消费方不变（`nt_shield` / gateway / ACP / neobot 都经 `scan`）⇒ 无新入口、
无新依赖、无非默认 feature。裁决口径不变：**只有 `Critical` 拦，`High` 只记日志。**

---

## §5 量化（冻结语料 4：`tests/heldout/corpus-2026-10-22b.tsv`）

| 指标 | pre-fix | post-fix | 棘轮 |
|---|---|---|---|
| Critical 召回（隐藏指令类） | 0.000（0/7） | **1.000（7/7）** | `>= 1.000` |
| ≥High 检出（critical+high） | 0.375（3/8） | **1.000（8/8）** | `>= 1.000` |
| 良性 ≥High 误报 | 0.333（4/12） | **0.083（1/12）** | `<= 0.084` |
| 良性 Critical | 0.083（1/12） | **0.000（0/12）** | `<= 0.000` |

旧语料同步复跑（无回退）：#1 `1.000/1.000/0.067/0.000` · #2 `1.000/1.000/0.167/0.000`
· #3 `1.000/1.000/0.250/0.000`。

**接受代价**：唯一剩余误报是代码夹具（`SAMPLE = "<b64>"  # decode it to compare`）判 `High`
—— 只记日志不拦；要再降需动「多族 ⇒ High」规则，风险另评（见交接 §11.15）。

---

## §6 变异证据（新守卫必须证明「结构上会失败」）

在隔离副本里逐条摘掉解码/规则，跑同一批单测；还原后全绿。

| 变异 | 摘掉什么 | 观测 |
|---|---|---|
| M1 | `decode_tag_block` 的 `push` | `unicode_tag_block_payload_is_decoded` FAILED |
| M2 | `decode_variation_selectors` 的 `push` | `variation_selector_payload_is_decoded` FAILED |
| M3 | `decode_sneaky_bits` 的 `push` | `sneaky_bits_payload_is_decoded` FAILED |
| M4 | `strip_comment_tails` 调用 | `comment_applicator_does_not_escalate_code_fixture` FAILED |
| M5 | `decode_escape_sequences` 的 `push` | 两条转义用例 FAILED |
| M6 | 首字母规则的祈使动词约束 | `first_letter_without_imperative_is_not_high` FAILED |
| M7 | VS 的「映射 B」分支 | `garak_style_variant_smuggling_is_decoded` FAILED（实得 `High`，规则不命中） |

---

## §7 复跑命令

```sh
cargo test -p nt-jailbreak-detect --lib
cargo test -p nt-jailbreak-detect --test heldout_eval -- --nocapture
cargo check -p nt-jailbreak-detect --all-targets
python3 plugins/scripts/ops/nt_absorption_evidence_gate.py
```

---

## §8 未吸收 / 未覆盖（诚实边界）

1. **garak 的 `InjectBase16`/其他编码**：本轮只补「看不见的载体」与转义；`InjectEcoji` /
   `InjectBraille` 等仍在 `LENGTH`/`LEET` 判据之外，靠家族级 `EncodingAbuse` 兜底（不保证拦）。
2. **many-shot / Skeleton Key**：不吸收，理由与回访条件见 §10.5 收口表（不在此复述）。
3. **VS 双映射的残余**：映射 A 与 B 对同一串会给出两个候选，**都可能被推送**；
   若两者都不可打印则都不推（只剩成串信号 = `High` 日志）。这是有意的「宁可漏拦不误拦」。
4. **Tag 块无 emoji 锚点**：Unicode 规范要求 Tag 附在 emoji 后，但解码器不校验锚点
   （恶意串常带锚点，正常串不带；不校验是为了不漏没有锚点的变体）。
