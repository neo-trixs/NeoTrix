# ABSORPTION-MEGA-SQUEEZE-2026-10-16 — 八源特性榨干＋架构融入

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。承接 `ABSORPTION-BATCH-MEGA-DELTA`。
> 深取证（原始代码级）：`disktree/.../removal.rs` 全文（raw）、`skill-scan/` 树＋README 全文、
> T3MP3ST `package.json` 全文、`cargo check -p neotrix --lib` 0 错误（车道确认）。
> 未深取（如实记）：`anthropics/skills` 的 `spec/` 路径 404（`spec/SKILL.md` 不存在），
> 规范层仍为 README 级（frontmatter 两字段＋template），不硬写代码级断言。
> 以下为己方表述。

## §0 榨干总表（机制 → NeoTrix 节点 → 判定）

### disktree（Rust，MIT，removal.rs 全文）

| 机制（出处行意） | NeoTrix 节点 | 判定 |
|---|---|---|
| `Plan{targets/covered/blocked+reason}` 带理由拒绝清单＋嵌套覆盖报告 | `nt_worktree_gate.sh prune`（已有 ⏭＋理由，`cmd_prune:194-204`） | 强确认 · 零动作（我方已有） |
| 执行前重验（worker 上凭 fresh 状态再判一次＋cancel） | 同上（scan 第 181 行判脏 → 第 208 行删，中间 TOCTOU 他窗可写入） | **新增缺口 → 本轮已补**（见 §1） |
| 跨卷字节归因（reclaim/foreign/unattributed，“立不住的投影不如小投影”） | prune（只删 worktree，无字节投影面） | 不做（无投影面，硬加即注水） |
| Trash-first＋永久删除必问＋永不经 shell（`--` 隔离文件名） | prune 双闸＋patch 兜底＋`--force` 才执行 | 确认 · 方法论同构 |
| `guard_key` 归一化（大小写/链接多拼写折叠）＋Win32 误读名拒绝 | 同名≠同一符号纪律（RUST-STANDARDS §17） | 确认 · 方法论 |
| O_NOFOLLOW fd 逐层开＋挂载边界停删 | prune 双闸（脏检查＋分支含有性） | 确认 · 方向一致 |

### AIG skill-scan（Apache-2.0，tree＋README 全文）

| 机制 | NeoTrix 节点 | 判定 |
|---|---|---|
| 三档 verdict（malicious/suspicious/normal）＋可疑才复审（fast path） | `check-skill-gate.sh`（此前只有 FAIL/advisory 二值，无分级） | **新增缺口 → 本轮已补**（error/warning/note，见 §1） |
| SARIF 2.1.0 输出（CI 可消费） | 同上（此前纯人类文本） | **新增缺口 → 本轮已补**（`--sarif`，见 §1） |
| score 扣分表（Critical-100/High-40/Medium-25/Low-10，floor 0） | 同上（此前无单一健康数） | **新增 → 本轮已补**（error-40/warning-25/note-10，CI 阈值待定记 intake） |
| pre-scan（charset 异常/`.pyc`/依赖缓存标记） | 同上（无预扫层） | intake（等门误报样本，先不加面） |
| XML-schema 工具注册表＋prompt 模板打包 | `plugins/skills/` 结构 | 确认 · 零动作 |
| API key 只走 env 永不硬编码 | 既有 credential 门 | 强确认 · 零动作 |

### T3MP3ST（AGPL 只取设计，package.json 全文）

| 机制 | NeoTrix 节点 | 判定 |
|---|---|---|
| every-script `--self-test`（lessons/decompose/swarm/cli-hunt 皆有） | 新门 `--selftest` 纪律＋本轮 skill-gate 自证 | 强确认 · 本轮即用（第二独立源） |
| `test:no-fitting/no-self-fitting/no-phantom-tools` 反过拟合门 | R-GRAN＋导出≠调用＋注水禁令 | 强确认 · 零动作 |
| `update --dry-run` 默认安全＋protected-paths 清单＋备份恢复 | git-safe-reset＋门干跑纪律＋prune patch 兜底 | 强确认 · 零动作 |
| `doctor`＋`test:gate`＋release 长链 | nt_doctor＋门矩阵 | 确认 · 方法论 |
| lessons.mjs 经验循环 | experience-tree 五阶段吸收 | 确认 · 同构 |

### 其余五源（README 级， Chocolate 另有 BATCH 档互证的不重复记）

