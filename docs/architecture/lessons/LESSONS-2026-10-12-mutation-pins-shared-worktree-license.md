# LESSONS 2026-10-12 — 变异钉子会骗人、混合文件不能靠 hunk 暂存、许可别信 API

> 背景窗口：NTH 四阶段收尾 → neobot 后端五缺口（handoff / routines 守护 / review queue /
> budgets / attention）+ DS Bot 取源。全部为**本窗口实测**，每条都带「当时怎么错的」。

## L1（最贵）变异「没 bite」的第一嫌疑：**测试输入恰好让错误实现也能对**

**现象**：给协调者简报的排序写了钉子（`items.sort_by_key(优先级, subject)`）。
把排序改成只按 subject 排 —— **测试照样全绿**。

**根因**：测试用的 review id 是 `r1`，而另一条 id 是 `handoff-<uuid>`。
字母序 `"handoff-" < "r1"` ⇒ **两种排序给出完全相同的顺序**。测试是**因为运气**绿的，
它根本没有在测排序。同窗口另一例同型：budget 的 fail-closed 测试不存在，
把「读失败就放行」的分支改掉，18 个测试全绿。

**判据（写下来）**：
1. 钉排序 ⇒ 用例的 id **必须让「错误排序」给出错误答案**（上例改成 `a-review`，
   字母序在 handoff 之前，去掉优先级排序立刻见红）。
2. 钉 fail-closed ⇒ 必须有一条**真的制造错误**的用例（budget：把表 `DROP` 掉），
   不能靠「读代码看着对」。
3. **每个变异探针都要真的跑一遍**。红了才算钉住；没红的第一反应是「测试有问题」，
   而不是「变异太弱」。

## L2 共享工作树：**混合文件不能靠 hunk 级暂存**

**现象**：`bin/neobot.rs` 里混着我（budget/attention CLI）与他窗（readiness STRICT 闸门）
共 7 个 hunk。想只提交我的部分。`git add -p` 是交互（仓库明令禁用 `-p`/`-i`），
于是改用 `git apply --cached` 喂一个只含我 hunk 的 patch。

**结果**：**静默贴错位置** —— 纯插入 hunk（`@@ -X,0 +Y,n @@`，无上下文行）被 git 合并成
一个 hunk 追加到**文件末尾**（`mod tests` 之后）。`git diff --cached --stat` 显示
「1 file changed, +99」**看着完全正常**，实际那一版语法都不过。

**判据**：
1. ⛔ **纯插入 hunk 没有锚点，`--cached` 无法精确落位**。混合文件的合法出路只有两条：
   **整文件提交**（先验证可编译）或**不提交**。
2. 核验暂存内容**必须看 diff 正文里的关键词**，不能只看 `--stat`/行数 ——
   本次就是靠「搜他的关键词应为 0、搜我的应为 >0」抓到的。
3. 整文件提交前必须确认**他窗 hunk 引用的符号已在 HEAD**
   （本次：`readiness`/`ReadinessAction` 已随 `92247fe87` 入库 ⇒ 无断链）。
   这正是与 `f4bfa1444` 断链事故的区别：**扫进去的符号在不在库里，决定提交是修复还是引雷。**
4. 含他人 hunk 提交时**必须在 commit message 里声明归属**（仓库归属约定：要么移出工作树，要么说明）。

## L3 「记录声称已做而实现从未入库」—— 本窗口自己犯了一次

对账台账里写「NTH 文档未入 README 索引，**已在同轮补**」。收尾自查时实测
`rg -c NTH-ARCHITECTURE docs/architecture/README.md` = **0** —— 从未真做。
**这类假记录比没有记录更危险**：下一个 agent 相信它，就不会去补。
⇒ 写「已做」的那一刻就要 `rg` 一次；自查时发现，改成「**当时只写了未做，10:52 已补**」
（**留痕不抹除**，否则又造一条假记录）。

## L4 入口点门（`check_tool_entrypoints.py`）的调用边**看不见接收者前缀**

`CALL_RE` 带负向断言 `(?<![A-Za-z0-9_:.])` ⇒ `self.tick(..)`、`daemon.run_forever(..)`
**不产生调用边** ⇒ 方法链上的跑轮点反向链为空 ⇒ 门必报「找不到插件装载点」，
即使 CLI 侧确实装了。
⇒ **新增跑轮面一律用自由函数**（与既有 `fire_routine`/`sweep_routines` 同规约），
状态用显式参数传（`&mut DaemonState`）。这不是门有病，是本仓的形状规约。

## L5 许可分类：**匿名 API 的 `NOASSERTION` 不等于「无许可」**

`docs/notes/…recon` 按 GitHub API 记：`openbot`/`OpenGhost`/`douchat` = 无许可 ⇒ 只取设计。
raw 实读证明三者**各有许可文件**，且性质完全不同：
`openbot` = **PolyForm Noncommercial**、`OpenGhost` = 代码 MIT + 视觉/名称保留且禁商用、
**`douchat` = AGPL-3.0**（抄代码会传染 ⇒ 硬停）。
⇒ **许可核实主路径永远是 `raw.githubusercontent.com` 的文件正文**，
API 分类只当线索。AGENTS 早写过这条，本窗口是**第二次**被它绊到，仍旧踩了。

## L6 工程判据两条通用化

1. **先判「实测基线」再动手**：本窗口五个缺口里有三个的文档描述是**陈旧的**
   （「routines 有表无调度器」实际 fire/sweep/CLI 早就在；「review 无版本绑定」
   实际 `nt_panel` 早有且真缺的是**零消费方**；「budgets ⛔ 无」实际缺的是
   **跨轮次累计**而非 token 配额）。**照着陈旧描述干活会造重复轮子。**
2. **零读点纪律在设计期就要生效**：两处我主动拒接（review 的 agent 侧自动入队触发器、
   DS Bot 的 Chief 编排），理由都是「语义无定论 / 本仓无消费者」⇒ 造零读点 +
   发明语义。**写进文档的「不做 + 解冻条件」比默默不写更安全。**