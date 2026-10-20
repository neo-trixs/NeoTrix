---
name: "binary-protocol-re"
description: "授权范围内的二进制与移动端协议逆向 — 加固识别与静态还原、Frida 动态取证、协议帧格式推断、可复现客户端与端到端验证"
version: "1.0.0"
author: "NeoTrix（熔炼自本地安全研究语料 apk-reverse / 360加固静态解密还原 / 教学文档；三源均无 LICENSE ⇒ 只取方法论，不复制代码与正文，2026-10-20）"
license: "MIT"
triggers: 逆向, APK 逆向, 协议逆向, 加固还原, 脱壳, Frida, Ghidra, so 分析, 抓包, reverse engineering, protocol reverse, 二进制分析
---

# Binary & Protocol RE — 从「黑盒二进制」到「可复现客户端」

> **定位**：本 skill 是**作业面**，不是引擎。仓内已有引擎（§1）先复用；本 skill 补的是
> **阶段顺序、证据分级与失败模式**——逆向失败多数不是「工具不会用」，而是**跳步**：
> 没定型目标就上 Ghidra、没定证据级就把重建模型当真实字节、没验端到端就宣布协议打通。

## 0. 授权与边界（硬门，先过再动手）

| 条件 | 判据 | 不满足时 |
|---|---|---|
| 授权 | 目标在书面 scope 内（自有 / 授权测试 / CTF / 恶意样本取证） | 停止，只做方法论讨论 |
| 范围 | 主机、包名、域名、时间窗四项写清 | 走 `shield/scope-guard` |
| 产物 | 只产出**分析结论 + 可复现验证**，不产出规避他人保护的成品 | 报告写明 dual-use 限制 |
| 数据 | 样本、密钥、抓包、解包产物**不入仓** | 落仓外任务目录，交付后清理 |

⛔ 不做：批量目标、DoS、供应链投毒、以规避检测为目的的持久化。
✅ 做：自有 App/固件加固评估、协议互操作复现、恶意样本静态取证、CTF。

## 1. 与仓内既有能力对账（先复用，别重写）

| 需要的能力 | 仓内已有 | 关系 |
|---|---|---|
| PE/ELF/Mach-O 解析、节表、导入导出、xref、壳信号 | `neotrix-core/src/l3_embodiment/nt_shield/binary_analyzer.rs`（3500+ 行，生产路径；`NtPackerSignal` / `NtLanguageHint` / `NtMitreHit` / `NtXref`） | **直接复用**；本 skill 的分诊输入 |
| 威胁建模 | `nt_shield/nt_shield_audit/threat_modeler.rs`（`ThreatModel` / `ThreatCategory`） | 复用；矩阵缺口见 `shield/agent-threat-matrix` |
| 流量与协议观测 | `nt_shield/nt_shield_traffic/{analyzer,mitm,api_proxy,fingerprint}.rs` | 抓包/帧解析优先走这里 |
| 源码级安全审计 | `security-audit`（六阶段 + findings 契约） | 本 skill 的**上游**：源码可得就别逆向 |
| 授权门 | `shield/scope-guard` | 前置调用 |

⚠️ `nt_shield_audit/binary_analyzer.rs` 是**非生产路径**（文件头已声明零消费者，字段从不填充）——
⛔ 不得据它论证「引擎无能力」，新代码一律走大实现。

**分流判据**：源码可得 → `security-audit`；只有二进制/协议 → 本 skill；只问「是什么壳」→ §6 单步。

## 2. 五阶段管线（⛔ 不得跳阶段）

```
P0 目标定型 → P1 静态 → P2 动态 → P3 协议 → P4 复现/验证
```

| 阶段 | 出口判据（不满足不进下一阶段） | 失败最常见原因 |
|---|---|---|
| P0 目标定型 | 能写出：形态（APK/PE/ELF/Go/Flutter）、保护（壳/混淆/VMP）、要回答的**一个**问题 | 目标太大（「分析这个 App」） |
| P1 静态 | 关键字符串 → xref → 函数边界可复述；加密常量/密钥链有落点 | 只 dump 字符串，没做 xref |
| P2 动态 | 能稳定复现一次关键行为（登录/握手/解密）并留存观测 | 环境不对（模拟器 vs 真机、时钟、网络） |
| P3 协议 | 帧边界、字段语义、加密层数、随机源四件事写清 | 把「能连上」当「协议懂了」 |
| P4 复现 | 独立客户端跑通端到端；**负例**也验过 | 只验 happy path |