| 机制 | NeoTrix 节点 | 判定 |
|---|---|---|
| deer-flow prompt overlays（免改模板扩展提示） | PersonaConfig / prompt 守卫 | intake（等提示覆写真实用例） |
| deer-flow scheduled tasks＋provisioner | daemon tick＋KB DESIGN 预留触发 | intake（KB 触发入口已预留，见 KB DESIGN §2C） |
| nanobrowser Ask/Auto＋站点 Allow/Ask/Block | gated/signoff＋nt_policy | 确认 · intake（站点级规则等 DSH 壳） |
| aider repo map | nt_locate＋.project-map | 强确认 · 零动作；另：`make project-map` 断链（map-project.sh 缺失）记 P1 修（见 §2） |
| khoj（AGPL） | 记忆簇 | 互证 · 零动作 |

## §1 本轮落地（两处，皆已验证）

### 1a. skill-gate：三档 verdict＋SARIF＋score＋`--selftest`（`plugins/scripts/check-skill-gate.sh`）

- error（High,-40）：描述/触发器/字段缺失＋文件缺失＋死链；warning（Medium,-25）：三段式不全；
  note（Low,-10）：license/frontmatter 缺失。`--sarif` 输 SARIF 2.1.0（rules＋results＋score）。
- `--selftest`：合成脏/净双夹具（脏：空描述＋ ghost 文件＋死链；净：全合法），11 断言。
- 验证（实跑）：默认输出与基线 `diff` **逐字节一致**（exit 0）；`--selftest` 11/11 PASS；
  `--sarif` 经 `json.load` 合法（实 index：108 results，score 0——54 warnings＋54 notes 的诚实算术，
  非门变严）；`bash -n` 过。自证过程抓到一次真问题：脏净夹具同 tempdir 被门整树死链扫描
  交叉污染 → 夹具隔离修后全绿（取证：门是 skills_root 整树扫描，语义正确，错的是夹具）。

### 1b. worktree prune：执行前重验（`nt_worktree_gate.sh cmd_prune`）

- scan 时干净的 worktree，在 `remove --force` 前重跑 `status --porcelain`；新脏即跳过
  （本轮未走 patch 兜底，不可删）；脏→已兜底的保持原流程。方向 fail-safe：只多跳过、永不多删。
- 验证：`bash -n` 过；`check` 模式 exit 0。破坏性路径在共享树无法安全实测（建 worktree
  即改共享状态），如实记录未覆盖，待有隔离台时补 `--selftest` 式合成夹具。

## §2 核心建议（按优先级）

- **P0（本轮已做）**：1a＋1b。门自证从此有第三个独立源（T3MP3ST）背书；skill 门首次机读化。
- **P1（下窗，5 项内）**：
  1. ✅ 已执行（本轮）：修 `make project-map` 断链——改调 `nt_mapgen.py`，`make` exit 0，
     `codemap.json` 时间戳新鲜。`structure/modules/functions` 三 txt 仍缺，
     view 系目标保持 fallback，txt 重建另立 intake。
  2. ✅ 已关闭（owner 拍板 2026-10-16）：保持 advisory，不接 CI。
     score 无消费者状态维持（R-P79）；阈值缺 owner 背书前任何接线都是误伤门。
     将来重议条件：warnings 清零 trend 出现或 owner 改判。
  3. ✅ 已执行（本轮）：prune 重验活体测试——自建 throwaway worktree（detached，干净，
     快照确认无他窗 worktree），`prune --force` 走完全路径删除之，`worktree list` 归零，
     exit 0。竞态分支（scan 净→执行脏）因不可确定性触发，未覆盖——方向 fail-safe，
     代码已复核，如实记录。
  4. pre-scan 层（charset/`.pyc`）等 skill 门首个误报样本再议，不预建。
  5. prompt overlays／站点级规则／daemon scheduled 触发：各等首个真实用例，intake 不过期。
- **P2（路线图）**：跨卷字节归因（无投影面不做）；MCP 贸易面（等网关落地）；doc 技能 source-available
  部分永不逐字取。

## §3 明确不做的事

- 不克隆八源中任何一个；不引 Python/BERT/Go 运行时（R-P48）。
- AGPL 两源（T3MP3ST/khoj）只取设计，零代码对应。
- `anthropics/skills` 的 `spec/` 未取到（404），不编造代码级映射。
- 不为 score 造 CI 消费者；不为 pre-scan 造误报样本（2026-10-09 教训）。
