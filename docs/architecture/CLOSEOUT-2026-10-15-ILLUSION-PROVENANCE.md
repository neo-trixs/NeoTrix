# 收口台账 2026-10-15（全权处置：假象辨伪 + 剩余问题归零）

> 本窗目标：把前两窗的「剩余问题」与**扫描器假象**一并处置。
> 纪律：每条判定都有可复跑命令；假象一律**先证伪再动手**（R-SCAN）。

## 一、一句话

**十门全 PASS、编译 0 错、13561 测试全绿**；死链 249→129（其中 −114 来自
**门自身三处缺陷**的修复，不是文档质量突然变好）；RE 域从「零消费者的契约层」
补到**有 CLI 生产接线**；两处棘轮基线按实测收紧。

## 二、⭐ 核心：三个「假象」＋两处真缺陷

### 假象（先证伪，未动代码）

| 现象 | 真判 | 处置 |
|---|---|---|
| `check-codemap.sh` FAIL「17 个文件不在图里」 | `.project-map/codemap.json` 是 **gitignored 缓存**，他窗新增文件后未重建 | 跑 `nt_mapgen.py` 重建 ⇒ PASS。**不是缺陷，是缓存陈旧** |
| `check-naming.sh` 提示「⬇ 请下调基线」 | 消息像告警，实为**棘轮可收紧**的提示 | 干净检出实测 1533 ⇒ 收紧基线（不是改代码） |
| `check-tool-entrypoints.sh: No such file` | 该门是 **`.py`** 不是 `.sh`，我调用方式错 | 用 `python3 .../check_tool_entrypoints.py` ⇒ PASS |
| `cargo check` 报「1 error」 | 实为 warning 的上下文行（`use super::nt_error`） | 精确判据 `^file:line:col: error` ⇒ **0 错** |

### 真缺陷（已修）

| 缺陷 | 根因 | 修法 | 自证 |
|---|---|---|---|
| 死链多报 108 条 | 抽取正则前缀表缺 `plugins`，把真路径截成子串 | 前缀表加 `plugins` + 剔除尾部截断 token | 变异：去掉 ⇒ 249；保留 ⇒ 141 |
| 死链多报 5 条 | 未剔除**省略号缩写**（`neotrix-core/.../evidence_ledger`） | 判据：token 含 `...`/`…` 即跳过 | 变异：去掉 ⇒ 143；保留 ⇒ 138 |
| 死链多报 2 条 | 未剔除**仓外绝对路径尾部**（`/Users/neo/.agents/skills/...`） | 先抽仓外路径，剔除以其 `/` 相接的尾部 | 计数 138→136 |
| `AGENTS.md` 称 task-index 86 条 | 实际 88 条（前窗吸收新增 2 条未同步） | 改 2 处 | claims 门 PASS |

> ⛔ 关于省略号那条**刻意不做的事**：没有实现「展开 `...` 去猜省略了哪一段」——
> 那要求门猜，猜错即产生**假绿**（门说存在、实际路径写错），比红更坏。

## 三、剩余死链 129 的性质（诚实交代）

分布：`neotrix-core 41 / skills 40 / docs 38 / crates 37 / plugins 25 /
config 13 / src-tauri 7 / sessions 7 / models 3`。

**逐条 `[ -e ]` 验证**：`neotrix-core` 那 41 条**全为真缺失**（不是门的假象）。
抽样溯源显示两类：
- **迁移未跟随**（11 条，已本窗修）：`src/l0_substrate/nt_judge.rs` →
  `src/l5_cognition/nt_core_gate/nt_judge.rs` 等，文件真在别处
- **历史台账引已删物**（如 （xai 仓）workspace 根 `codegen/`）：真已删且无后继，
  属历史吸收记录**本就该保留原文**

来源文档**分散在 100+ 份**（最大簇仅 10 条）⇒ **无自动化价值**，
属各域 owner 债，按 `DEBT-ASSIGN-2026-10-14.md` 分账处置。

## 四、RE 域：R-P79 补齐

