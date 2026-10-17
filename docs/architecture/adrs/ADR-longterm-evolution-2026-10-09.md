# ADR：长期进化设计 —— 分离、减重与门的三原则（2026-10-09）

> 地位：把本轮（晶体 `plugins/` 分离、46 模块删除、CLI 收敛）背后的判据写成
> 可执行的长期规则。违反本 ADR 的改动应在 review 打回，而不是事后打扫。

## P1 分离判据（机械，按顺序问）

1. **有生产调用点吗**（bin / entry / 层 / facade / 测试之外的构造）？
   有 ⇒ 内核/主树；无 ⇒ 下一条。
2. **被内核使用吗**？是 ⇒ 留（方向：插件消费内核合法，内核回指插件非法）。
3. 两者皆无 ⇒ **孵化位**（如晶体 `plugins/`），不是删除；
   连续两轮仍无根 ⇒ 进 `layer-map` 的 `dead_modules` 待删清单。
4. 跨层引用唯一合法通道是**消费方自己那层**的 facade
   （目标层 facade 无效；`neotrix::{A,B}` 花括号搜索防漏删）。

## P2 减重协议（删前六查，缺一不可）

删一个模块/二进制前必须全部通过（本轮 46+5 处即此流程）：

1. `use`/`构造点` 全仓零命中（`neotrix-core/src` + `crates` + `apps` +
   `.worktrees` + benches/examples/tests；注释/测试/mod 声明不算根）。
2. 他窗 WIP 豁免：`.worktrees` 有构造 ⇒ 停（`nt_crystal_llm_bridge`、
   `nt_code_graph`、`nt_core_model_gateway` 三例）。
3. 门面残留：删 `pub mod` 同时删 `pub use`，空 section 头一并收走。
4. 三类基线同步收敛（只许缩小）：`*-baseline.txt` 中该文件条目、
   capability registry overlay 中指向它的节点（**废弃标记，不静默保留**，
   本轮 `nt_agent_eval`/`nt_reexplore` 两节点 `deprecated=true`）。
5. `git rm`（可恢复）+ commit message 写清计数；`DELETION-INTENT` 逐行声明。
6. 删后重跑：`--lib` 全量 + 三道门（lock/layer-deps/自家门）+ code map 重建。

⛔ 禁止事项：为删而删改名（命名门只卡**真正新增**文件，重命名债搬家不拦）；
删测试覆盖率不达标的**活代码**；动他窗未提交文件。

## P3 CLI 面纪律（本轮收敛的结论）

- 退出码：0 成功 / 1 运行时 / 2 用法 / 78 仅 social（配置缺失）。
  stub 禁止 exit 0（要么删子命令如 `Discover`，要么非零）。
- `--json` 走 stdout，诊断走 stderr；JSONL 载荷码与进程码**同时**置位。
- 假开关（解析但丢弃的 flag，如 `--output-schema`/`--max-rounds`）视为缺陷删掉。
- 信任边界不同不合并引擎（`browse` 可带身份 vs `web fetch` 匿名是**设计**，
  不是重复；共享退出码约定即可）。
- 每个 `[[bin]]` 必须有调用方（Makefile/CI/launchd/脚本）或注明 dev-only；
  未声明的 autobin 要么声明要么删（`trade_kb_*` 教训）。

## P4 门与记录纪律（防腐）

- 门必须可被触发（绿色≠有效：保证须同时"能被触发 + 被消费为门"）。
- 基线只许缩小（`--update-baseline` 是重测，不是调参）。
- 门记录带时间戳；改 `.rs` 重跑 lock（禁沿用旧值）。
- layer-map 数字限干净检出口径；`files/lines` 随结构改动同步更新。
