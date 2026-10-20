# PROVENANCE — binary-protocol-re

> 熔炼日期：2026-10-20 · 熔炼者：NeoTrix · 源位置：`/Users/neo/Downloads/pj`（本地语料，非 git 仓库）

## 1. 来源与贡献

| 来源子树 | 提供了什么 | 许可状态 | 处置 |
|---|---|---|---|
| `apk-reverse/`（13 文件，108K） | APK 双工具链、Manifest 检查、Frida 动态、so 切换、重打包顺序 | **未找到 LICENSE** | **只取方法论**；未复制脚本、未复制正文 |
| `360加固静态解密还原/`（148 文件，188M） | 壳识别、DEX/`lm` 记录、密钥表、注册 thunk、ART 帧、隐藏 `code_item`、handler 语义、E1/E3 区分 | **未找到 LICENSE**（仅第三方 `jadx` 自带 LICENSE，与本语料无关） | **只取方法论**；样本 APK/JAR/so/keystore 一律未入仓 |
| `教学文档/`（40 文件，328K） | 15 步协议逆向顺序、WS 握手/数据通道/代理、排错表 | **未找到 LICENSE** | **只取方法论**；产品名与具体参数已剥离 |
| `clown-src-6k-skill/rules/` | 迭代门槛三问、证据与报告纪律、skill-as-boost | **未找到 LICENSE** | 只取**可迁移的判据**，未复制条目正文 |

## 2. 明确排除（⛔ 未吸收）

| 内容 | 原因 |
|---|---|
| APK / DEX / so / JAR / keystore / exe 样本 | 二进制资产；版权与授权不明；且属「数据」而非方法论 |
| 加固还原的成品脚本（`一键静态还原.py`、`php/*.php`） | 无 LICENSE；且直接复制会使本 skill 变成工具分发而非判据 |
| `apk-reverse/scripts/*`、`frida-bypass-kit` 类绕过配方 | 无 LICENSE + dual-use：交付应是**验证结论**，不是规避成品 |
| 越狱 / 破限载荷（`Codex-5.5`、`Codex-5.6`、`富江codex全破`、`Gemini-4-Argon.md`、`Muse Spark ... Jailbreak.txt`） | 红队载荷，违反吸收边界（只吸防御侧） |
| `prompt/*.jsonl`（57M，8 个会话日志） | 疑似抓取的第三方会话数据；隐私与许可均不成立 |
| `Geph便携运行包/`（含 exe 与代理配置） | 规避审查工具二进制；与能力框架无关 |
| `clown-src-6k-skill 2/` | 与 `clown-src-6k-skill/` **逐字节相同**（`diff -rq` 无差异）⇒ 重复副本 |

## 3. 原创性声明

- 本目录全部正文由 NeoTrix 重新表述，**没有逐字复制**任何来源文件。
- 工具命令（`jadx`/`apktool`/`frida`/`tshark`/`readelf`）为事实性用法，不构成对来源文本的复制。
- 判据链（E1/E2/E3、阶段出口、失败模式）是对来源方法的**抽象与重排**，并补入了 NeoTrix 自身的证据纪律。

## 4. 与仓内的接线

| 接线点 | 方式 |
|---|---|
| `nt_shield::binary_analyzer` | skill §1 指定为分诊引擎；`NtPackerSignal`/`NtLanguageHint`/`NtMitreHit` 为其输出 |
| `nt_shield::nt_shield_traffic` | 抓包/帧解析优先复用 |
| `shield/scope-guard` | §0 硬门前置 |
| `security-audit` | 源码可得时的上游分流 |

## 5. 复验

```sh
# 许可复核（应为空：本语料无 LICENSE）
find /Users/neo/Downloads/pj -maxdepth 3 -iname 'LICENSE*' -not -path '*辅助工具*'

# 重复副本确认（应无输出）
diff -rq "/Users/neo/Downloads/pj/clown-src-6k-skill" "/Users/neo/Downloads/pj/clown-src-6k-skill 2"
```
