# Handoff — autopilot Phase 1 落地（2026-10-15 第七窗）

## 提交

`6ca0b4b00`（4 文件，+176/-8）：`--autopilot` 显式声明＋全链路标记落盘。
范围承诺兑现：provenance only，零行为变更，默认与今天逐字一致。

## 链路（bin→smelter→loop→episode→report→打点，逐段可测）

| 段 | 改动 | 测试 |
|---|---|---|
| experience | `Episode.autopilot`＋serde default（旧 json 读出 false） | 旧形状兼容锁 |
| dialogue | `with_autopilot`＋`record_outcome` 透传＋终态回填 | 真假对照（开/关各 drive 一次，一真一假） |
| smelter | `with_autopilot`＋`Report.autopilot`（2 字面量点） | 报告透传（含 idle 轮） |
| bin | flag/usage/透传/启动声明/打点` 自主`后缀 | parse 默认关＋开 |

## 验证

- lib 483/0（3 新点名过）、bin 9/0，均主树实测（当时树绿）。
- 真机 `--autopilot` 跑通：启动声明 ✓、打点` 自主` ✓、
  `crystal.json` episodes 全 True ✓（模型宕机下验证标记链，不依赖模型成功）。
- lock 0 可疑；生产代码零 unwrap/expect；`git log -S` 归属唯一；零残留。

## 未动（有意）

- 默认行为、human 通道、`resolved` 语义、人审批流：全部不动（Phase 2/另单）。
- 他窗 ralph-loop WIP（dialogue 内共存，互不干扰；其 brace 问题出现时本窗
  改走隔离验证，无交叉）。
