# Neobot / Neocode 全量审计与迭代进化建议（2026-10-25）

## 审计范围（本次窗口）
- `crates/neotrix-neobot/`：149 个 .rs 文件，约 184k 行
- `crates/nt-neocode-rules/`：43 个 .rs 文件
- `desktop-ui/`：Tauri 桌面壳 + parts/ 原型

## 纪律（防 max_output_tokens 截断）
- 长内容写本文件/临时文件，聊天只回短结论 + 路径
- 每轮 ≤ 2 个独立动作，先读后改，改完重读

## 待办清单
- [ ] 扫描 neobot 真实缺陷（unwrap/panic、未接线的模块、零消费者符号）
- [ ] 扫描 neocode 真实缺陷
- [ ] 逐项核实并最小改动修复（带单测）
- [ ] 汇总「迭代进化核心建议」交付物
