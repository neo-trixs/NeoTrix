# Handoff — E3-P2/P3 代码校验执行面 + 生产接线（2026-10-15）

## 1. 本窗完成

`nt_crystal_verifier`（L1 执行面）＋ `nt-verifier` bin ＋ smelter `--verify`
生产接线。**E 组全部收口**。

## 2. 三态语义（设计件 §3 落地）

| 态 | 触发 | 处理 |
|---|---|---|
| PASS | 编译器退出 0 | 正常入 fuse |
| FAIL | 编译器明确报错（stderr 含 error / SyntaxError） | 记 `failed` → `follow_ups` 重试 → 回流队列 |
| SKIP | 语言白名单外 / 编译器不在 PATH / 起来失败 | 消息带 `SKIP` 前缀；**不判失败也不判成功** |

威胁模型落地：白名单（rust/python only，argv 不经 shell）＋ 每次调用独立
隔离 tempdir ＋ 超时 kill ＋ 输出 4000 字截断 ＋ 只查语法/类型（`--emit=metadata`
/ `py_compile`）**不执行用户代码** ＋ 不碰工作树。

## 3. 本窗揪出的假象（第三个）

**并行测试共用 tempdir 致「坏代码通过」**：`tempdir()` 原用 pid 命名，
两个测试线程撞同一目录 ⇒ 互相覆盖源文件/产物，坏代码被另一个线程的产物
掩盖而"通过"。现象：**单独跑绿、并行跑红**。
修法：目录名加单调自增序号（`nt_verify_{pid}_{n}`）。
⇒ 教训入册：**任何"只在并行时红"的测试，先查共享可变状态**（目录/文件/
全局变量），单跑绿不是通过证据。

## 4. 层门实测（架构合规）

trait 实现**不能**放 L1：`check-layer-deps.sh` 实测红
（`L1(action) must not reference l5_cognition`）。正解：适配器 `NtVerifierAdapter`
住在 bin 组装层——内核（L5）只认 trait，执行面（L1）只认编译器，两者只在
组装层相遇。修复后 `PASS: no layer violations`（violation sites: 0）。

## 4.5 本窗揪出的假象（第四个）—「门红是别的窗留下的」

提交前必跑 `check-feature-gates.sh --quick` 时，**七格里 5 格红**
（desktop/ios-bridge/onnx/sandbox/simd-vsa），全因
`neotrix-core/tests/full_pipeline.rs:8` 引旧路径
`l1_action::nt_infra_breaker`。

取证链（**无截断**，按 R-GRAN）：
1. `git status --porcelain -- tests/full_pipeline.rs` ⇒ 空 ⇒ 该文件**未被任何窗改过**，
   红不是本窗 WIP；
2. `git log --diff-filter=D -- nt_infra_breaker.rs` ⇒ 命中 `c727346f0`
   （2026-10-14 他窗「僵尸副本6文件+hub别名模块」分域提交，删了 20 个平级文件）；
3. `ls l1_action/nt_infra/` ⇒ 真身在新位置 `nt_breaker.rs`，`InfraBreaker`
   在 `nt_infra/nt_breaker.rs:40`；
4. ⇒ **那窗改了源码位置，漏改了测试引用**，且 `c727346f0` 早于本窗 8 个提交
   ⇒ 红已在主干潜伏，不是瞬时态。

**铁证（同日他窗 `df70dc9e6` 自述）**：提交标题就叫
`refactor(L1分域): 8消费文件引用跟随nt_infra子域迁移(旧路径nt_infra_*→nt_infra::nt_*)`，
改的 8 个文件**全在 `src/`**（agent.rs / entry/interactive.rs /
consciousness_core/core.rs / nt_dispatch_entity.rs / nt_agent/presets.rs /
nt_core_guardian/{circuit_breaker,mod}.rs / skill_registry.rs）——
**第 9 个消费者 `tests/full_pipeline.rs` 被漏掉了**。⇒ 与我的取证链完全吻合，
不是我的推断，是那窗自己写下的事实。

判别口诀入册：**「本窗零改动却红」⇒ 先查是不是主干本身红**，
用 `git status` 定归属（是不是我的）、用 `git log --diff-filter=D` 定成因
（谁删的）；两者分开，别混成一个「他窗 WIP」结论。
⚠️ 附带一条流程缺陷：`c727346f0` + `df70dc9e6` 那两窗若跑了 AGENTS.md 要求的
`check-feature-gates.sh --quick` 就会当场看见——**门是好的（`--quick` 含
`--tests`，本就是抓这类失效的形状），是提交前没跑**。

修法：一行改引新路径 `l1_action::nt_infra::nt_breaker` ⇒ 七格全 `ok`。

## 5. 验证证据

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib nt_crystal` | **396 passed / 0 failed** |
| `cargo test -p neotrix --lib nt_crystal_verifier` | **6 / 0** |
| `cargo test -p neotrix --bin nt-verifier` | **4 / 0** |
| `cargo test -p neotrix --bin nt-crystal-smelter` | **6 / 0** |
| `nt-verifier` CLI 三态 | bad→FAIL（带真实行号）/ good→PASS / brainfuck→SKIP |
| smelter `--verify` 端到端 | 真机跑通（`代码校验：开`，整轮无崩） |
| `check-layer-deps.sh --strict` | PASS, 0 sites |
| `check-crystal-plugins.sh --strict` | G1-G3 clean |
| `nt_lock_audit.py` | 0 可疑 |
| `check-naming.sh` | 无回归（1533 == baseline） |
| `check-feature-gates.sh --quick` | **PASS 七格全 ok**（首跑 5 格红 ⇒ §4.5 假象，修后全绿） |
| 新文件 `unsafe`/`.unwrap()`/`.expect()`/`panic!` 审计 | 0 命中（`#[cfg(test)]` 段外） |

## 6. 剩余（非阻塞）

- **真机拦码证据**：`--verify` 跑的是数学语料（无代码块）⇒ 走 SKIP 路径，
  未构造"LLM 产坏代码被拦"的真机样本。单测已覆盖（`test_dispatch_verifier_fail_records_retry`）；
  真机样本可用任意代码生成 prompt 补，属可选加强。
- **D 层门守护**：`check-feature-gates.sh --quick` 已 PASS；建议纳入提交前必跑。

## 7. 收工自查

- [x] 无自开 worktree（本窗全用主树，槽位空时验证）
- [x] 改 `.rs` 后 `nt_lock_audit.py` 重跑（0 可疑，非沿用）
- [x] 层门实测红→绿（假象与正解都在案）
- [x] 并行假象已定位到根因（共享 tempdir），非掩盖
- [x] feature 门七格全 ok（顺带修掉主干潜伏的 stale import）
- [x] 他窗文件零改动（唯一样本是 `tests/full_pipeline.rs`——**已提交态缺陷**非
      未提交 WIP，取证见 §4.5；`nt_infra_*` 源码文件我一行未碰）
