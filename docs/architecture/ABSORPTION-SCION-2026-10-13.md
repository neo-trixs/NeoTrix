# ABSORPTION-SCION-2026-10-13 — Anthropic《Redesigning source control》

> **入参**：一条裸 URL（无其他信息）。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（含 B10.1–B10.4）· 操作面
> `plugins/skills/external-absorption/SKILL.md` §URL-only 熔炼模式。
> **本篇取设计 + 判据语义，⛔ 未取任何代码** —— 来源是工程博客（无代码可取），
> 落地形态是「把它的**规模纪律**做成门/工具」，不是移植实现。
> **零克隆**：全文经 webfetch 取 markdown，无 git 操作。

---

## 0. 信号初筛

| 项 | 值 | 取数方式 |
|---|---|---|
| 源 | `anthropic.com/engineering/redesigning-source-control` | 用户 URL |
| 发布 | 2026-10-13（当日） | 页面标注 Published Oct 13, 2026 |
| 作者 | Nick G. + source control team（S.G./R.K./Dan C./Garrett H./Ben L./Colin M./Joe P.） | 文末 Acknowledgements |
| 语言 / 形态 | 英文工程博客，约 4500 词；**外部文章，非本仓** | webfetch 全文 |
| **许可** | Anthropic PBC 版权文章，无代码载荷 ⇒ **设计引用，不涉代码许可**（NTS-B10.4 通过：无真伪风险项） | 页面 Terms/© 2026 Anthropic PBC |
| 定位 | "we migrated to an in-house version control system in five months"（Scion，git → 自研 VCS，monorepo 日合并 2,500 → 30,000） | 首段 |

⇒ 信号充分。按 NTS-B10.1，这些字段**只记录、不否决**；本篇照常完成吸收。

---

## 1. 取到的机制（原文 grounding，节号为本篇编号）

### S1 规模诊断：git 的离线分布式属性在大规模下反噬

- 主干历史 ~100GB，压缩工作拷贝 >25GB；CI 日 checkout 2500 万次（朴素拉取 600PB/天）。
- 高峰运营**数百个内部 git mirror** + blob seeds；mirror 磁盘/内存封顶即失效，seeds 与 tip 渐行渐远，partial clone 上 diff/blame 需精心维护。
- 关键洞察：实际把 git 当**中心化**用，但客户端（agents/jobs）**按定义在线** —— 为离线设计的属性正在破坏规模化能力。

### S2 六原则（agent-scale source control）

1. **Clients are always online**：协议按"服务器恒可达"设计，客户端按需取数。
2. **Client-server asymmetry**：server 答 history/blame、建 commit、做 merge/rebase；client 只维护有界本地缓存 + 工作拷贝落盘 + 监听 FS 变更。client 几乎不能独立计算，换取本地数据量极小。
3. **Service API 驱动新应用**：client 用的全部查询经 API 暴露，jobs 常**无需本地仓库**（automated bisect/revert pipelines 即因此可行）。
4. **一切水平扩展**：数据分布式，无任何全量物化拷贝（含 server）；无 packfiles ⇒ **零仓库维护**。
5. **提交便宜/增量/无锁**：成本随变更大小不随仓库大小；**不鼓励 refs**（除 main/release）—— "global state that every server has to agree on is a looming scaling problem"。
6. **工作拷贝可选 + 稀疏原生**：CI 要 diff 直接问 server；写 workloads 大多可纯 API；协议以 sparse/virtualized checkout 为中心。

### S3 数据结构：changeset WAL + 递归 derived data

- **changeset** = WAL 条目：相对 first-parent 的变更文件列表 + 内容寻址 blob 指针；server 端创建、即时全局可见。无 packfile/无锁/无跨 server 协调/refs 靠边（ref 移动 = 单 Spanner 行 CAS，与建 changeset 分离）。
- **derived data**（blame/路径历史/commit-graph skip lists）：每种定义为**递归式**（某 changeset 的值由其 parents 的值算出），经**单一通用机制**计算。三利：新类型易加；eager/defer 可选（不物化不需要的）；client 不可见内部 ⇒ 可随时优化（如 copy detection、路径搜索索引都是后加的）。

### S4 扩展架构：同构 RPC 分层缓存

