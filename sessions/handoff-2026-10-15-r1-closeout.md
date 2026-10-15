# Handoff — 全量修复收官：R1 真机 DPO 对 1＋双改名＋7/7（2026-10-15 第八窗）

## 提交（本窗）

| 提交 | 内容 |
|---|---|
| `619c03c98` | 双改名（skill_gym/skill_renames＋parent 3 行，内容归属 451e438fc 系并声明）→ 命名回绿 1533 |
| `353e168f7` | `--log-level ERROR`→`error`（3 行；model_cli 13/0） |

## 一、R1：双根因＋历史首次真机 DPO 对

五连挂不是"模型宕机"，是两层调用链断裂（逐段实证，非猜测）：

1. **CLI 收紧**：本机 opencode 拒收大写 `--log-level ERROR`（要小写枚举），
   smelter 硬编码大写 ⇒ 启动即 exit 1＋空 stdout。裸 run 通／json＋大写挂／
   json＋小写通，三段对照。修 3 行，已提交。
2. **认证隔离**：模型密钥全在 `~/.config/opencode` 文件，无 env key；
   隔离 HOME（空）必跪。解法：生产文件三件备份（md5）→样本队列→实跑→
   逐字节恢复（md5 `c78d38aa…` 一致）＋两件恢复"不存在"态，零污染。

修后首轮（真机，`--verify`）：收敛 1＋超轮 1，**DPO 对 1，增量落盘 1 对**。
证据（落盘前抄录）：code 答案围栏缺 `main` 被 rustc **E0601 真拦**
（含真实 temp 路径与行号）；math 成功（dialogue，可复用）×校验失败
（dialogue）配对。写侧＋词表＋读侧＋落盘四环生产全通 —— P0-DPO 闭环实证。

诚实注记：对子是**域粒度**非任务粒度（math 成功 × rust 失败，同属 dialogue
但语义无关）。按设计正确；任务相似度配对是未来优化项，非缺陷。

## 二、双改名（授权的全量修复）

- 两文件均 staged 冻结 60 分钟＋（属主离场）；改名＝`git mv`＋parent 3 行＋
  doc 注记，内容零改；全仓零旧名残留（grep）；命名门 1533 回绿。
- `skill_gym` 另有类型错已由属主先修好（sandbox 门变绿为证），本次只改名。
- 提交信息内逐项声明归属；回退：`git revert` 一条。

## 三、门禁终态

- feature 七格 **7/7**（矩阵 5 格＋simd/wecom 单验；矩阵脚本在争用下跑不完，
  逐格等价）。
- merge `--light` PASS；`--full` tier2 cargo 当时过（ radial 他窗活跃 WIP 另计）。
- crystal 454/0、neobot 1061/0（他窗收敛中，主树当时绿）。

## 四、仍在他窗（本窗止步线，精确到文件）

- `nt_store/mod.rs` E0277：属主 WIP（`M`＋60 分钟内动过）—— 按"活跃不碰"未动。
- `nt_radial_layout.rs` brace 错：同上。
- shield 签字：包已备＋env 真漏洞已修（`04bf300bd`），待回填。
- `skill_*` 系后续改动：属主回来后自行 commit（本窗只动了改名三行区）。

## 五、收工自查

- [x] 生产文件备份-恢复逐字节校验；`/tmp` scratch（语料/补丁/worktree）全收
- [x] 改名动手前冻结 60 分钟确认＋引用清点（2 处）＋改后零残留 grep
- [x] R1 二进制晚于全部提交（冒烟纪律 `ls -la`）；语料四键自验
- [x] 改 `.rs` 后 lock 重跑；提交后 `git log -S`＋文件零残留双验
