# 静态面 — 工具链、指纹与可复跑分析

> 本文件只写**判据与命令形状**；具体版本随本机，不写死进契约。
> 纪律：任何「已定位」结论必须能给出 **字符串 → xref → 函数边界** 三段证据（E1/E3 标级）。

## 1. 先判形态（决定后面全部工具）

| 形态 | 判据 | 首选工具 |
|---|---|---|
| Android APK | zip 含 `classes*.dex` + `AndroidManifest.xml`（二进制 XML） | `apktool` + `jadx` 并行 |
| Android native | `lib/<abi>/*.so` | `readelf` / `nm` / IDA / Ghidra |
| Flutter | `lib/*/libapp.so` + `libflutter.so`；`libapp.so` 含 Dart snapshot | `strings` + Ghidra/IDA（符号少，靠字符串与调用图） |
| Go 单体 | `go version -m <bin>` 有 buildinfo；`.gopclntab` 节 | `go tool nm` / `strings` / Ghidra（可恢复函数名） |
| Rust | 符号含 `_ZN..rustc` / panic 串 | `nm -C` / Ghidra |
| PE / ELF / Mach-O | 魔数 + 节表 | 仓内 `nt_shield::binary_analyzer` 先跑一遍 |

先跑仓内解析器拿**结构化底稿**（节表、导入导出、壳信号、语言提示），再进重型工具：

```text
neotrix-core/src/l3_embodiment/nt_shield/binary_analyzer.rs
  → BinaryAnalysis { header, sections, imports, exports, packer_signals, language_hints, mitre_hits }
```

## 2. APK 双工具并行（互相对照，不二选一）

```sh
# 可读 Java（失败也常留部分产物，不要因非零退出就丢弃）
jadx -d out-jadx app.apk

# smali + 资源 + 可重打包（Manifest 反编译为明文 XML）
apktool d -f -o out-apktool app.apk

# 不装 apktool 时的快速底稿
unzip -l app.apk | sort -k1 -n -r | head -40
aapt2 dump badging app.apk        # 包名/版本/权限/启动 Activity
```

**Manifest 红旗**（按评估目标取，不是越全越好）：

- `android:debuggable="true"`、`usesCleartextTraffic="true"`
- 导出组件（`exported=true`）且无签名级权限
- `extractNativeLibs`、`useEmbeddedDex`、异常 `android:name`（壳的 Application）
- 签名 scheme（v1/v2/v3）与证书指纹
- 权限与业务不匹配（短信/悬浮窗/无障碍/设备管理员）

## 3. native 面

```sh
readelf -hS  lib/arm64-v8a/libx.so     # 节表/架构
readelf -d   lib/arm64-v8a/libx.so     # 依赖
nm -D --defined-only lib/.../libx.so   # 动态导出（JNI 入口常在此）
strings -a -n 6 lib/.../libx.so | sort -u > strings.txt
```

判据顺序：

1. 导出表里有没有 `Java_*`（静态注册）⇒ 没有则大概率 `RegisterNatives`（动态注册）。
2. `JNI_OnLoad` 是否存在 ⇒ 动态注册的入口；跟它的调用图。
3. 节区是否有高熵段（加密/压缩载荷）、异常节名、`UPX`/壳特征。
4. 字符串里找协议/密钥/URL/错误码，再做 xref（**不要停在字符串**）。

## 4. Ghidra 可复跑（headless）

```sh
"$GHIDRA/support/analyzeHeadless" /tmp/ghidra-proj re \
  -import ./libx.so \
  -scriptPath ./scripts \
  -postScript triage.py \
  -deleteProject
```

- `triage.py` 只做**幂等**动作：重命名、加注释、导出「地址→语义」表（CSV/JSON）。
- 结论落盘为表，别只留在 Ghidra 工程里；工程可丢，表要进报告。
- 反编译伪代码导出后统一标 **E3**。

IDA 批处理同构：

```sh
ida64 -A -S"triage.py" ./libx.so     # -A 静默批处理
```

脚本应只做：标记范围、导出表、交叉引用、结构体猜测；⛔ 不做「自动判定漏洞」这种不可复核的结论。

## 5. xref 纪律（本文件最重要的一条）

```text
string "login failed"  →  xref  →  function F  →  callers of F  →  协议/校验边界
```

- 只报字符串 = 未完成；必须给到函数边界与调用者。
- 同名/同串多处命中时，用**调用者集合**区分，不要取第一个。
- 去混淆（控制流平坦化/字符串加密）先做**局部**：只解当前问题涉及的那几条路径。

## 6. 产物清单（P1 出口）

| 产物 | 内容 | 证据级 |
|---|---|---|
| `manifest.md` | 包名/组件/权限/签名/红旗 | E1 |
| `strings-ranked.md` | 去重后按业务相关度排序（协议/密钥/URL/错误码） | E1 |
| `xref-table.csv` | 字符串/常量 → 地址 → 函数 → 调用者 | E1+E3 |
| `crypto-notes.md` | 算法常量、密钥来源、层数假设 | E3（待动态确认） |
| `open-questions.md` | 必须在 P2 回答的问题（≤5 条） | — |

⛔ 没有 `open-questions.md` 就进 P2 ⇒ 动态阶段会变成「随便 hook 看看」。
