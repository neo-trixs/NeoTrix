# skills/ — 已迁移至 plugins/skills/

本目录（**根目录 `skills/`**）已废弃，所有技能定义与实现已统一融入 `plugins/skills/`。

## 原因

2026-10-13 起，`plugins/skills/` 成为技能架构的唯一事实源。根目录 `skills/` 与 `plugins/skills/` 并存导致：
- 双重维护：同名技能两套目录，内容易漂移
- 技能索引分裂：`skills/index.json` 与 `plugins/skills/index.json` 可能不一致
- 发现能力失效：Agent 通过 skill 系统自动发现时可能读到旧目录

## 迁移现状

| 项目 | 状态 |
|------|------|
| `plugins/skills/` 子目录 | 涵盖根目录全部子目录 + 新增 `shield/` |
| 顶层文件 | `SKILL.md` / `SKILL-SPEC.md` / `index.json` / `easel-domain-mapping.md` 均已同步 |
| 所有生产引用 | 已改为 `plugins/skills/` 路径 |
| CI / Makefile / .githooks | 已全部切到 `plugins/skills/` |

## 禁止事项

⛔ **不要在根目录 `skills/` 新建或修改任何技能目录/文件。**  
新技能必须放在 `plugins/skills/<name>/`，并遵循 `SKILL-SPEC.md` 契约（`SKILL-SPEC.md` + `scripts/` + `tests/`）。

## 如何发现

所有技能通过 `plugins/skills/` 路径发现，例如：

```sh
find plugins/skills -name SKILL.md
```

## 历史文件

本目录下的历史技能目录保留仅供参考，不再作为可加载入口。如需恢复某个历史版本，从 `plugins/skills/` 对应副本或 git 历史中获取。
