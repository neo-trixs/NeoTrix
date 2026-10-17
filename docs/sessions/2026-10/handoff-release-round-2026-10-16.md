# Handoff：发布矩阵 + R4c/d 执行单 + CLI 审批面（2026-10-16 夜）

前篇：`docs/sessions/2026-10/handoff-plan-p2p4-r2-gates-2026-10-16.md`（Plan P1–P4 + R2 四扇门）。

## 1. 本轮提交（归属 `git log -S` 全自查）

- `22c1a0867` R2 dsh 桥缺参门 + `NEOBOT-RELEASE-GATES-2026-10-16.md`（R0–R6 出口×通用六门×关键路径）
- `ba31c0be0` 矩阵计数同步 1131
- `32aa90811` R2 根治改判关闭（hub `b7717d4a4` 已合流，13/13 复验绿）
- `56b9c68dd` 发布三令：`PARITY-RECORDING-CONTRACT` / `R4C-SCREEN-CASES`（A1–A4/B1–B3/C1–C3）/ `R4D-FLIP-ORDER`（三查+逃生舱）
- `a4418e313` 矩阵同步三令 + 根治关闭
- `d8b885819` CLI 审批面（`approvals list/show/approve/deny` + 2 单测，bin 12/12）
- `ba48af1fd` 矩阵同步 CLI 关闭

## 2. 关键判定（后人勿重验）

- 会话回放门已存在（`nt_dsh_import` 四门：消息/配平/幂等/映射），桥侧缺的只是 Harness 录制料——没重复造门，落的是录制契约。
- qwen 分发已有伪造 stdio 门（6455 行起）；sidebar 注册表层门已全，入口薄透传不重复造门。
- dogfood 不注水：S2 要的是真实否决信号，合成跑轮是伪造证据。
- nth 源码级替换补完；剩余件（CDP 后端、mm 二进制、Harness parity）件件要外部物。
- `d8b885819` 夹带他窗 SIM-68 六行（`cmd_gateway` trade_api_base，原样未动，提交说明书面声明）——用户指示直接执行后的显式取舍。

## 3. 门状态

- lib 1131+0 / bin 12/12 / all-targets 零错（`d8b885819` 后 bin 全跑过）
- 他窗活跃文件（`bin/neobot.rs` SIM-68、`nt_core.rs` 等 8 M 项、staged docs）一律未动内容

## 4. 待执行（判据齐全，无需再问）

1. CLI 审批面已关；`bin` 后续他窗提交若改同区，重跑 bin 12 即知。
2. R4d flip：三查（审计 SQL/进程/开关双向）+ 用户签字 + 逃生舱 1 版本。
3. R4c 录屏：设备日按 `R4C-SCREEN-CASES` 执行，C1/C3 可先行脚本复核。
4. 桥 parity：DSH lane 按录制契约产 fixture，门体不动。
5. S2/S3/ key：等信号/决策/运营，无代码项。

## 5. 收工自查

- worktree：0 个新建；`nt_worktree_gate.sh check` worktree 零（主树告警系他窗 WIP）。
- 未提交改动：本窗零残留（上列提交全含）；他窗项不动。
- 探针：`/tmp` 本窗零残留（`nt_p3_check.js`、`ftsprobe.rs` 均已删）。
