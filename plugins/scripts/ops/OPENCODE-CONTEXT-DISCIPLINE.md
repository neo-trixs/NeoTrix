# opencode 上下文纪律配置单（2026-10-19）

> 依据：本机 opencode 会话库实测（`python3 plugins/scripts/ops/nt_llm_census.py`）——
> **665 会话 / 26.76B tokens / 96.8% 为 cache_read**；单次调用平均携带 **250.7K**
> 上下文（最大 1,016K，贴 1M 上限跑）；**80% 体积发生在 >200K 上下文的调用里**；
> 最大单会话 8,029 次调用 × 均 357K = 2.86B（仅压缩过 13 次）。
> 与「必要性过滤 + 出口最优」方案评测配套；方案背景见
> `docs/sessions/2026-10/handoff-llm-usage-stream-2026-10-19.md`。

## 0. 为什么「默认自动压缩」没管住（机制）

opencode V2 的自动压缩**默认开启**（`compaction.auto: true`，见
<https://opencode.ai/v2/docs/compaction/>），但触发点是 **near the model's
context limit**（`buffer` 默认 = 上限的 10%）。

免费档大模型上限 1M ⇒ 触发点约 **900K** —— 会话可以理直气壮地长到
250K~900K，这正是实测形态（均值 250.7K、最大 1016K）。**把触发点拉回
~150K 是配置层面能拿到的最大一笔收益。**

## 1. 推荐配置（按模型面二选一）

### A. 主力是 1M 免费模型（当前现状）—— 项目级配置

写进 neotrix 项目的 `.opencode/opencode.jsonc`（或 `opencode.jsonc`）：

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "compaction": {
    "auto": true,
    "keep": { "tokens": 24000 },
    "buffer": 850000
  }
}
```

- `buffer: 850000` = 「距上限还剩 850K 就开始压缩」⇒ 1M 模型在 ~150K 触发。
- `keep.tokens: 24000` = 摘要之外保留的近期对话（默认 15K，开发场景略大）。
- 生效范围：该目录（含子目录）下的新会话；想全局改则写 `~/.config/opencode/opencode.jsonc`。

⚠️ **不要带着这个 buffer 去跑小上下文模型**：本地 llamacpp 上限 131072，
850K 的 buffer 超出上限（行为未定义）。同目录混用本地模型时——
要么把该目录固定为免费大模型（方案 A），要么改用方案 B。

### B. 混用本地 128K + 云模型 —— 不用 buffer，用纪律

- 本地模型（131072）**默认配置本来就够**：默认 buffer=10% ⇒ ~118K 触发，无需改。
- 手动压缩兜底（对 8000 轮巨会话这类场景尤其有效）：

```sh
opencode api post /api/session/<ses_id>/compact --data '{}'
```

  重复请求会合并；`--data '{"id":"msg_compact_once"}'` 可做幂等重试；
  顶部的 `session.compaction.*` 事件确认完成（响应只代表受理）。

### C. 会话纪律（与模型无关、最高杠杆）

1. **一任务一会话**：新任务新开，别在旧会话上叠。
2. **长任务分段**：>300 次调用、或上下文明显过 100K 时，主动 compact，
   或开新会话把目标/现状压缩成首条再继续。
3. 巨会话反例（实测）：单会话 8,029 次调用 = 2.86B tokens。
   同样工作量拆 10 段，每段上下文从 357K 均值降到 <100K，总量可降 5~10 倍。
4. 压缩是**有损**的：细节敏感（重构收尾/精密对齐）阶段提高 `keep.tokens`，
   或收尾前手动 compact 一次「最新的」。

## 2. 测量（改动前后各跑一次）

```sh
python3 plugins/scripts/ops/nt_llm_census.py            # 全库普查
python3 plugins/scripts/ops/nt_llm_census.py --json     # 机器比对
```

盯三个数：

| 指标 | 现状 | 目标 |
|---|---|---|
| per-call cache_read 均值 | 250.7K | <150K |
| >200K 调用体积占比 | 80% | <50% |
| top 会话 calls | 8,029 | <1000 |

## 3. 不适用 / 注意

- **固定指令/工具 schema 占满窗口时压缩无效**（官方文档明说：
  `128k = 120k 固定指令+工具 schema + 8k 对话` 这类场景压缩救不了）——
  属克制 AGENTS.md / 系统提示体积的活。
- `native` 类型压缩（如 OpenAI Responses 的加密 checkpoint）免费池基本不支持，别配。
- 本配置单只动 opencode 客户端；NeoTrix 侧的出口治理（proxy 接线 /
  必要性闸门 / 引擎分档）是另一条线，见同窗口交接文档。
