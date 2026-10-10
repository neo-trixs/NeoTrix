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

## 5. 建议修法（交 owner，本记录未实施）

按代价/收益排序：

1. **最小改动**：把 `lock_exclusive()` 换成 `try_lock_exclusive()` + 有界退避重试
   （如 3 次 × 200ms），失败则**沿用 open 路径同款降级**（跳过本次写 + `log::warn!`）。
   与既有降级语义一致，且不再阻塞 worker。
2. **正解**：写路径整体移出 async 上下文（`spawn_blocking`）或 KB 改为单写者 +
   内部队列，由一个专用线程持锁 —— 顺便消除「N 个 daemon 抢同一把锁」的结构问题。
3. **配套**：本机 KB 是**全局共享**且 `--profile` **不隔离**它；
   多窗并行时必然互抢。建议 profile 隔离 KB 路径，否则 1/2 做完仍会周期性卡顿。

## 6. 复核命令

```bash
./target/debug/neotrix daemon --standalone --profile probe   # 另开终端
pgrep -fl 'target/debug/neotrix'
sample <pid> 3 -f /tmp/s.txt && rg -n 'flock|lock_exclusive' /tmp/s.txt
```

判据：栈底出现 `flock` 且 `[bg] N handlers spawned` 久不出现 ⇒ 缺陷仍在。

> ⚠️ 本记录基于 **1.26M edges / 650K nodes** 的大 KB 实测。
> 小 KB 上锁竞争弱，**复现不出来不代表已修**。
> ⛔ 行号仅本次取证用，长期引用请按符号名（`lock_before_write` / `insert_or_get_node`）。