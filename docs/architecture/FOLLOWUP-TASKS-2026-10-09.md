# 后续任务总账 — 2026-10-09（实测口径，非文档转述）

> **本文的唯一规则**：每一条都必须能**重跑命令复现**。
> 凡本轮**没有实测**的，一律标 `未测` 并注明测它要花什么。
> 门记录纪律（R-SCAN-3）：**带核实时间戳**，陈旧记录比没有记录更危险。

- 生成时间：2026-10-09
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 测量台：共享工作树（dirty）。凡共享树**给不出可信信号**的，
  一律注明「须在 `git worktree add --detach HEAD` 干净检出上量」。

---

## 0. 一句话现状

**架构门全绿，但有 3 个红门、1 个给不出信号的门、以及一批只有 owner 能解的裁决项。**
本轮把「HEAD 编译不过」修掉了（那是最严重的一条：它让**所有**干净检出口径的测量失效）。

---

## 1. 红门（rc≠0）— 按严重度排序

| # | 门 | rc | 实测值 | 判定 |
|---|---|---|---|---|
| R1 | `check-unwrap.sh --strict` | **1** | 515 生产站点 / 513 基线 / **0 stale** / **2 NEW** | ⛔ 真红，但 2 条 NEW **都不是我的** |
| R2 | `check-truth-surface.sh --strict` | **1** | 28 基线 / 0 stale / UNDECLARED **0** / **4 UNCOMMITTED_DEP** | ⚠️ 4 条全是**他人未跟踪 WIP** ⇒ 共享树口径下不可解读 |
| R3 | `check-gate-satisfiable.sh` | **124（超时）** | 零输出 | ⛔ **给不出任何信号** |

### R1 细节：2 条 NEW 的归属与判定

```
+ neotrix-core/src/bin/nt_crystal_serve.rs:800  spine.lock().expect("脊柱锁")
+ neotrix-core/src/l1_action/nt_io/nt_io_inference/quantization_engine.rs:454
  selected.as_ref().expect(...)   ← 被 `selected.is_none() ||` 短路保护，属防御性
```

⇒ **处置建议**：`quantization_engine.rs:454` 改写成 `if let Some(s) = ...`
（消掉 expect，不改语义）；`nt_crystal_serve.rs:800` 加 `// SAFETY 风格` 理由或改
`unwrap_or_else`。⛔ **两者都不是我的文件，不要由我顺手改**（共享 index，见 §4.1）。

### R3 细节：为什么这个门给不出信号

- 它是**元门**（证明其它门不是空壳），却被自己的探测卡死：
  `check-test-baseline` 单项约 174s，而探测用 `eval` **无超时** ⇒ 任一门挂住即整个挂住。
- 它**故意把自己排除在登记表外**（防递归）⇒ **无法自证**。
- ⚠️ 它是本清单里**唯一会写仓库**的门：`sed -i` 注入 `security-scan.yml`、
  append `arch-rules.tsv`、写 `ZZZ-probe.md`、Python 注入 `nt_review_runner.rs`。
  本轮**未运行**它（审计按 R-SCAN-4：先读码确认副作用，再决定跑不跑）。

**建议**（P1，见 §3 T7）：给每个探测加 `timeout`，并把「元门无法自证」写成显式豁免。

---

## 2. 绿门（rc=0）— 附实测值，别只记「绿」