- 全内容寻址 ⇒ 任一 server 可无协调缓存；servers ≈ 大缓存 + 按需算 derived 写回 Spanner。
- **scn 协商反转**：不报"我有什么"，只说"我要什么"（root tree 起递归取缺失 trees 再取 blobs）；每请求对象不可变 ⇒ 任一缓存可答；无单体多 GB packfile ⇒ 高效可续传；sparse/virtualized **无需特殊支持**（不问即没有）。
- 三层同构 RPC（daemon → regional cache → authoritative）：client 不感知拓扑；严格分层隔离故障域（防 regional 故障雪崩 upstream）。
- 实测：每层命中 >99%，无长驻状态； footprint 为 git mirror 的 **1/200**；checkout 快 100×（分钟→秒）；CI 省 25% CPU；client/cache **零维护**。

### S5 经验教训（agent-scale 软件工程）

- **7 人 5 个月**建成 Scion + Antique（review 工具）+ 半打相关系统并全量迁移，同期日合并涨 10×。
- **工程师的核心工作是说"不"**：agents 会为满足模式违反核心约束（如线性读 commit log 找 merge 点，不问 review 工具）；adversarial review 有效但短视（过度防御致过度验证+复杂度）。人审 intent 不逐行。
- **质量反而更高**：hermetic simulations + fuzzing + rate limiting；Claude 随手找到 ancestry 查询的索引级优化（专家需数天）。
- **superfans**：给每个组件配一个"死盯健康"的 Claude（telemetry+logs），配传统告警；能发现一维告警看不出的 subtle/novel 问题。
- **安全内建**：富 IAM + **per-directory ACL** + review 语义约束（comment-only vs 敏感逻辑变更分流，human 只看 consequential 的）。
- **重估 priors**：agent 规模下 merge queue（全局锁）无意义 ⇒ 转 post-merge + pre-deploy 自动测试；并发冲突由 Claude 修（比人定位快）。
- **生态位**：Scion 不适合通用场景；最有影响的是**把思想分享出来让 git 吸收**（server 端 RPC 标准化、negotiation、sparse/shallow 正交），与 GitHub/GitLab/OSS 合作。

---

## 2. NeoTrix 映射（逐条 grounding：同构确认 ×6，新缺口 ×3）

### 2.1 同构确认（独立收敛，互为佐证，无需改动）

| Scion | 我方 | 证据 |
|---|---|---|
| 全局一致状态是规模之敌（S2-5） | 共享工作树/共享 index 即全局状态：`--only` 卷走他窗 83 行、8 提交作者全 `openhands` 无法归因 | AGENTS.md 同文件禁并行 + mtime 10 分钟规约（血泪换的，与 Scion 同诊断） |
| 内容寻址缓存（S4） | sccache + `incremental=false` 成对配置 | Build 节（判活命令 stabilization 已有） |
| "工程师说不"（S5） | R-SCAN：扫描告警≠缺陷，先读现场；裸 grep 不下结论 | Always-On Core Rules |
| 干净检出才可信（S2-6 sparse/Virtualized 按需取） | 「数字只信干净检出」`git worktree add --detach HEAD` | Test 节 |
| post-merge 测试（S5） | 提交后 `git log -S` 自查归属（pre-commit 门防不住） | 提交规约 |
| 服务端问数不问文件（S2-3） | `nt_locate --component`（选择器→文件:行，不读全树） | Skill Routing |

### 2.2 新缺口（可落地）

| # | Scion 机制 | 我方现状 | 任务 |
|---|---|---|---|
| T11 | S2-3 的 automated bisect/revert pipelines（cheap API 使二分可行） | bisect 仅 `nt_approval.rs:1358` 一句白名单字符串，无工具（已核实他义） | **nt_bisect_gate.sh**：给定门脚本 + good-ref，二分首个变红提交，全程 detached 临时 worktree、主树零触碰、配 selftest（见 §3） |
| T12 | S3 derived data：单一递归机制 + eager/defer + 客户端不可见 | C5 快照是"每次重算"（不信任快照），`nt_topology`、layer-map 各自为政，无统一 derived 纪律 | derived 新鲜度台账（产物带 source-sha，过期重算；概念先行，P2） |
| T13 | S5 superfans（每组件死盯健康的 agent + telemetry） |  gates 全 pull 式（按需跑）；"1 个 watcher"限的是构建观察者 | 组件健康守望（P3，需先裁决与 watcher 纪律的关系，不预设） |

