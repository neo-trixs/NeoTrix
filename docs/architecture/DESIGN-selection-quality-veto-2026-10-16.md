# DESIGN — 选型层质量否决（selection quality veto）v1

> DESIGN-ONLY：只给定形状与判据，不动 `.rs`。实现另排 cargo 空闲窗。
> 动因：E4 长检 11/12 FAIL（`models/training/e4_last.json`）对 serving 路径
> **零约束力**——纸面门（签字分级制教训：无技术绑定力的勾选等于没有门）。

## §0 现状证据（全本仓实测 file:line）

- `crates/neotrix-neobot/src/nt_llama.rs:292` `select_best_model()`：按体积降序取首，
  **无任何质量过滤**（9B-5.24GiB 今日已是“最优”，与 E4 结果无关）。
- 同文件 `:664` `auto_start()` 消费它 → 本机 serving 默认路由。
- `neotrix-core/.../nt_io_provider/common/factory.rs:1021` 跨 crate 调用
  `auto_start()` → gateway 注册为 Trusted 本地 provider（生产活线，非死槽）。
- 池 UI 过滤（`default_max_model_gb`，已推导式落地）只管“装得下”，不管质量——
  两者正交，互不替代（见池函数文档注记）。

## §1 目标 / 非目标

- 目标：E4-FAIL（及未来质量门）对**默认路由**有技术绑定力；显式指定模型的
  调用不受影响（不删能力，只管默认）。
- 非目标：不动今日 serving 默认（仍 4B 系）；不动 ctx 阶梯/OOM 回退；不重跑 E4。

## §2 方案（推荐 A）

**A. verdict 登记表 ＋ `select_best` 否决滤器（推荐）。**

- 登记表：`models/quality_gates.json`（入库，随仓版本化），schema：
  `[{model_id, verdict: PASS|FAIL, probe, probe_version, date, score, prompt_tokens}]`。
  首行即本次 E4 记录（9B-Q4_K_M → FAIL，`e4_last.json` 为凭）。
- 滤器：`select_best` 系新增纯函数 `apply_quality_veto(models, verdicts)`：
  剔除“最新 verdict 为 FAIL”的模型；**缺席记录＝放行**
  （fail-open：无评测史的机器不许变砖；否决只绑定已记录的 FAIL）。
- 逃生口（必须大声）：`NEOTRIX_ALLOW_UNVETTED=1` 绕过否决，但打 WARN 日志
 （含模型 id＋verdict 日期）；显式路径/配置指定的模型永不经过否决。
- 实现量级：+60 行内＋单测（见 §4），单 crate（neotrix-neobot），零跨层。

**B. 按模型 env 硬开关（如 `NEOTRIX_ALLOW_9B`）——否决。**
每模型一开关不扩展，无证据链（开关状态不在仓内），复现 E4 时还得人肉对开关。

**C. 维持现状——否决。**E4 存在但绑定不了 serving，即纸面门；与本周所立
“报 PASS 却结构上不可能失败先修裁判”原则直接冲突。

## §3 落点（实现窗按此下刀）

1. `nt_llama.rs`：verdict 表加载（`models/quality_gates.json`，缺失/损坏→空表放行＋WARN）；
   `select_best_model()` 内调 `apply_quality_veto`；`auto_start()` 零改（自动受益）。
2. `factory.rs:1021` 侧零改（否决发生在选型层，网关自动继承）。

## §4 测试要求（实现窗执行，本窗不定）

- 活夹具：9B-FAIL 记录在表 → `select_best` 跳过它（必须红转绿项）。
- 死夹具：全 PASS 表／空表 → 行为与今日一致（零回归）。
- 缺席 verdict 夹具：未知模型放行（fail-open 锁死）。
- 门自证按新门纪律（活＋死合成夹具，`--selftest` 式双向）。

## §5 验收与排期

- 验收：§4 三夹具绿＋`cargo test -p neotrix-neobot --lib nt_llama` 全绿＋lock 0。
- 排期：cargo 空闲窗＋`nt_llama.rs` 无他窗 WIP 时（今日 09:33 有他窗测试区施工，
  动工前重验 `git diff --numstat`＋`-mmin -10`）。