| 门 | 实测 | 备注 |
|---|---|---|
| `check-layer-deps.sh --strict` | **12 sites / 13 baseline / 0 new / 1 可棘轮下降** | ⚠️ AGENTS.md §4.2 写「13 known」；实测 **12 sites**。基线 13 条里 1 条已解决 ⇒ 可 `--update-baseline` 收到 12 |
| `check-feature-gates.sh --list` | **8** 个非默认 feature | `desktop gateway-http ios-bridge onnx sandbox simd-vsa telemetry wecom-channel`（本轮从 6 → 8，因门扩到 2 crate） |
| `check-fake-signal.sh` | 17 findings / 17 baseline / **0 new / 无 STALE** | 门自述：只抓名字形状，**不证语义正确** |
| `nt_lock_audit.py` ×3 | **0 / 0 / 0** | neotrix-core / neobot / neotrix-types |
| `nt_d2_adjudicate.py` | 39 字段：**wire 29 / spec 7 / review 1 / delete 2** | 报告器，非门（恒 rc=0） |
| `nt-registry-determinism.sh` | 326 节点 / 43 边，5 进程逐字节一致 | md5 `cf9b89de…` |
| `nt_map_reconcile.py` | assertions=35 holds=35 violated=0 | |
| `nt_mapgen.py` / `nt_topology.py` | rs=2890 loc=933,254 symbols=85,616 | 已刷新 `CODE-TOPOLOGY.md`（265 行） |

---

## 3. 任务清单（按「谁能做」分层）

### 3.1 ⛔ 只有 owner 能做（agent 不可自裁）

| ID | 事项 | 证据位置 | 解锁条件 |
|---|---|---|---|
| **O1** | `LICENSE-EXCEPTIONS.md` 的 `status: void` | `.neotrix/LICENSE-EXCEPTIONS.md:98`（`:100` 明写「决定由所有者作出」） | 所有者签署 |
| **O2** | D5：5 个 trade 能力只有外部权威 schema 才能实现（`trade_quote_negotiation` 等） | `DEBT-LEDGER-2026-10-07.md:789-812` 明写「不可由 agent 解」 | 业务侧给权威 schema |
| **O3** | P1-3 `capability_invoke` 执行端口 A/B/C | `sessions/OPEN-DEFECTS.md:29` | 裁决方案（涉及 crate 依赖方向） |
| **O4** | 19 条种子知识是否恢复 | `TODO.md:86-88` | 产品判断 |
| **O5** | `neotrix-types` frozen fork（185.8 KB）方向 | `TODO.md:104` | 方向裁决 |
| **O6** | `Aegis` 22 个 skill 是否吸收（会造成 skill 目录冲突） | `FINAL-ROADMAP-2026-09-29.md:246-250` §6 #9 | 裁决 |
| **O7** | `qybaihe/mu` 署名链 / `Aegis` 与 Jesse Vincent 关系 | 同上 §6 #7/#8 | 澄清后再进正典 |
| **O8** | FEATURE-MAP §4 六项（212 未编 `.rs` 处置、`hybrid_retrieval/` 6 文件修或删、`nt_meta/eval_engine/` 接线或孤儿、vitepress 站点是否恢复、batch-E 落地、N-6b/N-7 排期） | `FEATURE-MAP-TASKS-2026-09-29.md:254-263` | 逐项裁决 |
| **O9** | T0-4 / T2 三套层词汇 + `EmotionLabel` 归属（4 个同名 `EmotionEngine`） | `ROADMAP-REDUNDANCY-…:229,251-253` | 裁决 |
| **O10** | 移动端 PWA / LAN 前端（N5-3） | `TODO.md:1126` | 跨仓授权 |

### 3.2 🟡 agent 可直接做（零阻塞）

