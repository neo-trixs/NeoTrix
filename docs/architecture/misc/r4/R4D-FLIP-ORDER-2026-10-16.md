# R4d 翻转令（执行单，2026-10-16；flip day 按单执行）

> 入口（全部满足才翻）：R4c 录屏门全绿 + 本令三查全过 + 用户签字。
> 回滚：`NEOBOT_UI=dsh` 切回即回（逃生舱 = DSH 前端保留 1 个版本，R5 后删）。

## 查一：零 Harness 请求（审计为证）

```sql
-- 窗口：最近 7 天（或自 R4c 录屏日起）。三表齐零才算过。
-- ① 审计：经 Harness 的工具零派发（audit.tool 即 ToolName::as_str 原文）。
SELECT COUNT(*) FROM audit
 WHERE tool IN ('dsh_file_read','dsh_file_write','invoke_capability')
   AND at > '<YYYY-MM-DDTHH:MM:SS+08:00>';
-- 期望：0（非零 ⇒ 列出明细定位哪一轮，修完重跑窗口，不翻转）。

-- ② 账本：plugin-invoke 经 Harness 的行零新增（线 A 代理到晶体不算 Harness，
-- 但翻转前须逐行确认 actor/purpose，无糊涂账）。
SELECT COUNT(*) FROM ledger
 WHERE purpose='plugin-invoke' AND at > '<同上>';
-- 期望：0；非零逐行审（测试探针行不算 —— 探针禁进生产库，先查 at/actor 排除）。
```

## 查二：无 Harness 进程（OS 为证，连续 1 个版本）

```bash
ps aux | grep -i harness | grep -v grep
# 期望：空。R5 出口是“连续 1 个版本”—— 本查在 flip day 做首次，
# R5 关闭时复做（两次为空才算数，一次是运气）。
```

## 查三：开关双向实测（G-ROLLBACK，flip 前做，不翻转后补）

```bash
NEOBOT_UI=nth <冒烟：发一轮 + 读审批队列>   # 开不断流
NEOBOT_UI=dsh <同上>                        # 关不断流
NEOBOT_UI=nth <同上>                        # 再开不断流
# 三次全通才签字；任一断流 ⇒ 修完重走三遍（开关未经实测的翻转等于烧桥）。
```

## 翻转动作（签字后，三步）

1. 默认 UI 切 nth（`NEOBOT_UI` 缺省值改 `nth`；`dsh` 显式可回）。
2. 审计记一行（purpose=`flip`，detail=`r4d flip <date> by <who>`）—— 翻转本身是事件，进账。
3. 发版注记：逃生舱版本 pin（DSH 前端 commit + Harness profile），R5 后删。

## 不在本令

- 体积/启动回归（R6 出口，另令）；密钥重确认（R3 §6.2，迁移时已做的不重做）。
