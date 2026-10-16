# LESSONS-2026-10-16-mega（第 14 档：巨表分诊＋门进化＋核心只加法）

> 本窗：500+ URL 巨表熔炼＋skill 门三档/SARIF/自证＋prune 重验＋project-map 修链＋
> 意识核心记录面进化。以下只记新血（旧档不重复）。

## L1 巨表分诊法（delta-first：500+ → 8 fetch）

- 先 `grep -li <名> ABSORPTION-*.md` 逐名查已吸收覆盖，再对未覆盖取证。
  本轮约九成落进「已入库/重复/非实体（topics 分类页·arxiv/blog·断裂串）」，
  只 8 个高信号源值得 repo 页全文。**批量源禁止一源一档刷屏**（沿 furnace L1），
  更禁止为凑数 fetch 已覆盖源。
- 记名三类缺一不可：重复（多发不加权）、非实体（无项目实体不立案）、
  无效串（空格断裂/裸 query 无法取证）。三类都要给出**原文抽样**，不能只写数字。

## L2 取不到的路径不编映射（取证诚实）

- `anthropics/skills` 的 `spec/SKILL.md` raw 404——规范层止于 README 级，
  代码级映射**如实记未深取**。猜一个路径写进映射表，就是下一个 R-GRAN-4
  （凭印象写的路径须同批核实）。
- 许可边界与取证深度绑定写进同一档附录（MIT/Apache-2.0/AGPL-3.0×2 只取设计/
  source-available 只取思想），后人不用重判。

## L3 自证夹具必须隔离（门整树扫描语义下）

- skill 门对 skills_root 整树扫死链：脏净夹具同 tempdir 即交叉污染，
  自证当场红（`clean-sarif-empty-score-100` 抓到 dirty 夹具的死链）。
  **错的是夹具不是门**——修夹具（分 tempdir），不动门语义。
- 教训：自证红了先问“夹具是否共享了被测系统的全局面”（整树扫描/进程级注册表/
  /tmp 固定路径），再问门对错。本仓进程级注册表测试已有同型清理代码，前后呼应。

## L4 整文件 rustfmt 脏时只收敛己行

- `consciousness_runtime.rs` 全文件本就不满足 rustfmt（import 重排＋长行，
  改前即有）。整文件格式化会制造 20+ 无关 hunk，违反最小改动。
- 纪律：新增行贴 rustfmt（import 排序＋行宽），用 `--check` 确认**剩余 diff
  hunk 全部落在改前即脏的行**，逐 hunk 说明。本轮：己行零新增 diff。

## L5 owner 拍板是 intake 的合法终点

- P1-2（score 接 CI）：score 实测 0 分（54 warnings＋54 notes 的诚实算术），
  无消费者＋阈值无背书 → owner 拍板“保持 advisory”，intake **关闭**并写重议条件，
  不是无限挂账。intake 缺关闭条件即烂尾。
- 反例警示：为已有关闭条件的 intake 再立“执行”任务，等于把“不做”判成“欠账”。

## L6 意识核心进化只加法（记录面先行，映射数值不动）

- `observe_user_affect` 有常驻生产调用方（bg loop `run.rs:1107`），P2 的
  confidence/evidence/destiny 在此**只记录不参与 OCC 映射**：零行为变更、
  旧单测全过（22 绿），新记录面另起单测（默认零值＋端到端）。
- 判据：进化步必须同时满足 ① 活生产调用方（R-P79）② 旧行为数值不变
  ③ 新面有独立可证伪测试。三者缺一即退回 DESIGN。
