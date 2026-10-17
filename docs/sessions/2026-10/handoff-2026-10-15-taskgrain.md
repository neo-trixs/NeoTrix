# Handoff — 任务粒度 DPO＋空心计数＋verdict（2026-10-15 第九窗）

## 用户问题与 verdict

> 哪些对进化无用？有用都想办法实现。

| # | 事项 | verdict | 处置 |
|---|---|---|---|
| 1 | shield 签字 | **机制说明**：owner 书面二选一（包内已备栏），不可自签（分权即意义）。默认关 ⇒ 现已非阻塞，无需等人 | 包维持最新（env 修已同步） |
| 2 | nt_store 等人 | 中性，他人收敛中（neobot 1061/0 实测） | 不碰 |
| 3 | DPO 任务粒度 | **有用，改为 goal-linkage 实现**（`e9138172d`） | 见下 |
| 4 | naming 1533 | **无用，不做**：清债＝大 churn 零行为价值；棘轮（已有）才是进化资产 | 永久封存此念 |
| 5 | resolved 空文语义 | 行为修复需 owner；**观测先行**（空心计数，本窗落地） | 见下 |
| 6 | CI 快 job | 已被 pre-push 加法替代，提案 dormant | 关闭 |

## 提交

`e9138172d`（5 文件，+156/-12）：Lesson.goal＋回填＋同任务优先排序＋
export 同序＋空心计数＋bin 后缀。lib **509/0**（5 新点名过）、bin 9+4、
三变异各红其一恢复即绿、lock 0 可疑、生产零 unwrap。

## 关键设计（省后人时间）

- 不改 `record_failure` 签名（调用方爆炸面）—— 字段＋serde default＋按 id 回填，
  与 autopilot 标记同 pattern。
- `distill` 旧数据排序不变（无 goal 全 false ⇒ 退化为旧序）—— 旧测试零改动即过。
- 空心计数只观测不改语义；`resolved` 真修需 owner，计数让虚胖可见即是止血。

## 收工自查

- [x] 变异探针主树短暂驻留后立即恢复并 grep 零残留（MUTATION-A/B/C 三段式）
- [x] 提交后验提交内（`git log -S` 双符号＋零残留），非只验工作树
- [x] 他窗活跃文件（radial/tool_runner/tui）零触碰；红时走隔离 worktree
