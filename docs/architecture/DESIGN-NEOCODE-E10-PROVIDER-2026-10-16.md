# DESIGN：E10 provider 抽象＋L10 picker 接线（neocode 选择器立体化）

> 状态：**落地（2026-10-17，`4e1101f21`＋`8e69e904e`）**——条目形态、池装配、
> state 接线、picker provider 维（Tab/BackTab 圈定＋作用域过滤＋标题 tabs＋
> serde 前向兼容）全部在库；扁平契约冻结由单测钉死。
> **effort 草稿未接**：无执行面（改了何处 eff？无处落）——接了即假承诺，
> 待 effort 存档槽位出现（E5 非目标注记仍有效）。

## E1 现状断层（实测）

- 供给侧：`NtFreePoolAsk.models` 是无元数据字符串（`"mimo-free"`），
  provider 归属与 effort 档位**无处存放** —— `ModelPicker.providers`／`efforts`
  今日只能填空（空＝退化单列，行为正确但无维度）。
- 消费侧：TUI 用 `NtPicker`（无 tabs／effort 位），与 `ModelPicker` 是两套状态机。
- 结论：先统一**模型条目形态**，再合状态机。顺序不可反（先合状态机＝给空维度写 UI）。

## E2 条目形态（唯一新增类型）

```rust
pub struct NtModelEntry {
    pub id: String,        // 现 model_ids 串，原样（兼容 display／pin 键）
    pub provider: String,  // 如 "mimo"／"cli"（由 id 前缀派生？不——显式填，见 E3）
    pub efforts: Vec<String>, // 空＝该后端无 effort 档
}
```

- `NtFreePoolAsk::new(models)` 签名**不动**（调用方 5 处，零 churn）；
  加 `with_entries(Vec<NtModelEntry>)`，未给条目 ⇒ provider="local"，efforts=[]。
- provider 派生**禁止猜**：不从 id 前缀切（`"cli-free×2"` 含 ×2 后缀，前缀切会错）。
  条目由各后端装配点显式填（ntcode GradingPool／neotrix pool）。
- 选路语义：`set_pinned` 照旧按 id（条目 id 即旧串，pin 键不变）。

## E3 接线位（两处，不多）

1. `NtTuiApp::new`（`nt_tui_app.rs:643`）：`pool.model_ids()` 外，
   另取 `pool.model_entries()`（默认实现由 ids 合成 local 条目 —— 老调用方行为零变）。
   `state.pool_models` 保留（扁平显示兼容），新增 `state.model_entries` 供 picker。
2. picker 状态机合一：`NtPicker` 加 `providers`／`effort_draft` 位（serde default，
   检查点前向兼容），移动语义复用 `ModelPicker` 的 tab／effort 规则
   （rules 纯函数已绿，TUI 只做薄委托 —— 跨域不错位）。

## E4 验收（开码时探针）

1. 无条目 pool ⇒ tabs 不出现（空 providers 退化单列；加假 tab 即红）。
2. effort 草稿确认才落 pinned（草稿期 `pinned()` 不变；提前落即红）。
3. 检查点 roundtrip 含新位（缺键老文件仍读）。
4. `model_ids()` 输出与改前逐字一致（扁平契约冻结）。

## E5 非目标

多后端在线发现（无注册表不做）；effort 语义下沉执行器（只存档位名，不解释）；
`ModelPicker` 本体不动（纯规则已绿，TUI 薄委托）。
