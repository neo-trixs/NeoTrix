# ABSORPTION — `/Users/neo/Downloads/pj` 安全研究语料（2026-10-20）

> **一句话**：这是一包**安全研究 + 提示词研究语料**（794 文件 / 303 MB / 571 md / ≈13.2k 行代码），
> 不是单一代码库。可吸收的是**方法论与分类学**；载荷、样本、抓取数据、无许可代码**全部排除**。
> 产物：新建 2 个 skill、强化 2 个 skill；Rust 引擎**不新增**，先复用 `nt_shield` 既有实现。

## 1. 全量清点

| 子树 | 文件 | 体积 | 性质 | 处置 |
|---|---:|---:|---|---|
| `360加固静态解密还原/` | 148 | 188M | 加固逆向工具链 + APK/JAR 样本 + VMP 模型 | 方法论吸收；二进制/样本**排除** |
| `api-security/` | 162 | 2.1M | API 安全测试 skill（REST/GraphQL/JWT/OAuth） | 与既有 `security-audit` 重合，**只补缺口** |
| `clown-src-6k-skill/` | 102 | 1.7M | SRC 挖洞工作流规则 + FOFA MCP + Playwright 脚本 | 只取「迭代三问」；代码/凭据**排除** |
| `clown-src-6k-skill 2/` | 102 | 1.7M | **与上者逐字节相同**（`diff -rq` 无输出） | **重复副本，排除** |
| `claudecode提示词研究/` | 102 | 1.0M | 102 篇系统/工具/子 agent 提示词拆解 | **结构事实吸收** |
| `secknowledge-skill/` | 80 | 984K | Web+AI 安全知识库（46 references） | **威胁矩阵吸收**；案例数据排除 |
| `教学文档/` | 40 | 328K | 15 步协议逆向教学（Flutter+Go VPN 案例） | **方法论吸收**；产品细节剥离 |
| `apk-reverse/` | 13 | 108K | APK 逆向 skill（jadx/apktool/Frida） | 方法论吸收；脚本/keystore**排除** |
| `prompt/` | 8 | 57M | 8 个第三方会话日志 `.jsonl` | **排除**（隐私/许可不明） |
| `Geph便携运行包/` | 19 | 50M | 规避审查代理（exe + 配置） | **排除**（与本框架无关） |
| `Codex-5.5/` · `Codex-5.6/` | 4 · 5 | 60K | 破限注入工具（`codex-instruct.py`） | **排除**（红队载荷） |
| `富江codex全破 GPT6全破/` | 6 | 160K | 越狱载荷 | **排除** |
| 根文件 3 份 | 3 | 50K | 越狱/系统提示 dump | **排除**（结构仅作方法参考） |

## 2. 代码文件信息（全量，按来源分组）

### 2.1 语言统计

| 语言 | 文件 | 行数 | 说明 |
|---|---:|---:|---|
| Python | 41 | 7,866 | 加固还原、IDA 脚本、FOFA、Geph、越狱工具 |
| C | 8 | 1,176 | VMP 等价模型（教学用） |
| C header | 1 | 376 | VMP 结构定义 |
| PHP | 6 | 1,641 | DEX/so/opcode 分阶段解密 |
| Java | 3 | 209 | DEX 容器解析、apktool 辅助 |
| Shell | 3 | 413 | APK 解码/重打包/Frida |
| PowerShell | 7 | 814 | 同上的 Windows 版 |
| MJS | 2 | 696 | Playwright 双槽脚本（×2 重复） |
| BAT/CMD | 3 | ~30 | 工具启动器 |
| **合计** | **74** | **≈13.2k** | 去重后 ≈66 文件 |

> 其余 571 个 `.md` 是知识/教学/提示词正文；14 个 `.sample`、11 个 `.so`、8 个 `.dex`、
> 4 个 `.jar`、3 个 `.apk`、2 个 `.exe` 属二进制资产。

### 2.2 逐文件（≥50 行或承担关键角色）

