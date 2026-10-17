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

## L7 变异须辨断言方向（force-match vs blinding）

- "去掉守卫必红"只对"应发"断言成立。skill-gate `--when` 的 live 断言
  （无 when 描述必发 note）用 blinding 变异（WHEN_RE 不可能匹配）反而全发、
  自证全绿——探针失明。正确变异是 force-match（恒成立 ⇒ 永不发），live 双红、
  dead 保持绿。先问"我的断言测的是存在还是缺席"，再设计变异。
- 实证：`check-skill-gate.sh` force-match 变异 `MUTANT_RC=1`（2 FAIL）；
  blinding 版 `MUTANT_RC=0` 全绿（错探针，已纠正）。

## L8 shell `$var` 紧跟非 ASCII 必 brace（macOS bash 3.2）

- `set -u` 下 `$var` 紧跟全角字符会被解析进变量名而 crash（`_label（` 读成
  `label（` ⇒ unbound）。绿跑从未走进该分支（拒绝分支只在变异时触发），
  bug 潜伏——变异探针实锤。修法：紧跟非 ASCII 一律 `${var}`；
  全仓 `grep -P '\$[A-Za-z_]\w*[^\x00-\x7F]'` 复扫（本轮仅两处）。
- 实证：one-liner `sh -c 'set -u; _label=x; echo "a $_label（b）"'` 复现；
  变异（去 symlink 守卫）首跑 crash、brace 化后重跑干净红 10/2。

## L9 自证计数禁子 shell 包 cd

- `ok/no` 计数器在 `( cd …; … )` 子 shell 内自增传不回父 shell ⇒ 全 ✅
  却 "0 通过 / 0 失败"。自证先证出了自证的错。修法：不用子 shell 包
  （自证后直接 exit，无需 cd 回），注释注记。
- 实证：`check-commit-deletions.sh --selftest` 修前 0/0、修后 4/4。

## L10 超时门先分段计时＋"已修 O(n)"须复测＋静默失能最坏

- `check-dead-config-flag` 超时 RC=124（>240s）：连抓三错——strip（0.8s）、
  difflib（0ms/call）、跨表求和（1.1s）全无辜，真凶是第四 suspect
  （逐字段全仓正则 ~0.9s/个）。手推≠实证，分段计时是唯一准绳。
- scan_once 的 O(n) 修是真的，但主循环 O(候选×全仓）原样保留——
  修了一半的复杂度等于没修。修法：语料一次＋宏倒排，240s→4.2s。
- 基线路径搬迁后不存在，`load_baseline` 静默返空集 ⇒ 677 条裁决永不生效、
  门空转报新增。超时至少人人可见；静默失能是"报 PASS 却不可能失败"同族。
  路径类 Moves 必须 grep 全仓同步硬编码。

## L11 夹具三律：同义＋预置＋保真

- 同义：夹具声明与断言必须同义。truth 自证夹具声明了 `orphan` 又断言它
  未声明——自证首跑即红，修夹具不是修门。
- 预置：基线空时门走短路分支，comm 反转类变异测不到。layer 自证基线预置
  无关条目迫使门走比对分支，重跑干净红。
- 保真：stripper 夹具必须拷真品。unwrap 自证用 degraded 版（不剥字符串）
  则 `r#"..."#` 夹具必假红；`cp nt_topology.py` 进隔离仓。
- 实证：三门自证 3/3＋3/3＋3/3，三变异干净红。

## L12 删除声明整行精确匹配（`grep -qx`）

- 删除门判据是整行精确匹配，尾随注释即失配。本轮首提因
  `DELETION-INTENT: <path>  # 注释` 被 `.git/hooks/prepare-commit-msg:5`
  拦，去注释一次过。门有效，判据须知：声明行后无附言。
- 实证：`a6c4de512` 落账记录。

## L13 认领禁批量＋删文件协议补 rg

- `--update-baseline` 全量扫会把他窗新鲜债一起洗白（本轮 12 条里 10 条
  他窗）。只认领自己的行（备份＋排序＋diff＋重跑），余红留给主人。
- `git rm` 后必 `rg <文件名> docs/ docs/sessions/`：历史引用走基线认领
  （不改字），新引用才改字。本轮删除门漏了这一环，drift 门补上
  （12→10）。
- 实证：`6006113c5`（基线 diff 仅 +1 行，重跑 12→10）。

## L14 进化先审活点（机制存在≠机制活着）

- daemon KB 环代码完整但默认关，`record_meta_cognition_defect` 有定义无调用——
  两处"看起来有进化能力"实际都没在跑。补机制前先列活点表（调用方 grep＋
  开关默认值），只补"最后一公里"（本轮：handoff→LESSONS 蒸馏器），不另起
  平行管线（R-P79 的进化侧形态）。
- 实证：活点审计 → `nt_lesson_distill.py`（自证 L1/L2＋变异红）→ 125 候选中
  7 条入 L7-L13；daemon 开关／defect 路径维持 intake 不动。