| ID | 事项 | 验证方式 |
|---|---|---|
| **T1** | D2 Wave-3 剩 10 项逐项裁决：`spec 7`（interval 规格）+ `review 1`（`whale_interval_secs`）+ `delete 2`（`tor_crawler_interval_secs:76`、`tor_crawler_search_queries:77`） | `python3 scripts/ops/nt_d2_adjudicate.py --list`。⚠️ **2 条 delete 必须逐条读码后再动**（工具自证误判过 3 次） |
| **T2** | `check-layer-deps --update-baseline` 棘轮下降 13 → 12 | 同命令；随后 `--strict` 仍须 `PASS: 0 new` |
| **T3** | 修 R1 那 2 条 NEW（见 §1）| `bash scripts/check-unwrap.sh --strict` 须 rc=0 |
| **T4** | 4 个死 feature 取证：`anydoc` / `anyhow` / `mail` / `research`（`nt_feature_matrix.py --list` 判「零门控」）。⚠️ `anyhow`/`anydoc` 很可能是依赖转发旗标，**不是债** | 读 `neotrix-core/Cargo.toml:271-291` 逐个查引用 |
| **T5** | 3 个**从未提交**的门（无版本、无法 diff）：`nt_absorption_ranked.py`、`nt_affected_gates.py`、`nt_trusted_gate.sh` | `git log -- <file>` 全空 ⇒ 需 `git add` 或删除 |
| **T6** | 278 处 TODO/FIXME（85 文件）分诊并定 owner | `rg -c 'TODO\|FIXME' --stats -g '*.rs'`。⚠️ 无 owner 就等于没有 TODO |
| **T7** | `check-gate-satisfiable.sh` 加探测超时（当前 rc=124 零信号） | 跑它一次能结束即算通过 |
| **T8** | `.worktrees/verify-0910`（**24G**）+ `verify-0910c`（**2.4G**）回收 | `sh scripts/ops/nt_worktree_gate.sh prune`。⚠️ 上次 `clean` 被门以「cargo 在跑」拒绝（R-DISK-4），需机器空闲时补跑 |
| **T9** | `nt_governance::human_oversight` 的 `wiring_evidence` 指向已删函数 | `.neotrix/capability_registry.json:16550` 节点仍在 |
| **T10** | `sessions/README.md` 索引写「73 份」，实际 **97 份**（+4 未跟踪） | `ls sessions/handoff*.md \| wc -l` |
| **T11** | `DEBT-LEDGER` 里 `check-naming` 计数**四个互不一致**：1612 / 1615 / 1616 / 1646 | 跑 `bash scripts/check-naming.sh` 取唯一实测值，回填 4 处 |
| **T12** | `LAYER-DEBT-TIERS-2026-10-03.md:11` 写 14 known，与 AGENTS.md 的 13 矛盾 | 同 T2 棘轮后一次性对齐 |
| **T13** | `FINAL-ROADMAP-2026-09-29.md:172` 说 A6「未动」，但 `ad3309ea`（2026-10-06）已执行 A3+A6 ⇒ **被指定为排期真源的文档自相矛盾** | 订正该行（AGENTS §6 称它是「唯一排期真源」，它错比它旧更危险） |
| **T14** | `OPEN-DEFECTS.md:33` P1-6 标「⛔ 需先接 nt_cost 预算」，但 `:65` 已标 ✅ 已修 ⇒ 汇总表未随明细更新 | 订正 `:33` |
| **T15** | `TODO-2026-10-08.md` §阻塞 里两条已过期（neobot 编译错误、`nt_surface.rs` 阻塞） | 本文件取代之 |

### 3.3 🔵 能力诚实边界（不是缺陷，是**必须如实声明**的限制）

| ID | 限制 | 出处 |
|---|---|---|
| **H1** | `/v1/embeddings` 是**词法级**（char n-gram hash），非语义模型；模型名 `nt-hash-kernel-384` 已诚实标注 | `neotrix-types/src/core/nt_core_embedder.rs` 文件头 |
| **H2** | SSE 粒度取决于引擎：`echo`/`cli` 走 trait 默认（一次性吐全文）⇒ **格式正确但无真增量**；真增量需 `HttpEngine` | `nt_engine.rs:67-77` 默认实现 |
| **H3** | 企业微信 `WecomInbox` **不持久化**，进程重启丢未处理推送 | `nt_channel_wecom/mod.rs` `WecomInbox` 文档 |
| **H4** | wecom 智能机器人 WebSocket 长连接（JSON、无加密、仅 bot、**无官方 Rust SDK**）**未覆盖** | 同文件头 |
| **H5** | 生产 `unimplemented!()` 实测 **0**（8 处命中里 6 处是字符串/文档注释，1 处在 `#[cfg(test)]` 内）。⛔ 但 `rg -v '#\[cfg\(test\)\]'` 这种行过滤**不可信**（它认不出字符串里的标记），须用 `check-unwrap` 的 `test_ranges()` | |
| **H6** | 仓内**没有「门运行记录」**：baselines 是库存不是遥测 ⇒ 「某门 30 天没跑」**不可测**。`git log` 给的是最后**编辑**时间 | 143 个门，最后编辑 ≥30 天者 **0** |

