# 后续票据（2026-10-16）：诚实延期项 + 入口条件

> 原则：无消费者不建、无语义不编 UI、触发条件写清。延期≠放弃。

## F1 SafeMode 隔离启动（deferred → R4d）
- 现状：插件坏 manifest 进 rejections 整单不炸（错误隔离已结构覆盖“坏插件不杀启动”）；
  诊断面点名 culprit；恢复=手动移走文件。
- 缺：quarantine 命令（disable/enable）+ CLI 对等口 + 隔离 profile 启动。
- 不建理由：quarantine 无 CLI 对等即违反 S1；隔离 profile 是 R4d boot  concern。
- 触发：首起“插件致启动失败需隔离恢复”的真实事件。

## F2 PolicyMode 全梯度（deferred → 后端票）
- 现状：Enforce/DryRun + human_has_control + extra_deny；消费点仅 2 处
  （`nt_agent.rs:1422` 门 + CLI 显示映射）。
- 四源收敛目标：Manual / AcceptEdits / Plan / Auto / Bypass。
- 不建理由：Plan/Auto 语义需 turn-loop 流程设计（plan 先行确认流不存在）；
  为 UI 配凑后端枚举即“为按钮发明后端”。
- 入口：turn-loop 流程设计先行；UI 五档置灰规则已在 D-UI-04。

## F3 skills 包导入（closed，无数据）
- 双活位 skills/ 为空。R3-FOLLOWUP-SURVEY 为基线；有数据凭格式重开。

## F4 有机遥测 + 计量源（待时间/流量）
- 发射全覆盖已落；生产 0 遥测行 + 109 全未计量轮（echo 无用量即无行）。
- 第一改：流量达 MIN_SAMPLES 且出现可复现模式时开。

## 已关闭（本轮）
- export 含秘密标记 + 警告（`aba1d05be`）；R3 storages/presets survey；
  effort（无消费者）；registry 免责（capability trust 文案位已留，见熔炼跟进项）。
