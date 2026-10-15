# Shield 审批包 — E3-P2/P3 代码校验执行面生产启用（2026-10-15）

> 收件：shield 窗（owner）。要的只是一个书面结论：**同意生产启用** 或
> **不同意＋条件**。以下证据全部可复跑，反驳只需指一行。

## 一、审批对象（精确到文件行，不审"感觉"）

| 件 | 位置 | 行为 |
|---|---|---|
| 执行面 | `neotrix-core/src/l1_action/nt_crystal_verifier.rs`（`CliCodeVerifier`） | 白名单 `rustc`/`python3`，argv 直传不经 shell；隔离 tempdir（pid+单调序号）；超时 kill（默认 30s，可配 5–120）；输出 4000 字截断；`--emit=metadata` / `py_compile` **只查语法类型，不执行用户代码**；不碰工作树 |
| 组装适配 | `neotrix-core/src/bin/nt_crystal_smelter.rs`（`NtVerifierAdapter`） | 住 bin 而不住 L1（层门实测：L1 直引 L5 判红，已修正，`check-layer-deps` PASS） |
| 开关 | `--verify`（默认**关**）/ `--verify-timeout-secs` | 默认行为零变更；开后失败走既有 `follow_ups` 重试（未造第二套机制） |
| 三态 | PASS / FAIL（记 failed）/ SKIP（白名单外或编译器缺失，消息带 `SKIP` 前缀） | SKIP 不判失败也不判成功（R-SCAN：缺信息≠证伪） |

## 二、威胁模型处置对照（DESIGN §3 → 落地 → 测试，三列可逐条复验）

| 威胁 | 处置 | 测试（`cargo test -p neotrix --bin nt-verifier`，4/0） |
|---|---|---|
| 任意命令执行 | 白名单 2 语言；`Command::new` + argv 数组，不经 shell | `test_unknown_lang_skips`：白名单外必 SKIP |
| 编译期副作用 | 隔离 tempdir；`-o` 指向 temp 内；stdin 读码不落工作树 | 目录名 `nt_verify_{pid}_{seq}`（并行撞目录假象已修，单跑绿/并行红→全绿） |
| 资源耗尽 | 超时 kill；输出截断 4000 | `VerifierConfig` 超时可配；`truncate` 单测 |
| 编译器缺失 | `which` 查 PATH，缺失 → SKIP（不判失败） | `test_missing_compiler_is_skip_not_fail`（PATH 篡改实测） |
| 坏码通过 | 真调编译器，非正则猜测 | `test_broken_rust_fails_or_skips` + `test_valid_rust_passes_or_skips` |

## 三、残余风险（诚实列出，不藏）

1. **编译器本身可信假设**：`rustc`/`python3` 被视为可信。若构建机编译器被投毒，
   本门 inherited 该风险 —— 与全仓所有 `cargo build` 同风险等级，未新增攻击面。
2. ~~**环境外泄**：`compile_error!(env!(SECRET))` 会把机密值打进 stderr 回流 LLM~~
   ✅ **已修复**（2026-10-15 红队自审）：子进程 `env_clear`＋PATH 仅留编译器目录；
   `test_env_canary_never_leaks_into_result` 种植 canary 实测；变异自证（去
   `env_clear` ⇒ 报错串逐字含 canary 值 `s3cr3t-…` ⇒ 测试变红）。残余：变量名
   本身仍可见（可接受：名非密，且调用方可知"代码在读环境"）。
3. **超时 kill 的竞态**：`try_wait` 轮询 50ms，kill 后僵尸进程由 OS 回收；
   极端 fork 炸弹可用尽 pid —— 但白名单编译器正常输入不产生此形状，且超时 120s 上限。
4. **`--verify` 默认关**：生产熔炼默认不校验（行为零变更的代价）。若 shield 要求
   默认开，需另议（影响所有 smelter 调用方，非本包能定）。
5. **SKIP 静默**：语言白名单外静默跳过 —— 有日志（`SKIP:` 前缀进失败串，可审计），
   非无声。

## 四、请 shield 给的结论（二选一，回填即生效）

- [ ] **同意生产启用**（`--verify` 显式开形态；默认关维持）
- [ ] **不同意**＋条件：________（我按条件改，改完重走本包）

## 五、复跑（一行）

```sh
cargo test -p neotrix --bin nt-verifier  # 4/0
cargo test -p neotrix --lib nt_crystal_verifier  # 6/0
echo 'fn main( { bad' | ./target/debug/nt-verifier --lang rust  # FAIL+真实行号
```
