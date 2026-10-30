# 吸收记录：`morluto/rea` 的「Offline ELF layout」能力

- **记录日期**：2026-10-11
- **落点**：`neotrix-core/src/l0_substrate/nt_elf_layout.rs`（解析器，L0）
  ＋ `neotrix-core/src/entry/nt_elf.rs`（CLI，L? entry 层）
  ＋ `neotrix-core/src/l0_substrate/nt_elf_layout_tests.rs`（构造式测试）
- **用户要求**：吸收其源码重构自己的对应的缺失的能力，**不进行外部依赖**

---

## 0. 一句话结论

能力契约来自 `morluto/rea`，**字节解码是按 ELF 规范独立重写的 Rust 实现，未逐字复制任何上游代码**；
上游的 ELF 解析本身委托给 Python 生态（pwntools / pyelftools），因此「零外部依赖」只能靠重写成立，
不存在「抄一段就能用」的选项。

---

## 1. 上游取证

| 项 | 值 |
|---|---|
| 仓库 | <https://github.com/morluto/rea> |
| 默认分支 | `main` |
| npm 包 | `rea-agents` |
| 自述 | "Reverse engineer anything with agents, from app behavior down to native binaries." |
| 吸收的能力行 | README 能力表第 2 行：**Offline ELF layout** — "Sections, segments, original symbols/relocations and static mitigation candidates" |
| 上游自述的前置条件 | **"Caller-supplied pwntools on Linux x64"**（`binary-diagnostics.md`：需自带装有 *unchanged pwntools 4.15.0 / pyelftools 0.33 / Unicorn 2.1.2* 的 Python 解释器，经 `REA_PWNTOOLS_PYTHON` 指定） |

### 1.1 实际读了什么

1. `README.md` —— 能力表（确认吸收范围与「不吸收」范围）。
2. `binary-diagnostics.md` —— **本能力的行为契约正本**。逐条规定了：
   section/segment 布局、符号的 8 种 `st_value` 语义、重名符号保持独立条目、
   `SHN_XINDEX` 不解析、REL/RELA 符号索引 0 **不查表**、RELR 为**派生证据**、
   重定位清单完整性恒为 unknown、运行时加载基址恒为 null、可执行栈缺失时
   NX 与 execstack **都**是 unknown（不得由「没看到可执行栈」推出「NX 开启」）。
3. `bridge/pwntools/layout_impl.py`（309 行）—— 上游真正的 ELF 布局适配器，Python。
4. `bridge/pwntools/layout.py` —— 仅是进程启动/资源退出码的外壳，不含 ELF 逻辑。
5. GitHub API 树（2794 个文件）—— 确认上游**自带**的 ELF 相关文件只有上述 Python 适配器
   与夹具脚本，没有可移植的独立字节解码器。

### 1.2 为什么是「重写」而不是「移植」

`layout_impl.py` 的文件头自述：*"Offline adapter to unchanged pwntools 4.15.0"*。
它的字节解码来自 **pyelftools**（外部依赖），自己只保留布局语义与启发式。

⇒ 满足「**不进行外部依赖**」的唯一路径，是**按 ELF 规范本身**重新实现字节解码。
这不是偷懒的取舍，而是需求（零依赖）直接推出的结论。

**唯一承自上游的「写法」**是无溢出区间判定式
`0 <= offset <= length and 0 <= size <= length - offset`（上游叫 `file_range`，本仓叫 `range_ok`）。
刻意**不**写成 `offset + size <= len` —— 该式在相加溢出时回绕成小数，会把越界误判为合法。
这是**判据的移植**（1 行惯用法），不是代码复制。

---

## 2. ⛔ 许可状态（如实记录，且**订正了此前的一处错误说法**）

**上游 `morluto/rea` 是 MIT，且 `LICENSE` 文件确实存在。**

2026-10-11 实测（`raw.githubusercontent.com`，逐个变体）：

| 路径 | HTTP |
|---|---|
| `main/LICENSE` | **200**（1064 字节，完整 MIT 正文，`Copyright (c) 2026 morluto`） |
| `main/LICENSE.md` / `LICENSE.txt` / `COPYING` / `COPYING.txt` / `license` / `LICENCE` | 404 |