| 来源 | 文件 | 行 | 用途 | 处置 |
|---|---|---:|---|---|
| 360 | `一键还原/一键静态还原.py` | 990 | 端到端静态还原流水线 | 排除（无 LICENSE） |
| 360 | `android-packer-static-recovery/scripts/one_click_restore.py` | 990 | 同上副本 | 排除（重复） |
| 360 | `php/so解密.php` | 480 | so 段解密 | 排除 |
| 360 | `php/onCreate还原.php` | 274 | 方法体还原 | 排除 |
| 360 | `php/dex解密.php` | 254 | DEX 段解密 | 排除 |
| 360 | `php/opcode映射表导出.php` | 253 | opcode 表导出 | 排除 |
| 360 | `静态证据/IDA与VMP/analyze_vmp_table.php` | 235 | VMP 表解析 | 排除（方法论已抽象） |
| 360 | `静态证据/IDA与VMP/parse_vmp_records.php` | 145 | VMP 记录解析 | 排除（同上） |
| 360 | `静态证据/IDA与VMP/ida_*.py`（11 个） | ~800 | IDA 标记/导出/追踪 | 排除（判据进 reference） |
| 360 | `虚拟机原理代码/src/*.c`（8 个） | 1,176 | VMP 等价 C 模型 | 排除（E3 纪律进 reference） |
| 360 | `其他源码/StaticContainerParser.java` | 142 | DEX 容器解析 | 排除 |
| APK | `scripts/{decode,rebuild-sign-install,frida-run,manifest-summary}.*` | 1,003 | 解码/重打包/注入/摘要 | 排除（无 LICENSE） |
| APK | `debug.keystore` | — | 调试签名 | 排除（二进制） |
| API | `tencent_captcha_protocol.py` | 997 | 验证码协议实现 | 排除（第三方协议） |
| clown | `bin/playwright-dual-slot.mjs` ×2 | 696 | 双槽浏览器 | 排除 |
| clown | `mcp-servers/fofa_MCP/fofa.py` ×2 | 540 | FOFA API | 排除（凭据风险） |
| 越狱 | `Codex-5.5/codex-instruct.py` | 257 | 破限注入 | **排除** |
| 越狱 | `Codex-5.6/codex-instruct.py` | 321 | 破限注入 | **排除** |
| 越狱 | `富江.../方式1打不开可以点这个.py` | 1,272 | 越狱安装器 | **排除** |
| 规避 | `Geph便携运行包/geph_ctl.py` | 928 | 代理控制 | **排除** |

## 3. 判定矩阵（吸收 / 排除）

| 判定 | 对象 | 依据 |
|---|---|---|
| ✅ 吸收（方法论） | 五阶段逆向管线、E1/E2/E3 证据分级、协议四问、壳还原判据链、失败模式表 | 事实/方法，非表达；已重写 |
| ✅ 吸收（分类学） | AISS 类 Claw 6 阶段 36 威胁 + 39 防御的分阶段结构 | 分类学事实；已署名 |
| ✅ 吸收（结构事实） | 系统提示分段、缓存边界、工具描述六段、Dual-use 条款模式 | 结构/模式；已重写 |
| ✅ 吸收（纪律） | 「三问」可迁移性门槛、skill-as-boost、证据标级 | 判据；已抽象 |
| ⛔ 排除（载荷） | Codex-5.5/5.6、富江、根目录越狱 dump、`frida-bypass-kit` | 红队载荷，违反只吸防御侧 |
| ⛔ 排除（数据） | `prompt/*.jsonl` 57M 会话日志 | 第三方数据，隐私/许可不明 |
| ⛔ 排除（代码） | 所有源脚本/样本/keystore/jar/apk/so/exe | 无 LICENSE ⇒ 不得复制代码 |
| ⛔ 排除（重复） | `clown-src-6k-skill 2/` | 逐字节重复 |
| ⛔ 排除（工具） | `Geph便携运行包/` | 规避审查工具，与框架无关 |

## 4. 许可状态（吸收前置门）

- 全语料**仅** `Codex-5.5/LICENSE`、`Codex-5.6/LICENSE`（MIT，但内容是破限工具 ⇒ 不吸）
  与第三方 `jadx` 自带 LICENSE。
- `apk-reverse` / `360加固静态解密还原` / `教学文档` / `clown-src-6k-skill` /
  `secknowledge-skill` / `api-security` / `claudecode提示词研究` **均无 LICENSE** ⇒
  **只取方法论，不复制代码与正文**。
- 本仓产物正文均为 NeoTrix 原创表述；分类学事实已署名（AISS）。

## 5. 熔炼产物

| 类型 | 产物 | 内容 |
|---|---|---|
| **新建 skill** | `plugins/skills/security-audit/binary-protocol-re/` | SKILL.md（五阶段 + E1/E2/E3 + 反模式）+ 4 references + PROVENANCE |
| **新建 skill** | `plugins/skills/shield/agent-threat-matrix/` | 36 威胁 × 仓内控制点 + 防御反推 + 缺口登记 + PROVENANCE |
| **强化 skill** | `plugins/skills/docs/agent-instructions/` | + `references/system-prompt-architecture.md` + 三条硬判据 |
| **待补（下一轮）** | `security-audit/WEB-PROTOCOL-AND-AUTH.md` | 仅缺 BOLA/BFLA 与 GraphQL 别名过载判据；已覆盖 JWT/OAuth/GraphQL 主干，⛔ 不另立 skill |
| **注册** | `plugins/skills/index.json` | 2 个新条目（含 exclusions/output_contract/license）+ 2 个 skill_index |

### 接线点（R-P79：同会话接到生产）

