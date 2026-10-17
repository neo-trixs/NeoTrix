# Handoff — DPO 质量计数器（2026-10-16）

## 提交

`03ac00660`（3 文件：dialogue/smelter/bin，+77/-9）：`distill_ranked` 同构源＋
`dpo_same_goal/dpo_fallback` 计数＋bin `同任N` 后缀＋quality 测试。

注：train_export 的 prompt 键工作已在上轮 `b401d436f` 落地，本轮未动（经
`git diff` 确认零残留，避免重复提交）。

## 验证

- 主树 lib **512/0**、bin 9+4（当时树绿）。
- 变异：计数恒零 ⇒ `quality_counters` 对号红、另 20 绿；恢复即绿。
- 去重语义澄清：去重键含同任务标记 —— 同三元组异 prompt 是两条不同训练行，
  旧逻辑静默丢一条是数据丢失（注记在函数文档）。
- lock 0 可疑；生产零 unwrap；提交后验提交内＋零残留。

## 本轮教训（取证纪律补丁）

- 同一文件被他窗 `golden-fixture` 重写后，"我的改动在不在"必须用
  `git show <提交>:文件 | grep` 逐符号确认 —— 工作树有 ≠ 提交里有（L1 再犯一次）。
- 结构错位插入（测试块切进旧测试尾部）编译器只报"括号不匹配" —— 修测试结构
  时先 `grep fn test` 列函数表，确认块边界再下刀。
