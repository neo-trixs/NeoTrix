# P0 缺陷：KB 独占文件锁以阻塞 `flock` 跑在 tokio worker 上 ⇒ daemon 启动即挂死

> 发现时间：2026-10-10 晚（执行 §6-2 daemon 限时验证时撞出）
> 发现方式：**实跑 + 栈采样**，非静态推理。状态：**已复现，根因已定位到行**。
> 严重度：**高于**原 §6-2 的「SIGTERM 杀不掉」——后者只是表象。

## 1. 现象

`neotrix daemon` 启动后**永不完成初始化**：

```
[constitution] Loaded 85 rules ...        ← start() 进入了
[KB] graph_cache rebuilt: 1264535 edges   ← +3s
（此后静默；[bg] N handlers spawned 永不出现）
```

`BackgroundLoop::start()` 返回前的 `println!("[bg] {} handlers spawned")` 是完成标志，
**实测 100s 后仍未出现**。因此「daemon 常驻」这件事本身就没成立。

## 2. 根因（栈采样实证，非推测）

macOS `sample <pid> 3` 栈底：

```
tokio::runtime::task::harness::poll_future
 └ neotrix::entry::daemon::run_daemon
    └ BackgroundLoop::start
       └ KnowledgeBase::insert_or_get_node      (run.rs:473)
          └ KnowledgeBase::lock_before_write    (kb_locks.rs:14)
             └ fs2::unix::lock_exclusive
                └ flock                          ← park 在这里
```

调用链（源码核对）：

| 位置 | 代码 | 问题 |
|---|---|---|
| `run.rs:473` | `kb_ref.insert_or_get_node(&title, NodeType::Session, …)` | 在 **async fn `start()`** 里调**同步** KB 写 |
| `kb_nodes.rs:128` | `self.lock_before_write()?` | 写前取文件锁 |
| `kb_locks.rs:20` | `f.lock_exclusive()?` | **阻塞式** `flock(LOCK_EX)` |

日志里同时反复出现 `[KB] file lock busy/failed (Resource temporarily unavailable (os error 35))`
⇒ **确有别的进程持有该 KB 锁**（本机 KB 为全局共享 `~/.neotrix/knowledge.db`）。

## 3. 为什么这是 P0（三重放大）

1. **启动挂死**：`start()` 不返回 ⇒ daemon 从未真正就绪。
2. **饿死 runtime**：`flock` 阻塞的是 **tokio worker 线程**（栈里 `Thread_xxx: tokio-rt-worker`），
   不是单个 task。⇒ 该 worker 上**所有** task 一起停摆。
3. **信号失灵是它的下游症状**：worker 被 park 后，`tokio::select!` 无法被 poll，
   所以 SIGINT/SIGTERM 都「无效」。
   ⚠️ 我第一版修复（把信号等待改成与 `bg.start()` 并发）**编译通过、逻辑正确，
   但被这个缺陷完全挡住，无法端到端验证** —— 这是本记录存在的原因，
   避免后人误以为「信号修复已验证通过」。

## 4. 为什么长期没被发现

`lock_before_write` 用 `AtomicBool` 判 `file_lock_held` 并注释
「flock 不可重入」——该保护只防**同进程重入**，不防**跨进程等待**。
KB open 路径对拿不到锁是**优雅降级**的（「continue without exclusive lock」），
但**写路径是无条件阻塞**。⇒ 只有在「锁真被别的进程占着」时才暴露；
单机单进程跑测试永远碰不到。

### 4.1 ⭐ 更深一层：同进程内多实例也互斥（2026-10-10 复测发现）

修完 §5 后复测暴露**结构性根因**：`file_lock_held` 是**每个 `KnowledgeBase` 实例各一份**，
而 daemon **在一个进程内 `open` 了 3 次 KB**（日志实测 3 行 `[KB] opened at`）。
flock 按 open-file-description 生效 ⇒ **同进程的这 3 个实例也互斥**。

实测锁归属：1 个 `acquired exclusive file lock`、2 个 `file lock busy/failed`，
并导致 `insert_or_get_node` 报 `File lock: KB exclusive lock unavailable`。

⇒ 原 P0 的准确表述不是「别的进程占锁」，而是：
**daemon 单进程内 3 个 KB 实例抢同一把 flock，只有 1 个能写，其余降级。**
跨进程只是把概率推高（profile 未隔离时必然发生）。

