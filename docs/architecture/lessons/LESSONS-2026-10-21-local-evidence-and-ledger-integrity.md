# LESSONS-2026-10-21 —— 本机取证环境三坑 ＋ 整文件台账的「基于旧 HEAD 构造」

> 档案类型：**方法论教训**（非正典）。正典在 `RUST-STANDARDS.md §17.11`；本档记录
> 2026-10-21 外贸回复扩展熔炼窗（SIM-72）**本窗亲身踩过**的 6 条，每条带当场证据。
> 判据纪律按 LESSONS-2026-10-09-assertion-granularity：否定断言须无截断枚举 ＋ 对照探针。

---

## L1 「离仓 harness 绿」只能证明**规则逻辑对**，证不了**接线对**

- **现象**：离仓 harness **7/7 全绿**，但仓内一编译就红。
- **证据**：`nt_io_web/nt_api_leads.rs` 里 `store.append_audit(…, Some(&json!(..).to_string()))`
  传的是 `Option<&String>`，而形参是 `Option<&str>`（**Rust 不在 `Option` 内做 deref 强转**）
  ⇒ E0308。harness 里 `append_audit` 是桩 ⇒ 永远绿。
  改法按 `api.rs::audit_or_warn` 既有写法：`let d = ..to_string(); … Some(d.as_str())`。
- **为什么不能照抄**：harness 的价值是「让规则逻辑可测」；一旦它**桩掉了接线面**，
  它就系统性地看不见接线面的类型错 —— 而接线面恰是「导出 ≠ 调用」最容易漏的地方。
- **判据**：① harness 结论只能写成「规则逻辑成立」，**不能**写成「实现可用」；
  ② 任何**跨模块调用**必须在仓内过一次 `cargo check`（`cargo check -p neotrix --lib` 足够，
  6 分钟量级，不需要链接）；③ harness 的桩清单要显式写出「哪些签名被桩掉了」。

## L2 加了**入口**不等于**接线**：「导出 ≠ 调用」的第 N 次

- **现象**：给 `TradeOrchestrator` 加了同规则入口 `capture_conversation_inquiry`（FT02b），
  写完读起来「贸易域也有入口了」—— 实际上零生产消费方。
- **证据**：`rg_reliable.py 'capture_conversation_inquiry'` hits=6（**全是文档提及**），
  `git grep -- '*.rs'` **零命中**；仓内 `docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv`
  已把它标成 `dead / 0 / pending-review`。
- **为什么不能照抄**：「规则面 + 入口面都写了」是最容易自我说服的完成态；
  AGENTS.md 记的「「导出 ≠ 调用」已错过 3 次」本窗又添第 4 次。
- **判据**：新增**公开入口**前，两步：① 查 `zero-consumer-ledger` 有没有同形态条目；
  ② 穷举消费方（`rg_reliable.py` ＋ `git grep` 异源）。**判据要落在「谁会调用它」上**，
  不是落在「它有没有被实现」上。零消费方的入口 ⇒ **撤回**，不留「备用入口」。

## L3 整文件台账：**基于旧 HEAD 构造** ⇒ 静默回退（本窗真踩并已修）

- **现象**：给 `TODO.yml` 追加 6 条后续任务，用 19:5x 抓的 **HEAD 快照**构造新文件，
  19:58 用临时索引提交 ⇒ **把他窗 19:5x–19:58 之间刚提交的 5 条顶掉**
  （`full-lib-green-evidence` / `taint-hits-manual-triage` / `zero-consumer-next-batch-scope` /
  `suggestion8-structured-rules-extension` / security-wiring 既存红那条）。
  证据：提交 `6ded8625c` 的 diff 显示 `- id: full-lib-green-evidence` 等 5 条被删；
  头数字还「看着对」（105→106）⇒ **头数字对了不代表内容没被回退**。
  修正：`c0b749049`（基线换成 `6ded8625c^` 的真基线 ⇒ 111 条 = 他窗 105 + 我 6），
  并逐条复核 10 个 id 都在 HEAD。
