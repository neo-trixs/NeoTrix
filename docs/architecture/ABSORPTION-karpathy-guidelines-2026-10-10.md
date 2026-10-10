# 吸收批次：Karpathy 四原则（`multica-ai/andrej-karpathy-skills`）— 2026-10-10

> 五段式：信号初筛 → 零克隆取源 → 熔炼成束 → **化为已有** → 落账。
> 本批结论：**4 条中 3 条本仓早已覆盖，1 条为真缺口 ⇒ 已补进生产规则**。

## 1. 来源核实（B10.4：记录真伪是唯一硬停）

| 项 | 核实结果 | 路径 |
|---|---|---|
| 仓库可达 | ✅ 200 | `github.com/multica-ai/andrej-karpathy-skills` |
| README 可达 | ✅ 200 | `raw.githubusercontent.com/.../main/README.md` |
| **LICENSE 文件** | ⚠️ **404**（`LICENSE`/`LICENSE.md`/`LICENSE.txt`/`COPYING`/`license` 全试） | — |
| README 内 License 段 | 声明 **MIT** | README 末节 |
| 上游真身 | `forrestchang/andrej-karpathy-skills` → **301 重定向**（仓库已转移） | README 的安装指令仍指向 `forrestchang` |

**⛔ 许可状态如实记录**：作者在 README 声明 MIT，但**仓库内无 LICENSE 文件**。
两者不一致。吸收的是**规则思想**（非代码拷贝），本仓未复制其源码/文本，
仅在 `RUST-STANDARDS.md §17.12` 写了自己的表述并注明出处 ⇒ 许可风险低，
但「README 声明 MIT」≠「已按 MIT 授权」，若后续要复制原文须先补齐授权确认。

**署名链**：Andrej Karpathy（观察/观点）→ `forrestchang`（原 CLAUDE.md 作者）
→ `multica-ai`（现仓库，疑为转移后的镜像）。

## 2. 内容熔炼（四原则）

单个 `CLAUDE.md`，四原则：Think Before Coding / Simplicity First /
Surgical Changes / Goal-Driven Execution。**是提示词与工程规约，不是可复用代码。**

## 3. ⭐ 化为已有：逐条比对本仓真实规则（非凭印象）

| 原则 | 本仓对应 | 判定 |
|---|---|---|
| **Simplicity First**（最小实现、无投机抽象、200 行能写 50 就重写） | `UNIFICATION-METHOD §3` **重量律**（机制计数不增）+ **第四律**（无消费者不建）+ AGENTS.md「错合 ≫ 漏合」 | ✅ **早已覆盖，且更严** |
| **Surgical Changes**（只碰必须碰的、不顺手改邻接代码、匹配既有风格、无关死代码只提不删） | AGENTS.md §3「**无定点不改**」「最小改动」；§6.2「**勿当死代码删**」（`nt_jev`/`nt_crystal_core` 活路径教训） | ✅ **早已覆盖** |
| **Goal-Driven Execution**（祈使句转可验证目标、逐步给验收判据） | 本仓全量门 + 测试纪律 + 收工自查清单 | ✅ **早已覆盖** |
| **Think Before Coding** | R-SCAN-1（先读现场证实/证伪再动代码）、R-SCAN-1b（grep 只找候选行，不下结论）覆盖了「别假设」的一半 | ⚠️ **一半缺口**：本仓**无**「请求有多种解释时并列问、别静默选一种」的规则 |

⇒ **唯一真缺口**已立为 `RUST-STANDARDS.md §17.12` 的 **R-AMB-1 / R-AMB-2**，
并带实证（本窗「你提交吧」若静默解释即会提交他窗 88 个脏文件；
handoff §5 误认他窗产物若照做即据为已有）。

## 4. 落账产物

| 文件 | 动作 |
|---|---|
| `RUST-STANDARDS.md §17.12` | **改** —— 新增 R-AMB-1 / R-AMB-2 + 收工自查 2 条 |
| 本文件 | **增** —— 批次记录（含许可不一致与署名链） |

**未做且说明理由**：
- ⛔ **未改 `AGENTS.md`**：`neotrix guard` 实测其**已违规**（137 行 > 130 上限、
  章节非白名单），guard 明写「cycle content must go to KB, never here」。
  在既有违规上再加内容会加重违规，故按指针守恒落到 `RUST-STANDARDS.md`。
- ⛔ **未把四原则原文抄进本仓**：指针守恒禁止存快照；且三条已被本仓更严的
  规则覆盖，抄进来只会制造两份会漂移的真相。

## 5. 复核命令

```bash
curl -sS -o /dev/null -w "%{http_code}\n" https://raw.githubusercontent.com/multica-ai/andrej-karpathy-skills/main/LICENSE   # 404
curl -sS https://raw.githubusercontent.com/multica-ai/andrej-karpathy-skills/main/README.md | tail -3                   # License: MIT
./target/debug/neotrix guard                                                                    # AGENTS.md 既有违规
rg -n 'R-AMB-1|R-AMB-2' RUST-STANDARDS.md
```

⚠️ 行号仅本次取证用；长期引用请按符号名（`R-AMB-1`）。