**正解（已做，`89adc9256`）**：进程级按路径共享的锁注册表
（`OnceLock<Mutex<HashMap<PathBuf, LockSlot>>>`，`kb_locks::registry_acquire/release`）：
同一路径**全进程只 flock 一次**，持有者计数；`acquire ⇒ refs+1`、`release ⇒ refs-1`，
末位才 `unlock` 并摘除槽位。

⚠️ **关键实施细节**：**open 期与写前两处都必须走注册表**。
最初只改了写前 `lock_before_write`，测试仍失败 —— 因为争抢实际发生在
**`open()` 里的 `try_lock_exclusive`**（第 2/3 个实例在那里就退化了）。
只改写前等于没改。

**实测效果**（daemon 实跑，进程内 open 4 次 KB）：

| 指标 | 修复前 | 修复后 |
|---|---|---|
| `acquired exclusive file lock` | 1 | **4** |
| `file lock busy/failed` | 2 | **0** |
| `exclusive lock unavailable`（写失败） | 1 | **0** |
| 启动完成（`handlers spawned`） | 视争用而定 | ✅ |

⚠️ **这是语义修正而非纯重构**：改动前同进程第 2/3 个实例**写不进去**（静默降级），
改动后能写进去了。若线上曾出现「数据没进去但没报错」，根因在此。

## 5. 修法与实施状态

**已实施**（`a018724f6`，取建议 1「最小改动」）：

`lock_before_write()` 由阻塞式 `f.lock_exclusive()` 改为
**`try_lock_exclusive()` + 5 次 × 50ms 有界退避**；仍抢不到则返回 `Err(WouldBlock)`，
由既有 9 处 `kb_nodes` 写路径（全部 `?` 传播，**无 `unwrap`/`expect`/静默忽略**）各自降级告警。
与 KB open 路径「拿不到锁即 continue without exclusive lock」的既有语义一致。

**行为变化仅限争用场景**：单进程无争用时 `try_lock` 立即成功，零行为变化。

### 验证（据实，含未覆盖项）

- ✅ 全量 `cargo test -p neotrix --lib`：**13158 passed / 0 failed**；`neotrix-types` 436 绿
- ✅ `cargo check -p neotrix --lib --bins` rc=0；lock 0 / layer rc=0 / plugins rc=0
- ✅ **锁被外部进程占用时实跑 daemon**：`[bg] 49 handlers spawned` 出现，**启动不再挂死**
- ⛔ **未覆盖**：该次争用复现走的是「KB open 失败 ⇒ `db_file = None`」分支，
  **新的 `try_lock` 重试路径并未被触发**（降级告警计数 0）。
  「`db_file = Some` 且 `try_lock` 被争用」这一精确场景**未构造出确定性用例**，
  该路径目前靠代码审查 + 调用方契约保证，**非实测**。
  ⛔ 小 KB 上复现不出 ≠ 已修（见 §4）。

## 6. 建议修法（备选，未实施）

1. ~~最小改动：非阻塞有界重试~~ ← **已实施**
2. **正解**：写路径整体移出 async 上下文（`spawn_blocking`）或 KB 改单写者 + 内部队列，
   由专用线程持锁 —— 顺便消除「N 个 daemon 抢同一把锁」的结构问题。
   ⚠️ 即便 1 已修，**同步 `thread::sleep` 仍占用 worker**，争用高时仍有 250ms 抖动。
3. **配套（仍未做）**：`--profile` **不隔离** KB，始终指向全局 `~/.neotrix/knowledge.db`。
   多窗并行必然互抢（本次实测即复现）。建议 profile 隔离 KB 路径，
   否则 1/2 做完仍会周期性降级。

## 7. 复核命令

```bash
./target/debug/neotrix daemon --standalone --profile probe   # 另开终端
pgrep -fl 'target/debug/neotrix'
sample <pid> 3 -f /tmp/s.txt && rg -n 'flock|lock_exclusive' /tmp/s.txt
```

判据：栈底出现 `flock` 且 `[bg] N handlers spawned` 久不出现 ⇒ 缺陷仍在。

> ⚠️ 本记录基于 **1.26M edges / 650K nodes** 的大 KB 实测。
> 小 KB 上锁竞争弱，**复现不出来不代表已修**。
> ⛔ 行号仅本次取证用，长期引用请按符号名（`lock_before_write` / `insert_or_get_node`）。