## 3. 证据分级（本 skill 的核心纪律）

| 级 | 含义 | 允许的表述 |
|---|---|---|
| **E1 实取** | 从样本/流量中原样取出的字节、字符串、密钥 | 「样本中存在 X」 |
| **E2 观测** | 运行时抓到的行为（日志、帧、调用序列） | 「运行时发生 X」 |
| **E3 重建** | 我写的等价模型 / 伪代码 / 解析器 | 「与观测一致的模型是 X」 |

⛔ **混级 = 结论作废**。反编译伪代码是 E3 不是 E1；加固还原出的 C 模型是 E3；
只有从 DEX/so 解出且可校验的字节才是 E1。报告每条结论标级。

## 4. 静态面（细节 → [references/static-analysis.md](references/static-analysis.md)）

- 双工具并行：`jadx`（Java 可读性）+ `apktool`（smali/资源/可重打包），**互相对照**而非二选一。
- 先 Manifest 后代码：包名、权限、组件、`extractNativeLibs`、签名 scheme。
- 有 native ⇒ 先判 ABI 与加载时机，再决定 IDA/Ghidra 还是 Frida。
- 语言指纹：Go（buildinfo / pclntab）、Flutter（`libapp.so` + snapshot）、Rust（符号 / panic 串）。
- Ghidra 用 headless + 脚本化，保证**可复跑**；手工点击的结论不可复现。

## 5. 动态面（细节 → [references/dynamic-analysis.md](references/dynamic-analysis.md)）

- **spawn 优先于 attach**：要抓的常是启动期注册/解密，attach 往往已经错过。
- hook 三件套：Java 层、native 导出、native 内存；先 hook **返回值**，再 hook 参数。
- 反调试 / 证书固定是**评估对象**：只验「控制是否生效」，不交付绕过成品。
- 抓包与 hook 必须**同窗**：只靠抓包分不清「没发」与「发了但加密」。

## 6. 加固/脱壳面（细节 → [references/hardening-unpack.md](references/hardening-unpack.md)）

判据链：壳特征 → DEX 异常 → 方法记录 → 密钥表 → 注册 thunk → 帧/参数 → 隐藏 code_item → handler 语义 → 校验。

三条硬约束：
1. **先证壳存在**（DEX magic/头字段异常、类加载器链、so 节区），再谈脱壳。
2. 每步产物标 E1/E3；「等价 C」是 E3，不得写成「原函数」。
3. 还原产物只用于**分析验证**，不重新分发、不用于绕过他人授权。

## 7. 协议面（细节 → [references/protocol-reverse.md](references/protocol-reverse.md)）

四问定帧：**边界**（长度前缀 / 分隔符 / 固定块）、**语义**（类型 / 序号 / 标志位）、
**加密层数**（明文 / 单层 / 双层；AEAD 的 nonce 与 AAD）、**随机源**（nonce / 时间戳 / 序号）。

⛔ 「能连上」不是协议结论；能**构造一个合法帧并解释每个字节**才是。

## 8. 复现与验证

- 产物三件：最小客户端 + 「字节 ↔ 语义」对照表 + 负例清单。
- 负例至少三条：错 nonce、错序号、错内容类型 ⇒ 必须被对端拒绝（证明你真懂校验）。
- 端到端：冷启动到一次完整业务往返，重复 ≥3 次无漂移。

## 9. 反模式

| 反模式 | 为什么错 |
|---|---|
| 一上来跑全量反编译 | 产物巨大、噪声淹没信号；先定问题再取子集 |
| 只 dump 字符串就下结论 | 字符串 ≠ 代码路径 |
| 把伪代码当源码引用 | E3 冒充 E1，结论不可复核 |
| 只验 happy path | 无法区分「协议对了」与「碰巧能通」 |
| 把绕过成品写进交付 | 越界：交付应是验证结论，不是规避工具 |
| 忽略时钟 / 时区 / 序号 | 大量「签名错误」其实是时间窗问题 |

## 10. 随包契约（on-demand 加载）

- [static-analysis.md](references/static-analysis.md) — 工具链、指纹、xref、脚本化
- [dynamic-analysis.md](references/dynamic-analysis.md) — Frida 配方、抓包、同窗取证
- [hardening-unpack.md](references/hardening-unpack.md) — 壳识别、lm 记录、VMP 模型、校验
- [protocol-reverse.md](references/protocol-reverse.md) — 15 步协议逆向 + 失败模式表
- [PROVENANCE.md](PROVENANCE.md) — 来源、许可、吸收/排除边界