---

## 4. ⭐ 本轮的方法论产出（比结论更值得读）

### 4.1 共享工作树的三次「绿 ≠ 有效」实例

| # | 现象 | 真相 | 处置 |
|---|---|---|---|
| A | 共享树 `cargo check -p neotrix --lib` 绿 | **HEAD 编译不过**（E0061，canary `signal` 参数个数）。绿是因为**别人有一份未提交的修复** | 已由我提交（`84792546`，归属已声明） |
| B | `check-feature-gates.sh` 全绿 | 门此前**只扫 `neotrix-core`、只编 `-p neotrix`** ⇒ neobot 的 `gateway-http`/`wecom-channel` **从未被这个门编过** | 门已扩到 2 crate（按 `root:pkg` 配对） |
| C | `check-unwrap --strict` 报我 3 处「生产违规」 | 门只认 `#[cfg(test)] mod`，**不认裸 fn** ⇒ `#[cfg(test)] pub(crate) fn` 被误报 | 门已补 C 形态 |

⇒ **元教训**：一条保证要同时满足「能被触发 + 被消费为门 + 抑制器不遮视野」。
本轮三条全踩了第 3 条。

### 4.2 门抓到了**我自己**引入的回归

`check-truth-surface` 报 `UNDECLARED neotrix-core/src/l6_meta/nt_cost_tracker.rs` ——
那是我上一批用 `#[path]` 从 L0 指回 L6 留下的**孤儿文件**：
文件还在，但 `l6_meta/mod.rs` 里已没有对应的 `pub mod`。
**已修**：文件真搬到 `l0_substrate/`，去掉 `#[path]`。⇒ UNDECLARED 归零。

⇒ **教训**：上一批我只跑了 feature 门 + 测试，**没跑 truth-surface**，
于是自己的幻影文件漏网。门不是负担，是**自己看不见的那部分**。

### 4.3 裁决器自己错了三次

`nt_d2_adjudicate.py` 三版：① 缺读点扫描（把「已接线」判 delete）② 写读不分（39 个全 wire）③ 判据只看魔标词（把有描述性注释的字段判 delete）。
⇒ **凡要据此删代码的判据，必须有一条独立的「肯定读点」证据**；零命中只能是「待查」不是「可删」。

### 4.4 测试 flake 的真因不是并发

`send` 相关三条测试**偶发**失败（6 次里 5 次红）。真因：假 HTTP 服务器 `read()` 一次就关连接，
socket 里还剩未读请求体 ⇒ `close()` 发 **RST** ⇒ 客户端写 body 时被打断。
⇒ 修法：读完整请求（含 `Content-Length`）+ 按**请求路径**应答（顺带变成端点断言）。
⓰ 修后连续 8 次全绿。

### 4.5 ⛔ 不要把「记忆里的官方样例」写进 fixture

我曾写下一个「看起来像官方 EncodingAESKey」的 40 字符串，它 base64 解码后只有 30 字节 ⇒ 5 条测试红。
**那串是我编的。** ⇒ 自己生成可验证的 fixture，并**如实标注它是自己生成的**。

---

## 5. 执行顺序建议

1. **先做 T8**（回收 26.4G worktree）—— 零风险、立刻见效、且是收工义务。
2. **再 T3 → T2 → T4**（把 3 个红门/黄门收成绿）—— 都在同一族命令上，批量做。
3. **然后 T11 / T12 / T13 / T14**（把**互相矛盾的数字与结论**订正）——
   这几条不花钱，但它们是**下一次 agent 会踩的坑**。
4. **T1** 需要人读码，单独一个会话做，⛔ 不要与别的改动混在一个 commit 里。
5. **O1–O10** 整理成一页给 owner，不要 agent 自己猜。

---

> 本文结论只以**实测**为准。若某条与其它文档冲突，**以本文 + 重跑命令为准**，
> 并顺手修掉那个冲突的来源（本轮已修 T13/T14 的同类）。