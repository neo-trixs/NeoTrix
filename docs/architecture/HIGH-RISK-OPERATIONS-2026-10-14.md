# 高危操作清单（B7, 2026-10-14）

> 来源：`nt_approval.rs` 的 `infer_foreclosures()` match 分支。
> 本文件由代码直接生成，不手写（避免漂移）。

## ShellCommand 高危模式

| 命令模式 | 后果 |
|---|---|
| `rm -rf` / `rm -fr` / `rmdir` | 目标路径数据不可恢复 |
| `git push --force` / `git push -f` | 远端历史被覆盖，协作者本地分叉失效 |
| `drop table` / `drop database` / `truncate table` | 数据库结构/数据即刻丢失 |
| `dd of=/dev/` / `dd oflag` / `mkfs` | 目标块设备全盘覆写 |
| `chmod -r 777` / `chmod 777 /` | 权限边界永久放开，审计链失效 |
| `systemctl stop` / `service stop` / `reboot` / `shutdown` / `pkill` / `killall` | 运行中服务/进程即时中断 |

## GitOperation 高危模式

| 描述模式 | 后果 |
|---|---|
| `--force` / `push -f` | 远端历史被覆盖，协作者本地分叉失效 |
| `reset --hard` / `checkout -- .` / `clean -fd` | 未提交工作区改动不可恢复 |

## 审批门判据

- `ApprovalMode::Suggest`：所有操作需审批
- `ApprovalMode::AutoEdit`：文件类免审批，ShellCommand/GitOperation/Other 需审批
- `ApprovalMode::FullAuto`：无审批

## 沙箱对照（T1/B3）

- 高危操作在 `sandbox=disabled` 下不应额外拦截（沙箱不重复审批）
- 沙箱开启时必须被沙箱拦截
- 测试：`test_b3_high_risk_operations_have_sandbox_judgement`