- **为什么不能照抄**：「我抓到 HEAD 时它是这样的」与「我提交时它还是这样」之间隔了别人的提交；
  AGENTS.md 写明的失效形态（**「提交成功」不等于「你的内容还在」**）本窗又中一次。
- **判据**：整文件台账（`TODO.yml` 这类）提交前，
  ① 基线**现取**：`git show HEAD:<file>`（不���用早先快照）；
  ② 提交后**双向复核**：我的新条目仍在 HEAD ＋ **他窗的条目没被我顶掉**
  （两边 id 集合求差，而不是只看头数字）；
  ③ 共享 index 有他窗暂存时，**只声明自己的路径**（`nt_commit_safe.sh` 走临时索引）。

## L4 本机取证环境的三个坑：**都不是代码问题**，但会伪装成代码问题

| 坑 | 现象 | 证据 | 正解 |
|---|---|---|---|
| **链接/编译峰值被 OOM 杀** | `error: could not compile neotrix (lib test)` | 真相在下一行：`process didn't exit successfully … (signal: 9, SIGKILL: kill)`；机器 16 GB 内存、**swap 用 13.59/14.34 GB**、同时 37 个 cargo/rustc | `bash plugins/scripts/ops/nt_test_lib.sh --shards N`（**只链接一次**）；⛔ CI 承担全量 |
| **会话/服务器重启带走后台构建** | 连续 3 次构建被重启打断 | 三种托管全被带走：shell `&`、Python `start_new_session=True`、**`launchctl submit`**（作业随用户会话一起没） | **cron 每分钟自愈** + PID 锁判活 + 「失败即停」+ 内存闸（free pages 不足就跳过本轮） |
| **`rg` 在重 I/O 竞争下静默返回 0** | 「全仓 0 引用」结论不可信 | AGENTS.md 2026-10-21 升级条：同机 54 并发 cargo 时 `rg` 无输出无 stderr；稍后同命令又正常 | `plugins/scripts/ops/rg_reliable.py`（对照探针 ＋ `git grep` 异源 ＋ 词边界）；探针不健康 ⇒ 结论判「不可信」而非「0 命中」 |

- **判据**：看到「编译失败」先分清**断言错 / 实现错 / 环境杀**（LESSONS-2026-10-08 L4 的同一条，
  本窗又遇到一次新形态：**环境杀**）；`signal: 9` + swap 满 ⇒ 是环境，不是代码。

## L5 管道的 `$?` 是**尾命令**的（LESSONS-2026-10-08 L11 的第 N 次）

- **现象**：自愈 runner 里 `cargo … | tail -25` 之后紧跟 `stamp "rc=$?"` ⇒ **恒 0**。
  证据：launchd 版的 runner 里 `cargo` 根本不在 PATH（`command not found: cargo`），
  脚本照样打印「STEP A rc=0」—— 若不核对就会把「cargo 都没找到」记成「测试通过」。
- **判据**：要门的退出码 ⇒ **不接管道**（重定向到文件再 `tail` 文件），
  或取 `PIPESTATUS`（bash）/ `$pipestatus`（zsh）。⛔ 报告里写「rc=0」时，
  那个 rc 必须来自**被测命令本身**。

## L6 自愈脚本的三个必要件（从 L4② 派生）

1. **PID 锁判活**：上一次被重启打断 ⇒ 下一轮自动续跑，且**不重复起第二个**。
2. **失败即停**：第一步失败就退出（别把后续步骤的 CPU 也烧掉）—— 依赖已缓存 ⇒ 下轮从头再来很便宜。
3. **资源闸**：内存/负载不足时**跳过本轮**而不是硬撞（否则重试本身在制造 OOM）。
   判据示例：`vm_stat` 的 `Pages free` 低于阈值就 skip。