- GitHub API 亦返回 `license: {key: mit, spdx_id: MIT}`。
- `LICENSE` 自 **初次提交（2026-04-14）** 起即存在，不是后补。
- README 的 license 徽章与文末 `## License` 均指向 `(LICENSE)`。

> ⛔ **订正**：本记录此前流传的说法是「README 声明 MIT 但**仓库不含 LICENSE 文件，各变体均 404**」。
> 该说法与实测**不符** —— `main/LICENSE` 返回 200。
> 依 R-SCAN-3（门记录必须带核实时间戳）与 §6.2（任何「X 是好的/坏的」断言都要问「我在哪个环境里验证的」），
> 此处按**实测**记录并显式标出差异，避免下一个 agent 去「修」一条本来正确的记录。
>
> 另：此前提到的 README 安装指引指向 `forrestchang/andrej-karpathy-skills` —— 在**当前** README 中
> **未能复现**（安装指引为 `npx rea-agents setup` / `npm install --global rea-agents`）。
> 该说法同样不予采信、不写入本记录。

**对本仓的影响：无。** 即便 MIT 允许带署名地复制，本仓也**没有复制任何上游代码**，
故不产生分发其许可文本的义务。仅承继了上述 1 行判据惯用法（§1.2）。

---

## 3. 缺口陈述（为什么这是真缺口）

**NeoTrix 在本次改动前对 ELF 解析的掌握量为零。** 实测（改动前的干净检出）：

```
rg 'e_shoff|Elf64|PT_LOAD|e_phoff'  →  0 命中
```

这不是「已有能力待接线」，而是**整块缺失**。新增能力面：

- ELF32 / ELF64 × 小端 / 大端（`EI_DATA`）
- 节头表（含 `e_shnum==0` / `e_phnum==PN_XNUM` / `e_shstrndx==SHN_XINDEX` 扩展索引）
- 程序头表
- 符号表（`.symtab` + `.dynsym`，含 `st_value` 的 8 种语义判定）
- 重定位（`SHT_REL` / `SHT_RELA` / `SHT_RELR`，RELR 按 glibc 算法解码为**派生证据**）
- 动态段（`DT_NEEDED`、`DT_STRTAB`/`DT_STRSZ` 唯一映射、`PT_INTERP`）
- 五项**静态推断**的缓解措施：PIE / NX / 可执行栈 / canary / RELRO

---

## 4. 刻意**未**移植的部分（及其原因）

README 能力表里其余每一行都需要**本仓明令禁止的外部工具或运行时**，一律不吸收：

| 上游能力 | 依赖 | 不吸收的原因 |
|---|---|---|
| 原生二进制反汇编/反编译 | Hopper / Ghidra / IDA | 外部商业/第三方反汇编器 |
| EVM 字节码 | 自带 raw/hex carrier（Linux x64） | 与 ELF 无关，且依赖外部 carrier |
| 录制崩溃取证 | GDB / pwndbg | 外部调试器 + 进程运行时 |
| 已保存网络抓包 | HAR / mitmdump | 外部代理 |
| .NET 程序集 | 无（纯静态） | 与 ELF 无关 |
| Android APK / 设备 | JADX / adb / Apktool | 外部工具链 |
| JEB 工程 | 外部 JEB 客户端 | 商业引擎 |
| 固件 | Binwalk / Unblob | 外部工具链 |
| JS / Electron / 网站 | Node.js / 浏览器 | 与 ELF 无关 |

**共同点**：要么需要外部可执行工具（本仓硬规则：不引入外部依赖），
要么与「ELF 布局」这一能力正交。

本仓 `nt_elf_layout` 的自我约束：**只读文件、不 mmap、不执行目标、不做反汇编/反编译。**

---

## 5. 落点与接线（**导出 ≠ 调用** 的正面处置）

本仓已被「导出 ≠ 调用」烧过三次（AGENTS.md §6.2）。故本能力**不以导出收尾**：

- 解析器落 **L0** `l0_substrate::nt_elf_layout`（纯字节原语，各层皆可取用）。
- CLI 落 **entry 层** `entry::nt_elf::run_elf`，由 `entry/mod.rs` 导出。
- `main.rs` 注册子命令 `neotrix elf <path> [--json]`，并加入 `is_ops_cmd` 白名单
  （否则该命令会被 provider 配置检查拦下）。

