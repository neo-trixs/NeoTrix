# ABSORPTION — 面片记忆：命名空间 + 点路径 + 惰性默认值（2026-10-29）

> 入参形态：GitHub 仓库 URL（NTS-B10.1 URL-only）。
> 源仓库：https://github.com/brain-memory/brain-memory
> 源提交：`460bc49823a82cfd34fd301799fd101cec0f26be`（2025-04-13T22:19:34Z）
> 许可：MIT（`LICENSE` 实测 200，Copyright (c) 2024 amazou）。
> 源形态：浏览器 `localStorage` / `sessionStorage` 的轻包装（纯 JS，339 行）。

## §0 为什么补这一格

晶体核心的状态是四层整结构体（`CrystalCore`）：

- 改一个小开关要重写整份 JSON；
- 没有「这个值没设过就先落一个缺省值」的机制；
- 没有命名空间隔离（会话级 / 项目级 / 全局的小状态只能各造一个结构体）。

源仓库解决的正是这类问题：**键值很小、但要按前缀隔离、要能按路径只改一片、
缺省值要能自动落地**。它依赖浏览器存储，我方不需要存储后端 ——
把**语义**搬过来，存储仍由 `CrystalCore` 的 serde 持久化承担。

## §1 机制 → 落点（逐条）

| 源机制 | 源位置 | 我方落点 | 裁决 |
|---|---|---|---|
| 前缀命名空间（`prefix-key` 存储、读时剥前缀） | `dist/brain-memory.js:70-87`、`:148-158` | `nt_facet_memory.rs:40`（FacetMemory 按命名空间取子树）、`:249`（summary） | 吸收，改为「命名空间 = 树的一支」 |
| 点路径写入（`profile.name` 自动展开成对象） | `dist/brain-memory.js:173-214` | `nt_facet_memory.rs:80`（record 路径合并） | 吸收 |
| 非破坏性更新（已存在才写，不复活已删项） | `dist/brain-memory.js:216-218` | `nt_facet_memory.rs:100`（update） | 吸收 |
| 读取时默认值 + 可选写回（`recallOne(key, default, recordDefault)`） | `dist/brain-memory.js:220-240` | `nt_facet_memory.rs:113`（recall_one） | 吸收 |
| 批量读取 + 默认值表（`recall(keys, defaults, recordDefaults)`） | `dist/brain-memory.js:242-267` | `nt_facet_memory.rs:131`（recall） | 吸收 |
| 差集读取（`recallExcept`） | `dist/brain-memory.js:273-279` | `nt_facet_memory.rs:177`（recall_except） | 吸收，按顶层键 |
| 全量读取（`recallAll`） | `dist/brain-memory.js:281-285` | `nt_facet_memory.rs:169`（recall_all） | 吸收 |
| 按键删除（`forget`） | `dist/brain-memory.js:287-294` | `nt_facet_memory.rs:192`（forget，删后剪空父对象） | 吸收 |
| 差集保留（`forgetExcept`） | `dist/brain-memory.js:296-302` | `nt_facet_memory.rs:204`（forget_except） | 吸收 |
| 条件清空（`forgetAll(condition)`，有前缀只清自己那一支） | `dist/brain-memory.js:304-315` | `nt_facet_memory.rs:225`（forget_all 按命名空间） | 吸收 |

## §2 与来源实现的刻意差异

1. **`record` 的改写语义按说明文档的意图实现。**
   来源 `record(key, value, rewrite=true)`（`:186-213`）会先按路径造一个新对象、
   再整体 `setItem` 到顶层键 ⇒ **丢兄弟字段**；而它 README 的「Nested Key Management」
   写的是「只更新该字段」。我方按 README 意图做**路径合并**：
   `record("profile.name", ...)` 之后再写 `profile.age`，`name` 仍在。
   单测 `nested_record_merges_and_keeps_siblings` 钉死这条。
2. **中间节点是标量时返回错误，不静默丢数据。**
   来源在非破坏性分支里直接 `oldValue[subKey]` 下钻，遇到标量会抛 TypeError；
   我方返回 `路径冲突：<节点> 已是标量`，原值保留。单测
   `scalar_intermediate_is_an_error_not_data_loss` 钉死。
3. **删除后向上剪空父对象。** 来源的 `forget` 只删扁平键；树形存储里会留下 `{}` 残壳。
   我方删叶子后把变空的祖先一起剪掉（`remove_in`），单测
   `forget_prunes_empty_ancestors_but_keeps_used_ones` 钉死。
4. **无浏览器依赖、无定时器、无 I/O。** 存储由 `CrystalCore` 的 serde 承担；
   模块只做纯树操作，符合内核层零 I/O 约束。

## §3 生产接线

- `CrystalCore` 新增字段 `facets: FacetMemory`（`mod.rs:309`，`#[serde(default)]`
  ⇒ 旧晶体文件缺这一项时按空树恢复，单测 `legacy_core_json_without_facets_still_loads`）；
- `CrystalCore::new` 在构造时落地缺省值（`schema.version`、`display.endocrine`，
  `mod.rs:313-330`）；
- `CrystalStatus` 新增 `facets: Vec<FacetScopeSummary>`（`mod.rs:462`），
  `Display` 打印命名空间与叶子数（`mod.rs:498`）；
- `CrystalStatus.endocrine` 是否带读数由面片 `crystal.display.endocrine` 控制
  （`mod.rs:417-435`）—— 这是「读一个开关、缺省自动落地、只改这一片」的真实调用点；
- 对外 API：`CrystalCore::facet`（读 + 落默认，`mod.rs:339`）、
  `CrystalCore::set_facet`（只改该路径，`mod.rs:349`）。

## 证据 / Evidence

- 源仓库与提交：https://github.com/brain-memory/brain-memory/tree/460bc49823a82cfd34fd301799fd101cec0f26be
- 源实现：https://raw.githubusercontent.com/brain-memory/brain-memory/460bc49823a82cfd34fd301799fd101cec0f26be/dist/brain-memory.js
- 源说明（API 语义）：https://raw.githubusercontent.com/brain-memory/brain-memory/460bc49823a82cfd34fd301799fd101cec0f26be/README.md
- 许可：https://raw.githubusercontent.com/brain-memory/brain-memory/460bc49823a82cfd34fd301799fd101cec0f26be/LICENSE（MIT，Copyright (c) 2024 amazou）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_facet_memory.rs:40（FacetMemory 结构）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_facet_memory.rs:80（record：点路径合并）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_facet_memory.rs:100（update：已存在才写）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_facet_memory.rs:113（recall_one：默认值可选写回）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_facet_memory.rs:204（forget_except）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_facet_memory.rs:225（forget_all：按命名空间）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs:309（CrystalCore.facets 字段）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs:417（status 读 display.endocrine 开关）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs:462（CrystalStatus.facets 摘要）
- 单测：`cargo test -p neotrix --lib -- nt_facet_memory` ⇒ 12 passed；
  `cargo test -p neotrix --lib -- facet_wiring_tests` ⇒ 5 passed（本窗 2026-10-29 实测）
