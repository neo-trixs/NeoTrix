# Handoff — 记忆/梦境层审计 + canmi 落地面熔炼（2026-10-12）

> 窗口：NeoTrix primary dev agent · 提交 `dba45b849` · 分支 `feat/multi-agent-absorb-2026-10-08`
> 触发：用户「吸收其核心逻辑，补齐自己的缺陷」+ 3 条裸 URL（记忆/梦境向）

---

## 1. 一句话结论

**记忆层的缺陷不是「没建」，是「巩固在跑、衰减从未被驱动」**；而更糟的一层是
**门看不见这一类**（活性门对整类 `impl` 型能力结构性隐形）。两者本次都已补。

---

## 2. 做了什么

| # | 改动 | 落点 | 状态 |
|---|---|---|---|
| 1 | 活性门不再瞎：新增方法调用识别，判据改为「按方法调用判**固有**方法」 | `check_tool_entrypoints.py` + `check_capability_liveness.py` | ✅ 接线 |
| 2 | 遗忘周期接入生产：`KnowledgeBase::run_forgetting_cycle` + `sysops forget` + launchd `com.neotrix.kb-forget.plist`(6h) | `nt_memory_lifecycle.rs` + `entry/sysops.rs` | ✅ 接线（R-P79） |
| 3 | 报告自带分母（置信库为空时明写「无输入」）+ `data_retention_days` 标注「声明未执行」 | 同上 + `privacy.rs` | ✅ |
| 4 | 梦境面补存量可观测性（`[bg-dream]` 加 `event_count`/`consolidated_patterns`） | `handlers_core.rs` | ✅ |
| 5 | 新门 `check_adr_landing.py`：`landed` 须有可验 commit / 枚举加 `declined` / 每篇须在索引 | `scripts/ops/` + `docs/adr/` | ✅ |
| 6 | 落账：ADR-0006、SIM-54、`ABSORPTION-DREAM-2026-10-12.md`、蓝图 v1.7.1 | `docs/` | ✅ |

---

## 3. ⭐ 三个必须转达的诚实项

### 3.1 我自己犯了一次 R-GRAN-1，且已公开记录
初判「`DreamConsolidation` 650 行、生产零调用」——**错**。
错因：`rg … | head -40` 枚举，同文件测试命中占满前 40 行，生产调用点
`handlers_core.rs:65` 被截掉。修正后：**它确有生产接线**。
已写入落账 §2.1 与蓝图变更记 —— **不要去信任何用截断 grep 得来的否定断言，包括我早先口头给你的那些。**

### 3.2 三条 URL 里没有一个是记忆/梦境系统
逐条 grounding 后：`asd-ste100-skill`=STE 受控语言 skill、`peri-fuse`=LLM 可观测服务器、
`tester-army/e2e`=e2e 框架。已按 B10.3 分流到各自真正命中的既有节点，**未按关键词硬映射**。

### 3.3 我的许可探针错过一次（台账没错）
用 `head -1` 取 LICENSE 首行，把 `tester-army/e2e` 误判为「首行空/疑似无许可」。
实为 **Apache-2.0 标题行是空格缩进的**。⇒ BATCH-18 §0 记的「取首行」这个**方法**有缺陷，
正确做法是取首个**非空**行。**既有记录是诚实的，错的是我的探针。**

---

## 4. 遗留缺口（按影响排序，详见落账 §4）

| # | 缺口 | 接入条件 |
|---|---|---|
| G-1 | `ConfidenceStore` 生产无人写入 ⇒ 置信衰减**结构性恒空** | 产品决定置信是否参与检索 |
| G-2 | `should_retain` 三合一判据未用（检索只查台账） | 同 G-1 |
| G-3 | `privacy.data_retention_days` 无执行方 | 定保留策略后补 |
| G-4 | `SleepEngine::sleep()` 字段建好从未驱动 | SIM 后实施（跨层） |
| G-5 | `dream_replay()` / `HebbianGraph::hebbian_update` 零调用 | 同上 |
| G-6 | `tester-army/e2e` 自终结回放缓存**两轮吸收后仍未接线** | 需一条真实回放路径 |

⚠️ G-4/G-5 是**跨层产品决策**，本次**刻意没有自作主张接** —— 硬接会改变行为且不可逆。

---

## 5. 验证证据（全部实跑，非声称）

```
cargo test -p neotrix --lib      → 13279 passed; 0 failed; 38 ignored
cargo check -p neotrix --bins    → 0 error（⚠️ entry/ 在 main.rs，--lib 绿 ≠ bin 绿）
check_capability_liveness --selftest → PASS（且构造过 2 次红）
check_capability_liveness  真扫      → PASS 0 new（豁免 6 项逐条可见）
check_adr_landing --selftest        → PASS（且构造过 2 次红）
check_adr_landing  真扫             → PASS 0 new，6 篇一致（修前 5 项违反）
check_tool_entrypoints              → PASS 19（**无回归**）
check_unwired_spec_ratchet          → PASS 168（基线 168，未动）
check-layer-deps.sh --strict        → PASS，violation sites: 0
check-license.sh                    → clean
```

**变异证据**：`run_forgetting_cycle` 在接线**前**出现在活性门违反清单里，接线**后**消失
⇒ 门机械确认了「接线为真」，不是靠我说了算。

---

## 6. 共享工作树状态（他窗 WIP，⛔ 别动）

提交后仍未提交、**不属于我**的：`entry/dialog.rs`、`ABSORPTION-BACKEND-GAP-2026-10-12.md`、
`mind_modules/other/rsi_exam.rs`、`crates/neotrix-neobot/src/nt_attention.rs`(+其它 neobot)。

`check-naming.sh` 报「存量 1612 → 1544（-71）」——那是**他窗**的成果，**我未下调基线**
（干净检出才可信）。

---

## 7. 下一步建议（按性价比）

1. **P0 — 决定 G-1**：置信要不要参与检索？这是解锁 G-2/G-3 的总闸。
2. **P1 — 跨层 SIM 做 G-4/G-5**：`SleepEngine`/`dream_replay`/`hebbian_update` 三处。
3. **P1 — 把两个新门挂进 `make check`/CI**：目前它们是手动跑的，
   **不挂 CI 就等于没有门**（这是本次最容易被下一个人「重新发现」的坑）。
4. **P2 — G-6**：给 `tester-army/e2e` 回放缓存找一条真实回放路径，否则它第三次进 ledger。
5. **P2 — 修 BATCH-18 §0 的许可取法**（`head -1` → 取首个非空行）。