前窗留下的话是「只有契约层、零消费者、不算建成」。本窗补齐：

- **`nt_re_probe`**（426 行，7 测试）：按 PATH 找可执行文件 ＋ 读 `--version` 首行。
  ⛔ **复用同层** `social_access::probe::run_with_timeout`（它已解决
  「假 timeout」「管道死锁」两个坑），不自己写 `Command` 轮询。
  - 安全侧：`which("")` 空 PATH 段跳过（POSIX 里等价当前目录，会让相对路径
    里的文件被当工具执行）；目录不算可执行文件
  - fail-closed：PATH 有但 `--version` 跑挂（含缺 JDK）⇒ 报 `Missing`
  - 缓存：一次 `analyzable` 要对同工具跑两阶段，多目标重复问会 N² 次派生 ⇒
    一次性 `RefCell<HashMap>` 缓存
- **`nt_re_doctor` CLI**（R-P79 生产接线）：
  ```
  $ nt_re_doctor --target native --verdict
  NativeBinary 可分析（disasm）            exit 0
  $ nt_re_doctor --target apk --verdict
  AndroidApk 不可分析：缺 decompile；https://github.com/skylot/jadx（需 JRE）   exit 3
  ```
  exit 0/3 分档 ⇒ **可接 CI 当门**（"这台机器能不能做 APK 分析"）。

**为什么分两个文件**：`nt_re_capability`（契约，零 I/O）＋ `nt_re_probe`
（真实派生）分开 ⇒ 契约层 9 测试**不需要装任何工具**，CI 恒绿；
真实探测的测试只用 `sh`（任何容器都有）。本机实测探测到
`otool`/`xxd` 可用、`ghidra`/`jadx` 等缺失，与事实相符。

## 五、两处棘轮基线收紧

| 门 | 原 | 新 | 依据 |
|---|---|---|---|
| `check-naming` | 1539 | **1533** | 干净检出（`git worktree add --detach`）实测，主树与干净检出同值 ⇒ 非脏树假象 |
| `check-drift-count` | 243 | **129** | 同批修掉门三处缺陷后实测；基线文件写明「−114 是门不再自造假象，不是文档变好」 |

两门 `--strict` 均 PASS。

## 六、门态（2026-10-15 实测）

```
cargo check -p neotrix --lib  →  0 error
cargo test  -p neotrix --lib  →  13561 passed / 0 failed / 42 ignored
十门：layer / orphan / naming / crystal-plugins / doc-drift /
      drift-count / codemap / hook-health / claims-numbers / entrypoints  全 PASS
nt_re_doctor --verdict  →  native exit 0、apk exit 3（分档可用）
```

## 七、遗留（附原因，不假装完成）

| 项 | 原因 | 定位 |
|---|---|---|
| 死链 129 | 各域 owner 债；`neotrix-core` 41 条已逐条证实真缺失 | `DEBT-ASSIGN-2026-10-14.md` |
| naming 存量 1533 | 门输出「PASS ≠ 合规」，存量需逐文件改名 | `scripts/naming-baseline.txt` |
| layer 门 1 处违规 | `l1_action/nt_crystal_verifier.rs:58` 引用 L5 —— **他窗未跟踪在写文件**（`??`+HOT） | 不代改 |
| codemap 缓存 | gitignored，每次他窗新增 `.rs` 后需 `nt_mapgen.py` 重建 | 属设计（非缺陷） |
| RE 域 adapter | 契约＋探测器＋CLI 已建成；**未实现具体工具的输出解析**（如 jadx 反编译结果） | 建议下窗做 jadx adapter |

## 八、提交链（本窗 5 笔）

```
e6ac64c71  feat(re-接线): 真实探测器 nt_re_probe + nt_re_doctor CLI（7测试）
474139331  chore(gate-baseline): naming 1539→1533 + drift-count 243→129
e94ac707d  fix(doc-drift门): 三处缺陷 + 11条迁移路径跟随 + task-index 86→88
```
（另 2 笔为前窗已提交的 RE 契约层与死链首轮修复）