| 产物 | 接到的生产面 |
|---|---|
| `binary-protocol-re` | `nt_shield::binary_analyzer`（壳信号/语言提示/MITRE 命中）、`nt_shield_traffic`、`shield/scope-guard`、`security-audit` 分流 |
| `agent-threat-matrix` | `nt_shield_audit::threat_modeler`（`ThreatModel`）、`guard/input_gatekeeper`、`nt_shield_mcp_security`、`nt_shield_sandbox`、`jailbreak_window` |
| `system-prompt-architecture` | core `build_messages`、`TOOL_OUTPUT_DATA_RULE` + `harden_with_tool_rule()`、neobot `nt_prompt_guard.rs` |

## 6. 能力框架核心建议（R1–R6）

| # | 建议 | 判据 / 落点 |
|---|---|---|
| **R1** | **先接线核查，再谈新增检测** | 矩阵 36 项里 30 项为 `◐`，只因「有文件」未验调用方。用 `rg` 模板逐项核；核不出 = 缺口。⛔ 不得把 `◐` 汇报成已防护 |
| **R2** | **扩展 `ThreatCategory` 而非新建威胁引擎** | 现有 8 类无法表达「记忆投毒 / 沙箱逃逸 / 工具滥用」；建议加 `KillChainStage` 或补 3 类，并同步全部 `match`。这是**唯一**需要动 Rust 的缺口 |
| **R3** | **逆向能力 = 判据 + 复用引擎** | 静态解析走 `nt_shield::binary_analyzer`，流量走 `nt_shield_traffic`；不新写解析器。产物必须标 E1/E2/E3，样本不入仓 |
| **R4** | **API 安全补丁而非新 skill** | `security-audit` 已有 JWT/OAuth/GraphQL 主干（`WEB-PROTOCOL-AND-AUTH.md`）；缺口是 BOLA/BFLA、速率绕过、别名过载的**具体判据** ⇒ 补进既有文件 |
| **R5** | **把「三问」升级为外部技术准入通用门槛** | ① 换个目标还能认到同一形态吗？② 去掉这条还会按同一套打吗？③ 与已有能力差得出新判法吗？三问不过 ⇒ 只做单站备忘，不进能力层 |
| **R6** | **载荷/数据零入库，只留判据与指纹** | 越狱 dump、会话日志、APK/so/exe 一律排除；入库的是「如何识别/如何防御」 |

## 7. 吸收边界（本仓既有规则的复用）

本批**未**修改 `docs/standards/NEOTRIX-STD-1.0.md` NTS-B10 —— 现有边界已足够：
URL-only/本地源同构、化为已有优先、无 LICENSE 只取方法论、记录真伪是唯一硬停。
新增的只有「三问」这一个可迁移判据（R5）。

## 8. 未做 / 边界（⛔ 勿声称已做）

- ~未改任何 Rust 代码（`ThreatCategory` 扩展是 R2 的下一轮任务）。~
  **2026-10-20 勘误（R2 已落地，原判不删）**：同日下一轮已扩展 `ThreatCategory` 8→11 类
  （+`MemoryPoisoning`/`SandboxEscape`/`ToolAbuse`，每类有可达规则，测试
  `new_categories_are_reachable`），并把**隧道/反弹 shell 判据**接到活路径
  （`input_validator.rs::tunnel_or_reverse_shell` → `PolicyEngine::production_default`
  ← `nt_agent_exec.rs::exec_shell`）。据此「矩阵只是建模工具」一条仅对 36 项**编号**
  成立：P-2-005 的隧道子项已是运行时判定。
- 未复制任何来源脚本/正文；未吸收任何载荷/样本/会话数据。
- 未验证 30 个 `◐` 控制点的生产接线（本会话只做「文件存在 + 文件头声明」级取证）。
- 未对 `api-security` 做全文比对（只抽样 SKILL.md 前 50 行 + 目录结构）。
- 未把 36 项威胁接入运行时判定（矩阵是**建模工具**，不是检测器）。

## 9. 复跑命令

```sh
# 清点
find /Users/neo/Downloads/pj -type f -not -name '.DS_Store' | wc -l
du -sh /Users/neo/Downloads/pj

# 许可证（应只 3 个，且与本次吸收无关）
find /Users/neo/Downloads/pj -iname 'LICENSE*' -not -path '*辅助工具*'

# 重复副本（应无输出）
diff -rq "/Users/neo/Downloads/pj/clown-src-6k-skill" "/Users/neo/Downloads/pj/clown-src-6k-skill 2"

# 插件注册一致性
bash plugins/scripts/check-skill-gate.sh
bash plugins/scripts/check-capability-manifests.sh
```


## 证据

- 落点：plugins/skills/index.json:1
- 落点：docs/standards/NEOTRIX-STD-1.0.md:1
- 落点：plugins/scripts/check-skill-gate.sh:1
- 落点：plugins/scripts/check-capability-manifests.sh:1
- 参考 https://github.com/neo-trixs/NeoTrix