⛔ **CLI 不放 L0**：L0 是所有层共用的地基，让它承载 clap / 进程退出码语义
等于把地基绑死在最上层。分层职责见「三道闸」。

---

## 6. 真实 ELF 端到端验证（2026-10-11 实测）

⛔ 本机是 macOS，系统二进制是 **Mach-O 不是 ELF**；`/usr/bin/*`、`/bin/*` 无一可用。
实际使用的真实 ELF 取自本机既有文件：

| 文件 | `file(1)` 判定 | 覆盖点 |
|---|---|---|
| `~/.traycer/.../ripgrep/x64-linux/rg` | ELF 64-bit LSB **PIE** executable, x86-64, static-pie, stripped（5.7 MB） | ELF64 LE / ET_DYN / 大体量重定位表 / 缓解措施推断 |
| `~/.traycer/.../ripgrep/arm64-linux/rg` | ELF 64-bit LSB executable, ARM aarch64, statically linked（4.8 MB） | 另一架构的静态 ELF64 |
| `~/.cargo/registry/.../xz-5.2/tests/compress_prepared_bcj_sparc` | ELF 32-bit **MSB** relocatable, SPARC | **大端** + ELF32 + ET_REL + 符号/重定位 |
| `~/.cargo/registry/.../xz-5.2/tests/compress_prepared_bcj_x86` | ELF 32-bit LSB relocatable, Intel 80386 | ELF32 LE + ET_REL |

**独立交叉验证**（不自证自话）：与 `objdump`（系统自带，独立实现）逐节比对，

- SPARC 文件：7 个节的尺寸 **全部吻合**（53 / 492 / 144 / 43 / 72 / 97 字节），零偏差。
- x86-64 `rg`：26 个具名节尺寸 **全部吻合**，零偏差；入口点 `0x6ab34` 与 `objdump -f` 一致。
- 大端文件解出的符号名是真实标识符（`bcj_test.c` / `jump` / `call` / `main`），
  而非乱码 ⇒ 大端路径确已生效（若按小端解会得到不可读的字符串）。

**畸形输入**：单元测试含 16,000 次确定性字节变异（8 个夹具 × 2000 轮，翻字节 + 随机截断），
断言「不 panic」。实测分布：`ok=5439 / deep_err=9599 / too_small=484 / bad_magic=478`
⇒ 绝大多数变异**确实进入了深层校验路径**（越界/溢出/sh_link 校验），而非在魔数处早退。

---

## 7. 复核判据

改动涉及 ELF 解析（不可信输入），故判据不止「能编译」：

| 判据 | 命令 | 结果 |
|---|---|---|
| 单元测试 | `cargo test -p neotrix --lib` | 见提交说明 |
| 编译（lib+bin） | `cargo check -p neotrix --lib --bins` | 见提交说明 |
| 层依赖 | `bash plugins/scripts/check-layer-deps.sh --strict` | 见提交说明 |
| 锁审计 | `python3 plugins/scripts/ops/nt_lock_audit.py neotrix-core/src` | 见提交说明 |
| 晶体插件 | `bash plugins/scripts/check-crystal-plugins.sh --strict` | 见提交说明 |

⛔ 本次刻意**新增并证明非空洞**的判据（见提交说明「复核」一节）：
新写的测试先在**退化实现**上跑红、再在正确实现上跑绿，否则不予采信
（AGENTS.md §6.2 R-GRAN-3：自研判据首版不得采信，报 PASS 比报东西更危险）。


## 证据

- 落点：neotrix-core/src/l0_substrate/nt_elf_layout.rs:1
- 落点：neotrix-core/src/entry/nt_elf.rs:1
- 落点：neotrix-core/src/l0_substrate/nt_elf_layout_tests.rs:1
- 落点：plugins/scripts/check-layer-deps.sh:1
- 落点：plugins/scripts/ops/nt_lock_audit.py:1
- 落点：plugins/scripts/check-crystal-plugins.sh:1
- 参考 https://github.com/neo-trixs/NeoTrix
