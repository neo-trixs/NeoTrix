# 吸收台账 — 推理语料 pilot（OpenR1-Math-220k，2026-10-14）

> E1 首批执行记录。上游：`open-r1/OpenR1-Math-220k`（220k 数学推理，
> DeepSeek-R1 轨迹＋Math Verify/Llama-3.3 双验证）。

## 0. 信号初筛

| 字段 | 值 | 来源 |
|---|---|---|
| 许可 | **Apache-2.0** | hub API `tags`＋`cardData` 双写＋本仓 `curated_pilot` 标注，三源一致（datasets-server `info.license` 为空，以 hub 卡为准，已如实记录分歧） |
| 配置 | default/train（93,733 例） | `.../splits` 实测 |
| 本批 | offset 0 length 3（221KB，落 `/tmp` 未进仓） | `.../rows` 实测（首取 502 抖动，重试即得） |
| 字段 | problem/solution/answer/messages/… | `.../info`＋实测行 |

## 1. 映射（与 `rows_to_memories` 同优先级，prep 脚本只搬运）

prompt←`problem`，completion←`answer`，title 截 120 字，
content=`问：…\n答：…`，url=`hf-dataset://open-r1/OpenR1-Math-220k`，
domain=`hf-reasoning`。落 `/tmp/nt-reasoning-pilot/crawl_reasoning.jsonl`，
四键校验 3/3 通过（`SCHEMA-OK`，本窗实测）。

## 2. 上游覆盖缺口（记给 `nt_hf_bridge` owner，本窗不改——该文件他窗未提交改动中）

`first_str` 的 completion 键表（output/answer/response/completion/label/target）
**没有 `solution`**：本批行恰好有 `answer` 故命中；纯 solution 形态的行会被静默丢弃。
改法（owner 定夺）：键表加 `solution`＋1 单测。判据：改后重跑既有
`test_rows_to_memories_mapping` 不变绿即红线错位。

## 3. 落账

- 署名：队行 url  carries 数据集 id；本台账记许可＋三源对账。
- 生产零污染（scratch 未进 `~/.neotrix`）；消费进 smelter 排 LLM 窗口（E1 表行）。
- 再取：同 `splits`→`rows` 两步，offset 递增；`--file` 式批量见 `nt-crystal-crawl`（F3）。
