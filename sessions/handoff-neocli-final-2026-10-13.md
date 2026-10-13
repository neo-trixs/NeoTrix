# Handoff — neocli 进化全程（2026-10-13 定稿）

> **分支**：`feat/multi-agent-absorb-2026-10-08` · **HEAD**：`b44aaa19f`
> **性质**：本会话全部 neocli/merge/吸收工作的唯一收口文档。
> 散在各轮的 handoff 不删（历史证据），但**状态以本篇为准**，冲突以本篇为准。

---

## 1. 交付总览（均已提交，均有绿证据）

### 规则 crate `nt-neocli-rules`（独立，可红树验证）

| 模块 | 来源 | 测试 |
|---|---|---|
| input（碎片重组＋证据门） | dsh-TUI | 变异探针 5 红已还原 |
| migrate（确定性幂等＋callId 绑定） | dsh-TUI | 含拼接歧义 `\u{1f}` 专测 |
| status（ctx 条＋TPS） | dsh-TUI，复用 nt-term-viz | 阈值 50/20/0 |
| source（JSONL 纯解析） | dsh-TUI migrate | result-before-call 照绑 |
| replay（合并＋长行折叠） | dsh-TUI | 跨子任务永不合 |
| gate（投递门控＋rewind 边界） | dsh-TUI | 命令表区分 skill/命令 |
| esc（Esc 阶梯 11 级） | dsh-TUI | 优先级逐级 |
| truncate（尾截＋中截） | dsh-TUI launchpad | 字符边界 |
| focus（焦点环） | dsh-TUI launchpad | 回绕恒等式 |
| undo（有界 100） | dsh-TUI vim/Ctrl+Z | 超容丢最旧 |
| held（保持队列恰好一次/永不打包） | dsh-TUI delivery | 二次 take 空 |
| keymap（默认表＋改键三拒） | dsh-TUI＋OpenCode | 固定键/重复/形状 |
| compact（规划＋preview） | OpenCode/dsh-TUI | force 绕阈值 |
| permission（三预设＋门控＋路径域） | dsh-TUI（Shift+Tab/ask/never） | 兄弟前缀陷阱 |
| hooks（事件＋matcher 三分支＋if） | Claude Code | 沉默≠批准 |
| retention（1000＋原子尾＋脏行跳过） | Twigpine/zero | 等阈值即拒 |
| trace_query（谓词＋热点） | dsh-TUI /trace 前半 | 未知前缀报错 |
| trajectory（时间线三模式＋跳转） | dsh-TUI /trace 前半 | 空进空出 |
| import_map（first-wins＋确定性序列化） | E4 自研（store 自生成 ID 对不上 UUID） | 冲突保首次 |
| instructions（8KiB/件＋32KiB总量＋整件丢） | Twigpine/zero | 残文不如缺文 |
| config（TOML 读写＋原子＋应用） | E8 自研 | roundtrip＋坏文件修 |

**crate 共 243 测试，全绿**（红树可跑；`cargo test -p nt-neocli-rules`）。

### bin（10 子命令＋set-preset，19 测试绿）

Run（委派 ntcode）/ MigrateList / Migrate / Status / Live / Reassemble /
Rea（三路径真机验证）/ Doctor（四维）/ Exec（委派＋退出码透传验证）/
Compact（三路径）/ Config（展示＋set-preset）。

### 合并（L5 双核心）

Phase 0-3b：bridge 边界＋16 项裁决（15 分 2 比）＋ARCHIVE 登记＋
crystal_state/plugin_registry 入口；Phase 3c 设计文档（不动代码）；
`check-crystal-plugins.sh --selftest` 常驻 PASS（G1=1 G2=1 G3=1）。

### 文档

总表 V3（六源对标）＋Zero 分析＋Claude 分析＋不吸复核（认错 1＋细化 1）＋
ADR-L5-MERGE＋DESIGN-L5-PHASE3C＋本 handoff。

---

## 2. 当前状态（2026-10-13 收工时）

- **零 WRITTEN-BLOCKED**：所有已写代码均有绿证据（上次 rea 纠正后保持）。
- bin 19 绿／crate 243 绿／clippy 三 lint 我的文件零命中。
- **树当时绿**（收工时 bin 通道通；红绿是共享树常态，动手前重验）。

---

## 3. 未完成（带精确解阻条件，不是"稍后"）

| 项 | 卡点 | 解阻判据 |
|---|---|---|
| E1/E4-bin（会话管理＋migrate 执行＋existing 注入） | NeobotStore 他窗活跃 | 相关文件 `find -mmin -30` 空＋`cargo check -p neotrix-neobot` 绿 |
| serve 切换到 bridge | `nt_crystal_serve.rs` 仍 M | 同上（该文件） |
| Phase 4 删死代码 | 需全树绿验证 | `cargo check --all-targets` 0 error |
| 能力树／技能 selftest | 文件他窗占用 | 同上 |
| N2 skill 消解表 | 需先读 `skill_loader.rs` 全调用点＋查占用 | 同上 |
| N4 verify 食谱 | 落点待设计 | 先定沉淀格式 |
| E9 剩（详情展开／热点 time 真聚合） | 需渲染层或宿主数据口径 | 先定口径 |
| E10-13／vim／双 hive | P2／归架构 | 另行排期 |

---

## 4. 本会话经验（新增的可复用教训）

1. **TOML 内联形态坑**：`toml::Value::Table(..).to_string()` 吐 `{ k = {...} }`，
   `from_str` 拒收。序列化必须走 derive-Serialize 文档形态。roundtrip 测试是唯一防线。
2. **原子写 tmp 须带进程内序号**：pid 只能防多进程，同进程并行测试共用 tmp 会 rename 竞态串味。`pid-seq` 双键。
3. **`//!` 断裂第四次**：`///` 块中换行续写误用 `//!` 即 E0753。模式已固定，见一次修一次。
4. **`assert!(matches!(…), "中文literal")` 宏解析误报**：简化断言绕过，逻辑不变。
5. **E0753/E0716 类错误优先看行号而非猜语义**：本轮 4 次全是机械错，平均 2 分钟一条。
6. **独立 crate 是结构性解耦**：本轮全程红树，crate 243 绿一次没断——抽离决策（用户拍 A）是本会话 ROI 最高的一步。
7. **`--json` 纯净用字节数验证**：`2>/dev/null | wc -c` 得 0，比"看了没输出"强。
8. **backends 缺席是 N3 真发现**：`ntcode absent` 不是测试脏数据，是 run 默认后端未安装——doctor 的价值正在于此。

---

## 5. 下一窗口第一动作（按序，不跳步）

1. `cargo check -p neotrix --bin neocli`：红 → 读错误归属（`^...error` 文件属他窗即停，只报不碰）；绿 → 下一步。
2. `cargo test -p nt-neocli-rules` 确认 243 基线还在（防他窗改坏依赖）。
3. 按总表 V3 §3 优先级取顶：E1/E4（若 NeobotStore 已稳）否则 N3 剩余维／E9 后半口径设计（零编译依赖）。
4. 任何提交前：`git status --porcelain` 确认 `--only` 路径无他人 WIP；删文件必须带 `DELETION-INTENT` 行（prepare-commit-msg 门）。
