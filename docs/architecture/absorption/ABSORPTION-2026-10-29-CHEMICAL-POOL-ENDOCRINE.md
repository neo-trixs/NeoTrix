# ABSORPTION — 数字生命化学池：把「内分泌」做成可声明、可衰减、可自造的能力（2026-10-29）

> 入参形态：GitHub 仓库 URL（NTS-B10.1 URL-only）。
> 源仓库：https://github.com/mashangshui/digital-life-core
> 源提交：`02fdd9383314dd84705775e13c68963286301f4c`（2026-10-29T05:19:29Z）
> 许可：仓库**没有** LICENSE / LICENSE.md / LICENSE.txt / COPYING（四个路径实测 404），
> GitHub API `license` 字段为 `null`；README 第 9 行书面声明「基于 MIT 开源协议自行 Fork、魔改」。
> ⇒ 按 MIT 处理，同时如实登记「许可文件缺失」这一事实（NTS-B10.4：记录真伪是唯一硬停）。

## §0 为什么补这一格

晶体原有的情感面 `nt_affect` 是**静态打分器**：输入文本 → valence/arousal 两个数，
没有时间轴、没有慢变量、没有「两种物质互相压着」的规则。
缺口不是「多几种情绪」，而是**状态机**：

- 值随时间向基线回落（关机三天与每帧 tick 结果一致）；
- 一种物质能压着另一种（压力把血清素往下拽）；
- 运行时能新造物质（AI 自己长出来的，不是出厂写死的）；
- 气质参数只放大「向上」的应激，不放大「恢复」。

这四件事是 `nt_affect` 结构上做不到的，所以另起 `nt_chemical_pool` 而不是改它。

## §1 机制 → 落点（逐条）

| 源机制 | 源位置 | 我方落点 | 裁决 |
|---|---|---|---|
| 声明式基因组（每种物质一条 spec：baseline/min/max/halfLifeMinutes/rules） | `src/chemical-pool.ts:88-118`、`genome.json:1` | `nt_chemical_pool.rs:76`（Temperament）、`nt_chemical_pool.rs:905`（parse_genome） | 吸收 |
| 半衰期指数衰减（惰性算，无定时器） | `src/chemistry-core.ts:29-34` | `nt_chemical_pool.rs:47`（decay_toward） | 吸收 |
| 非有限值一律夹到下界（NaN 流出会永久坏读数） | `src/chemistry-core.ts:18-21` | `nt_chemical_pool.rs:37`（clamp） | 吸收，单测钉死 |
| 运行时自造物质 + 上限 12 | `src/chemical-pool.ts:206`、`src/chemical-pool.ts:600-620` | `nt_chemical_pool.rs:228`（MAX_RUNTIME_CHEMICALS）、`nt_chemical_pool.rs:574`（bump） | 吸收，上限保留 |
| id 白名单（小写字母开头、a-z0-9_-、≤32） | `src/chemical-pool.ts:210-220` | `nt_chemical_pool.rs:574`（bump 内校验） | 吸收 |
| spec 校验（min<max、baseline 落在区间内、半衰期为正） | `src/chemical-pool.ts:231-248` | `nt_chemical_pool.rs:905`（parse_genome 逐条校验并跳过坏项） | 吸收 |
| 敏感度只放大**向上**的皮质醇 | `src/chemical-pool.ts:623-629` | `nt_chemical_pool.rs:574`（bump 的 sensitivity 分支） | 吸收 |
| 慢变量规则 stress / recover（两趟算：先衰减再套规则） | `src/chemical-pool.ts:48-84`、`src/chemical-pool.ts:639-700` | `nt_chemical_pool.rs:635`（decay） | 吸收 |
| 气质三参数区间 0.5–2.0（sensitivity / resilience / metabolism） | `src/chemistry-core.ts:45-60` | `nt_chemical_pool.rs:76`（Temperament 默认值 + 夹取） | 吸收 |

## §2 与来源实现的刻意差异

1. **衰减不夹 0–100**：来源的 `decayToward` 末尾统一 `clamp`；我方把夹取拆到
   `decay_toward_range`（`nt_chemical_pool.rs:59`）。原因：运行时自造物质的区间
   可能不是 0–100，统一夹取会把合法值压坏。单测 `decay_toward_baseline_after_one_half_life`
   与 `clamp_non_finite_goes_to_min` 分别钉住这两条。
2. **基因组键名容错**：来源是 JS 对象，键名 camelCase；我方 `parse_genome`
   先读 `halfLifeMinutes`（线格式），再回退 `half_life_minutes`（我方序列化）。
   外部输入不因大小写风格差异被判死。
3. **不做 I/O**：来源直接读 `genome.json` 与系统时钟；我方只收 `&str` 基因组
   与 `elapsed_ms`，落盘与计时留给调用方。内核层零 I/O 是本仓约束。

## §3 生产接线

- `CrystalCore::status()` 构造 `CrystalStatus.endocrine`（`mod.rs:431`），
  数据来自 `ChemicalPool::default_pool().baseline_readings()`（`nt_chemical_pool.rs:542`）；
- `CrystalStatus` 的 `Display` 打印读数（`mod.rs:484` 起）；
- 读数是否出现在状态摘要里由面片开关 `crystal.display.endocrine` 控制（默认 true）。

## 证据 / Evidence

- 源仓库与提交：https://github.com/mashangshui/digital-life-core/tree/02fdd9383314dd84705775e13c68963286301f4c
- 源文件：https://raw.githubusercontent.com/mashangshui/digital-life-core/02fdd9383314dd84705775e13c68963286301f4c/src/chemical-pool.ts
- 源文件：https://raw.githubusercontent.com/mashangshui/digital-life-core/02fdd9383314dd84705775e13c68963286301f4c/src/chemistry-core.ts
- 源基因组：https://raw.githubusercontent.com/mashangshui/digital-life-core/02fdd9383314dd84705775e13c68963286301f4c/genome.json
- 许可声明（README 第 9 行，MIT 文字声明）：https://raw.githubusercontent.com/mashangshui/digital-life-core/02fdd9383314dd84705775e13c68963286301f4c/README.md
- 许可文件缺失（四个路径 404，GitHub API license=null）：https://api.github.com/repos/mashangshui/digital-life-core
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_chemical_pool.rs:37（clamp，非有限值取下界）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_chemical_pool.rs:47（decay_toward 半衰期）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_chemical_pool.rs:228（MAX_RUNTIME_CHEMICALS = 12）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_chemical_pool.rs:574（bump：敏感度只放大向上皮质醇 + 运行时造物质）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_chemical_pool.rs:635（decay：两趟算 + 慢变量规则）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_chemical_pool.rs:905（parse_genome：逐条校验、坏项跳过）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs:431（CrystalStatus.endocrine 生产构造）
- 单测：`cargo test -p neotrix --lib -- nt_chemical_pool` ⇒ 11 passed（本窗 2026-10-29 实测）
