# 后续任务 E 组 — 推理/编排/代码/生成四能力熔炼（2026-10-14 提交件）

> 上游指令：继续吸收外部数据源，熔炼代码编写、任务编排、推理、生成能力。
> 定点结论（本窗 `grep` 接地）：推理/编排/生成（导出）三处有活机制；
> 代码编写无校验闭环（晶体侧仅身份层一句公理，无执行回路）。
> 规则：任务先提交，评测再执行；评测含判定（落地/路线图/拒）＋验收命令。

## 第一部分 · 任务清单

| ID | 任务 | 验收判据 | 状态 |
|---|---|---|---|
| **E1** | 推理语料吸收：OpenR1-Math-220k pilot 行 → crawl 队列 → smelter 蒸馏 | 行按契约映射解析（`rows_to_memories` 同优先级）＋队列表单四键齐＋来源署名；许可 Apache-2.0 三源一致记账 | ⏳ 执行中（3 行已落地，见第二部分；消费进 smelter 待排 LLM 窗口） |
| **E2** | 编排模式吸收：外部 agent 编排机制 → task_fusion suggest/dispatch/fuse | 待选源（选取标准见评测）；映射到既有三段式，零新管线 | ⛔ 待选源（无 URL 不硬编；按吸收纪律禁关键词猜） |
| **E3** | 代码编写闭环：写码→校验→修复回路 | 缺口已确认（见评测三走法）；推荐分阶段，设计先行 | 📋 路线图（执行面需 shield 评审，不在本窗硬上） |
| **E4** | 生成能力反向：DPO 对子自动挖掘（失败×成功） | `CrossSource` 已有失败×成功融合，但无定时 dpo 行产出；`nt-train-export` 现为手动 bin | 📋 接线候选（smelter 结算期顺带产出，下一实施窗，需 cargo 空闲） |

## 第二部分 · 实施方案评测

### E1-评测：已执行（pilot 3 行）

1. 取数：`datasets-server .../splits` 定配置（default/train）→ `.../rows` 取 3 行
   （首取 502 抖动，重试即得；221KB 落 `/tmp`，未进仓）。
2. 许可：datasets-server `info.license` 为空 **but** hub API `tags`＋`cardData`
   双写 `apache-2.0`＋本仓 `curated_pilot` 标注一致 ⇒ 记 Apache-2.0（三源对账在案）。
3. 映射（与 `rows_to_memories` 同优先级，不自造第二套）：
   prompt←`problem`，completion←`answer`（注意：`solution` 不在现有优先级表内，
   故内容取 answer；这是**上游覆盖缺口**，已记给 `nt_hf_bridge` owner，不在本窗改——
   该文件他窗未提交改动中）。
4. 落点：`/tmp` scratch 队文件（生产 `~/.neotrix` 零污染）；四键校验通过即验收；
   进 smelter 消费排 LLM 窗口（与 F1 同路径，已验证，不复证）。
- 代价：已付（3 次 webfetch）。风险：零（未碰生产文件，未改码）。

### E2-评测：等源，不编

- 映射面就绪：候选拆解（Solution/Theory/Episode＋星图）/分发（Reasoning/Deterministic）
  /融合（共识＋少数派＋矛盾）三段与外部编排框架同构，只缺对标源。
- 选源标准（按吸收纪律）：MIT/Apache 优先；机制描述须可开码验证（README 机制
  描述曾被证伪过）；有测试 or 可运行 demo。
- ⛔ 在无 URL 时不预写映射（37 源错 6 的教训：先有源再接地）。

### E3-评测：三走法（推荐 C→A 分阶段）

| 走法 | 判定 |
|---|---|
| A · smelter 内代码校验钩（写码→本机综合征验证→失败回流） | 📋 路线图：需进程执行面＋威胁模型（shield 评审），且 `NtLlmAsk` 同步 trait 要桥接执行，属于跨域大件 |
| B · task_loop 后处理（检代码围栏→调 cargo） | ❌ 拒绝：执行语义塞进纯内存闭环，污染可测性；且 cargo 在共享树多窗下不可靠 |
| **C · 设计先行** | ✅ 本窗：缺口记账＋挂载点指明（`dispatch` Reasoning 分支、`follow_ups` 重试语义天然可载"编译失败重试"），实现等 shield 评审＋独立窗口 |

### E4-评测：接线候选（下一窗）

- 现状：`CrossSource::extract_cross_source_patterns` 已有失败×成功→因果链；
  `NtTrainExport` pretrain/sft/think/dpo 四格式＋`nt-train-export` bin（手动触发）。
- 缺口：无人定时把"同域失败教训 vs 成功方案"打出 dpo 行（`update_capability_scores`
  只调分不产出）。
- 最小接线：smelter 结算期（molt/newborn 旁）加一段 dpo 候选产出，走既有
  `NtTrainExport` 格式函数，落盘由 bin 显式触发（与 persist 同律）。估算 +40 行＋3 单测。
- 代价：需 cargo 空闲＋全树回归（改内核）。本窗不做（构建拥堵＋turn 已满）。

## 收工检查

- [x] E1–E4 任务提交（本文）＋评测完毕
- [x] E1 pilot 数据落地（`/tmp` scratch，生产零污染；许可三源对账）
- [ ] E1 消费进 smelter（排 LLM 窗口）/ E4 接线 / E3 设计（接手者按评测执行）

## 终态回填（2026-10-15：E1–E4 全部关闭，本节为加记，原文不动）

> 本节只增不改：原文是 2026-10-14 的计划态快照，留作过程证据；
> 以下为实测终态，每条带提交与复跑命令。
> 注：本节 10:20 首写后被他窗并发写覆盖丢失，10:27 补回（内容与首版一致）。

| ID | 终态 | 证据（提交均经 `git log --oneline -1 <hash>` 核实存在） |
|---|---|---|
| **E1** | ✅ 关闭：真实网络 + 真实 LLM，`拉取3 处理3 收敛3`，exit 0 | 冒烟 `nt-crystal-smelter --batch 2 --cycles 1`；`crawl_id` 双哈希修（引入提交见 `git log -S crawl_id`） |
| **E2** | ✅ **改判关闭**（非落地，是结项）：`ABSORPTION-LANGGRAPH-SUPERVISOR-2026-10-14.md` 八机制逐点接地，**零缺口**；规则驱动 vs LLM 驱动是产品决策非缺陷。第二源边际收益≈0，有新缺口再按缺口选源 | 台账 §1–§3（MIT 许可链完整，零码改） |
| **E3** | ✅ 关闭：P1 `7641106e5`（`NtCodeVerify` trait＋围栏抽取＋串/并双路径）；P2/P3 `221bc5b9a`（`nt_crystal_verifier` 白名单编译器＋`--verify` 三级透传）；P0-1 `b7a3048d4`（中间级＋顶层透传证明＋变异自证） | `cargo test -p neotrix --lib nt_crystal` 提交时 **399/0**；`nt-verifier` CLI 三态实测 |
| **E4** | ✅ 关闭：`c04afcb5d`（`distill_dpo_pairs` 同域成功×失败＋结算期接线＋bin 打点） | 晶体全树 390/0（当时基线） |

收工检查更新：`E1 消费进 smelter` ✅（3/3 全吃）／`E4 接线` ✅／`E3 设计` ✅（设计＋执行面＋生产接线＋透传证明四段全落地）。
