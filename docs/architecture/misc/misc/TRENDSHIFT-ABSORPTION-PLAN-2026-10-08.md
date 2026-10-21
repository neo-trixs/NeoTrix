# Trendshift 榜单吸收 + code map 网络迭代实施方案（2026-10-08）

> 源：`https://trendshift.io/`（Daily 榜，2026-10-08 抓取时 25 条）。
> 范式沿用 NTS-B10：裸 URL 列表 → 信号初筛 → 零克隆取证 → 熔炼成束 → 化为已有 → 落账。
> 与前两批（`ABSORPTION-BATCH-2026-10-08-NEOBOT-34.md`、`ABSORPTION-BATCH-18-MEMORY-2026-10-07.md`）去重计数。

---

## 0. 三源交叉结果：已入库 / 今日新见 / 噪声

| 判定 | 源 | 依据 |
|---|---|---|
| ✅ **已入库，跳过** | `morluto/rea`（#2）、`yetone/magpie`（#15）、`alchaincyf/huashu-art-motion`（#18） | 10-08 / 10-07 批次均已吸收入 KB |
| 🟢 **本轮可吸收（高信号）** | `docker/docker-agent`（#14）、`farion1231/cc-switch`（#11）、`mattpocock/skills`（#25）、`openai/math`（#3） | 与 neobot/架构直接相关，见 §1 |
| 🟡 **设计级吸收（仅取设计形状）** | `storytold/*`（photocraft#1/artcraft#5/pdfcraft#9/lightcraft#12/filmcraft#16/vectorcraft#24，6 条同族）、`shader-effects-inc/shaders`（#6）、`robbietilton/Compositor`（#7）、`threerocks/hand-drawn-styles`（#22）、`eternity4719/HowToLiveBetter`（#8） | 本地优先创作工具族；映射 NT-MEMORY/transform 或 NT-WORLD |
| ⚪ **噪声/低相关（不吸收）** | `boykopovar/AnyPS5`、`shihabal3amri/DiPlay`、`NotProtonNot/NotProton`、`metasequoiaime/msime-windows`、`nullmoth/nvidia-macos-driver`、`vbskycn/iptv`、`yi1108/printfilm`、`DuarteSantos8/openGym` | 与能力缺口无关；记 intake 即可 |
| ⭐ **live mentions 观察** | `GetBusbar/busbar`（赞助）、`kenkawakenkenke/power-struggle`、`paradigma-inc/limite-violetto`、`zxishere/wloc` | 赞助/新现，不入正式批次 |

---

## 1. 🟢 高信号四源的吸收落点（预判定，执行时复核）

| 源 | stars | 机制 | NeoTrix 落点 | 现状代码锚点 |
|---|---|---|---|---|
| `docker/docker-agent`（#14） | ~2.3k | AI Agent Builder+Runtime（MCP） | NT-ACT/orchestrate ↔ 已有 `l6_meta` agent loop | 强化（runtime 契约对照） |
| `farion1231/cc-switch`（#11） | ~3.7k | 跨平台多 agent 桌面助手（Claude Code/Codex/OpenCode 统一切换） | neobot 桌面发布方案（C2）子项 | 强化（C2 规格补充） |
| `mattpocock/skills`（#25） | ~49.8k | Skills for Real Engineers（.agents 目录直出） | `skills/` 生态兼容（我们已有 SKILLS 支持） | 强化（open-steps 同族） |
| `openai/math`（#3） | ~1.1k | OpenAI 数学 eval | `nt_agent_eval`（B1 刚落地）的用例来源 | 强化（B1 填充用例） |

---

## 2. 执行五段（本方案即第 0 段的实现计划）

| 段 | 动作 | 产物 | 验证 |
|---|---|---|---|
| 0 信号初筛 | 复核 §0 表（raw 许可 + API stars） | 修订 §0 | 每行可追溯 |
| 1 零克隆取源 | 对 🟢+🟡 各源 raw README 抓词群 | 抓词底稿（**已清理，未落仓**）→ 对应批次记录见 `docs/architecture/absorption/` | 0 BLOCKED |
| 2 熔炼成束 | 复用 `context_bundle()` 原语 | 单上下文工件 | — |
| 3 化为已有 | 落既有模块；零新建平行模块 | 四字段矩阵 | 与 34 源批次同构 |
| 4 落账 | KB `absorb-node` 入库 + 本方案升级为批次入库件 | `ABSORPTION-BATCH-TRENDSHIFT-2026-10-08.md` | SQL 对账 |

---

## 3. 全域 code map 网络迭代（实施序列）

前置闸（任一失败停工）：

```sh
sh plugins/scripts/ops/nt_mem_gate.sh; echo $?                 # 非 0 禁
python3 plugins/scripts/ops/nt_lock_audit.py neotrix-core/src  # 0 条才继续
```

| 步 | 命令 | 说明 |
|---|---|---|
| 1 | `python3 plugins/scripts/ops/nt_mapgen.py` | 重建 `.project-map/codemap.json`（15MB 全域索引） |
| 2 | `python3 plugins/scripts/ops/nt_topology.py` | 重写 `docs/architecture/misc/misc/CODE-TOPOLOGY.md`（四维拓扑） |
| 3 | `python3 plugins/scripts/ops/nt_map_reconcile.py` | 断言核对（35 条不得 violated） |
| 4 | `bash plugins/scripts/ops/nt-registry-determinism.sh` | 能力注册 5 进程逐字节一致 |
| 5 | `bash plugins/scripts/check-feature-gates.sh --quick` | feature 门控 |
| 6 | `bash plugins/scripts/check-layer-deps.sh --strict` | 层依赖（13 known 基线） |
| 7 | 边表重抽取（仅在源码改动时） | `python3 plugins/scripts/ops/nt_calledges.py --crate <dir>`（~30min，低频） |

⛔ 本轮（2026-10-08）只做 1–6：本批次零源码改动（仅 KB/文档），边表 mtime 仍新 ⇒ 跳过 7。

---

## 4. 本批次与前两批的差异（范式红线）

1. **去重先行**：3 源已被前两批入库 ⇒ 不重复计「新增」。
2. **赞助位 ≠ 信号**：trendshift 首页 featured/赞助（Kane CLI/Bifrost/Busbar）不进入批次；只有正文榜单行进入。
3. **同族合并**：`storytold/*` 6 条记为 1 族（本地优先创作工具），只判定一次映射。
4. **榜单即信号，不是结论**：#1 photocraft 高热不代表可熔炼 ⇒ 判定仍过 raw 许可 + README 取证，不靠排名。

---

## 5. 预计投入与产出

| 项 | 量 |
|---|---|
| 取证量 | 🟢 4 源 + 🟡 8 源（storytold 族算 1）= 12 行原始证据 |
| 强化预期 | 3–5 条（docker-agent / cc-switch / skills / openai-math / storytold 族） |
| 新增预期 | 0–1 条（大概率 0，与 34 源批次 22:2:10 同型） |
| 批次入库件 | 1 篇（新文件，沿用 §2 五段） |
| code map 刷新 | 1–6 步全绿 |
