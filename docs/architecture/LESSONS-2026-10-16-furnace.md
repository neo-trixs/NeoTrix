# LESSONS-2026-10-16-furnace（第 13 档：熔炉轮方法论）

> 本窗：40+ URL 熔炼＋6 代码提交＋E4/veto/池/宪章。以下只记新血（旧档不重复）。

## L1 熔炉三线（取证→深读→落账，许可先行）

repo 页全取证 → 源码深读限 1–2 件（router.py/SKILL.md/ARCHITECTURE 级）→
落账固定三段（信号/映射/接线）。许可未核实按最严（设计-only）；
copyleft/CC/无 LICENSE 源永不逐字。批量源用一档多源格式，禁一源一档刷屏。

## L2 否定断言两次翻车（R-GRAN-1 再犯）

- “curves 无 access 项”：只读了 `curves.rs`，调用方 `pruner.rs` 早有该项。
  读函数体≠读调用点，第三次踩同一条。
- “tripwire 类型化子系统”：grep 域限 `neotrix-core/src`＋crates，
  真身在 `plugins/scripts`。 scoped grep 的零命中只能证明“该域无”，
  不能证明“全仓无”——否定断言必须全仓无截断或改称方法论 homolog。
- 纠正律：映射表每行必须附**调用点**证据；证伪后书面纠正＋不删原判
  （本窗 5 档纠正：RUSTRAK/AI-MEMORY/BINARY/POLYLANE＋decay 行）。

## L3 他窗红的三件套（mtime＋diff＋log）＋只修编译

归属判定：`stat` 新鲜度＋`diff --numstat`＋`log --oneline -1 -- <file>`。
修他窗文件只做编译修复（类型标注/移位），行为一律不动，留工作树不暂存，
报告即交接。本窗：finance `: f64`＋keymap 移出 impl（ brace 平衡下
E0432 真因是 impl 内关联函数——缩进具欺骗性，大括号计数为准）。

## L4 真机验证是第二验证面

单测绿≠生产对：`env!` 运行期陷阱（CARGO_MANIFEST_DIR 在 `cargo run` 下是
顶层包）只在真机探针现形。凡涉“运行期定位资源”的代码，必配一次真机演示
（/tmp 探针，零触树），否则不提交。

## L5 共享树三件套（今又见）

staged 防 clean；`--only` 防卷入（提交后必 `git log -S` 自查）；
他窗会顺手带走 staged（3646c8ca9 带走 3 件，内容完好——index 不是保险箱，
落盘＋早提交才是）。

## L6 intake 条件制（顶住“全执行”压力）

无激活条件不动代码——条件是证据不是借口：每次复核留痕（树脏数/cargo 数/
触发 grep），复核本身即执行。用户授权“缺啥找啥”时，找的顺序是
校准依据＞活落点＞DESIGN，先有落点再动代码（attest 脚本/pass@k 皆此序）。

## L7 未验证 Rust 不提交（staged＋resume 命令）

树红时：独立逻辑抽 /tmp rustc 先行绿＋ stage 保护 ＋ resume 命令书面化
（`cargo test -p neotrix --lib skill_registry decay_forgetting` 拆两次）。
提交是验证的结果，不是工作的结果。