**明确不做**：自建 VCS（Scion 原文自述不适合通用场景；我方规模差 4 个数量级）；per-directory ACL（P0 privilege 网关已覆盖精神）；merge queue 改造（无 queue 可改）。

---

## 3. T11 开工：nt_bisect_gate.sh（本篇同步落地）

> R-P79：外部技术同会话接到生产可用。本篇可执行部分为 T11，同步实施；
> T12 概念先行（见 §2.2），T13 待裁决。

设计（Scion S2-3 熔炼 + 本仓门文化）：
- 签名：`nt_bisect_gate.sh <门脚本> <good-ref> [bad-ref=HEAD]`。
- 语义：二分 `[good, bad]` 找门首个变红提交；探针 exit 0=GOOD / 1=BAD / ≥2=INCONCLUSIVE（中止，fail-closed：探针跑不起来不硬分）。
- 主树零触碰：每次探针 `git worktree add --detach` 临时 worktree（/tmp 下，不进仓 gate 计数），探后 `git worktree remove --force`（禁 `rm -rf`，走门规）。
- 前置：门脚本在两端都必须存在（`git show <sha>:<path>`），good 端已红 ⇒ exit 2 拒绝（无法二分）。
- Selftest：hermetic（/tmp 建迷你仓：3 提交，第 3 起门红 + marker 文件；断言首坏 == 第 3 提交；断言主树未动 + 临时 worktree 已清）。
- 落点：`plugins/scripts/ops/nt_bisect_gate.sh`（ops 系操作工具，与 nt_worktree_gate.sh 同级）。

[Verify: `bash plugins/scripts/ops/nt_bisect_gate.sh --selftest` 全判对 + 主树 `git status` 无新增]
[Verify: 许可 `grep -c "Anthropic" docs/architecture/ABSORPTION-SCION-2026-10-13.md` ≥ 2（出处保留）]

---

## 4. 修订记录

| 版本 | 日期 | 变更 |
|---|---|---|
| 1.0 | 2026-10-13 | 初版：取 S1–S5 + 同构×6 + T11 落地（T12/T13 排期） |
| 1.1 | 2026-10-13 | T12/T13 并行设计回填（只出设计，零代码） |

## 5. 附录：T12/T13 设计（2026-10-13 并行产出，未实施）

### T12 derived 新鲜度台账

- 位置格式：新文件 `.neotrix/derived-ledger.toml`（治理态归治理目录；不进
  `plugin-manifest.toml` —— 被校验对象不能自证，Scion S2-5 忌全局自引）。
  每 artifact：`(path, sources[], source_sha, produced_at, mode=eager|ledgered)`。
- 检查：`freshness_check(artifact, root) -> (FRESH|STALE|UNKNOWN, reason)` 三态
  必需（缺条目/源丢失/解析失败硬判 STALE = 误报，违 R-SCAN）；映射门约
  `0/1/2`（FRESH→0，STALE→strict 下 1，UNKNOWN→2）+ `--selftest` 三夹具。
- 试点：`layer-map.json`（痛史最重 + 只读无副作用；topology 生成器带写副作用先不碰）。
  eager 沿用 C5（counts 毫秒级）；defer 记账验 layer-map/topology。
- 非目标：不自建 VCS/blob 仓；不自动刷新（只报 STALE）；不动 C5 与生成器。

### T13 superfans 裁决：选 A（兼容可并存）

- 理由：AGENTS.md"1 watcher"限构建触发式观察者；superfan 只读 telemetry
  不触发构建，物种不同；仓内现有 watch 全是构建重试/health 轮询，复用其输出
  不新增进程即不违规；Scion S5 要求配传统告警，我方 pull 式门即基座。
- 试点：proxy_daemon 健康（输入三处只读复用，零新采集；输出记 handoff，不建通道）。
  频率：人工按需、每工作区 ≤1 次/日、防 token 烧穿。

[Verify-T12: `grep -c "derived-ledger.toml" docs/architecture/ABSORPTION-SCION-2026-10-13.md` ≥ 1]
[Verify-T13: `grep -c "选 A" docs/architecture/ABSORPTION-SCION-2026-10-13.md` ≥ 1]
