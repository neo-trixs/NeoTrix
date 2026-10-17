# scripts/ — 已迁移至 plugins/scripts/

本目录（**根目录 `scripts/`**）已废弃，所有门禁 + 运维脚本已统一融入 `plugins/scripts/`。

## 原因

2026-10-13 起，`plugins/scripts/` 成为门禁脚本的唯一事实源。根目录 `scripts/` 与 `plugins/scripts/` 并存导致：
- 双重维护：同名脚本两套版本，内容易漂移
- 路径漂移：部分引用仍指向 `scripts/` 而非 `plugins/scripts/`
- 门记录失效：`check-*.sh` 门指向旧路径，结构上可能报 PASS 却无法真正失败

## 迁移现状

| 项目 | 状态 |
|------|------|
| `plugins/scripts/` 文件数 | 85 个（涵盖根目录全部 71 个 + 14 个新增） |
| 内容差异 | 39 个同名文件以 `plugins/scripts/` 版本为准（已更新） |
| 所有生产引用 | 已改为 `plugins/scripts/` 路径 |
| CI / Makefile / .cargo / .githooks | 已全部切到 `plugins/scripts/` |

## 禁止事项

⛔ **不要在根目录 `scripts/` 新建或修改任何脚本文件。**  
新脚本必须放在 `plugins/scripts/`，并按 `NEOTRIX-STD-1.0.md` NTS-G09/G13 要求同步更新所有引用。

## 如何调用

所有脚本通过 `plugins/scripts/` 路径调用，例如：

```sh
bash plugins/scripts/check-layer-deps.sh --strict
python3 plugins/scripts/ops/nt_lock_audit.py neotrix-core/src
```

## 历史文件

本目录下的历史脚本文件保留仅供参考，不再作为可执行入口。如需恢复某个历史版本，从 `plugins/scripts/` 对应副本或 git 历史中获取。
