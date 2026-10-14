# plugins/ 统一迁移 Runbook（skills + scripts → plugins/，不再区分）

> 状态：BLOCKED（2026-10-13 实测他窗 live 构建中，见 §0）。前置齐后一次跑通。
> 设计依据：PLUGIN-MIGRATION C 段 + 本次 dry-run 证据。用户已下迁移令；
> 本 runbook 是可执行形态，不是再论证。

---

## §0 前置检查（任一失败即停，不硬闯）

```bash
# 1. skills/ plugins/scripts/ 内无他窗 WIP（M/D/?? 必须全是本批或零）
git status --porcelain -- skills/ plugins/scripts/ | head
# 2. 无 cargo 在跑（他窗构建中禁 git mv，锁 +  horiz 竞态）
ps aux | grep -E "cargo (check|build|test)" | grep -v grep | head -3
# 3. 两目录 30 分钟无 mtime
find skills scripts -mmin -30 2>/dev/null | head -3
# 4. 本次 dry-run 重放（必须双 exit 0 且无 fatal）
git mv -n skills plugins/skills >/dev/null 2>&1; echo "skills:$?"
git mv -n scripts plugins/scripts >/dev/null 2>&1; echo "scripts:$?"
```

> 2026-10-13 实测基线：skills/ fatal（91 未暂存删除卡死）；
> plugins/scripts/ 虽通但会搬走 check-layout.sh 他窗 WIP；src-tauri/ 10 分钟有活动。
> ⇒ 当时三条全红，正确处置是 runbook 化等待，不是硬闯。

---

## §1 移动（原子，两条命令）

```bash
mkdir -p plugins
git mv skills plugins/skills
git mv scripts plugins/scripts
# 任一失败 ⇒ 整批回滚（git mv 回去），不留半迁状态
```

## §2 机械改写（按类，每类可独立验证）

| # | 类 | 规则 | 验证 |
|---|---|---|---|
| R1 | Rust 常量 | `WORKSPACE_SKILLS_DIR = "skills"` → `"plugins/skills"`（skill_loader.rs:19，1 处） | `cargo check -p neotrix --lib` |
| R2 | skill_index 61 条 | **零改动**（`file` 全相对，经 `skill_dirs.join()` 解析，A1 红利已验证） | `list_skills` 单测 |
| R3 | 门常量 | `check_plugin_manifest.py`: `SKILL_INDEX`→`plugins/skills/index.json`，`REGISTRY`→`plugins/scripts/plugin-registry.tsv`；`nt_plugins.py` 同理；`grep -rn '"skills/\|"plugins/scripts/' plugins/scripts/ops/*.py` 扫尾 | `--selftest` |
| R4 | registry 两表 | `plugin-registry.tsv` source/loader/gate 列 + `gate-registry.tsv` gate/probe 列：`plugins/scripts/`→`plugins/scripts/`，`skills/`→`plugins/skills/`（sed 全表，tab 安全） | `--list` 行数不变（27/28） |
| R5 | CI/Makefile/shell | `plugins/scripts/`→`plugins/scripts/`（含 SKILL.md 用法串、注释例命令同步改，避免文档过期） | `check-ci-refs` + 被改门自跑 |
| R6 | 门发现与计数 | `check-gate-satisfiable.sh` 发现 glob；C5 COUNT_SPECS globs；manifest `gate_count`；`check-layout.sh` ALLOW：删 `scripts|` 加 `plugins|` | 元门 `--only` 全过 |
| R7 | .gitignore/hooks/docs | `plugins/scripts/`→`plugins/scripts/` 路径规则；DOCUMENTATION-MAP 表项 | `check-layout.sh` 全过 |

⛔ 禁止裸 `sed s|plugins/scripts/|plugins/scripts/|g` 全仓跑：历史注释/交接正文里的
`plugins/scripts/` 是考古记录，改了等于篡改证据。只改**可执行面**（R1–R7），文档历史不动。

## §3 验证（全绿才提交）

```bash
python3 plugins/scripts/ops/check_plugin_manifest.py --strict   # C1–C6
python3 plugins/scripts/ops/check_plugin_manifest.py --selftest # 5 类
bash plugins/scripts/check-gate-satisfiable.sh --only check-plugin-manifest --allow-dirty
bash plugins/scripts/check-skill-gate.sh && bash plugins/scripts/check-capability-manifests.sh
cargo check -p neotrix --lib
```

## §4 提交（--only + DELETION-INTENT 不需要）

纯 rename 显示为 R，无 D ⇒ 不需要 DELETION-INTENT。但 pre-commit naming 门
会对 100+ 改名 .rs 跑——改名非新增，按门"既有债放行"语义应过；若红则逐条看，
禁 --no-verify。

## §5 概念统一（不区分 skill/scripts）收尾

- `plugin-manifest.toml` 头注：`skills/`+`plugins/scripts/` → `plugins/skills/`+`plugins/scripts/`，
  kind（skill/tool/gate）是唯一区分维，目录只是存放位置。
- `PLUGIN-ARCHITECTURE §1` 五族表 source 列同步新路径。
- 对外口径：`plugins/` 下一切皆 PluginRecord；`nt plugins list` 是统一入口。
