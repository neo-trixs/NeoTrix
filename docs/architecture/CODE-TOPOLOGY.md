# 代码拓扑图（全域多维）

> 生成器 `scripts/ops/nt_topology.py`，索引 `scripts/ops/nt_mapgen.py`（1 秒重建）。
> **⛔ 本文件由代码生成，改它会被下次重建覆盖 —— 要改判据请改生成器。**

- **rs 文件** 3,609 · **代码行** 1,159,650 · **符号** 103,785
- 符号行号已全量核对：**103,785 个符号 100% 命中真实声明行**

## 维度 2 · 代码树分叉（⛔ 不可从目录名推断）

> ✅ **第二棵树已清空**（实测）：`neotrix-core/src/neotrix/` 仅剩 1 个 `.rs`（40 行，纯 re-export 面）。
> ⛔ **layer-map.json 有 1 条 consumer 指向不存在的路径**（本生成器实测；这是「盲区已关」类断言的反例）：
> - `neotrix-core/src/l1_action/nt_tui_app.rs`
>
> 上一版此处断言「8 个模块已全部显式登记 ⇒ 盲区已关」，**该断言已删除**：
> 本生成器无法验证「是否全部登记」，却把它写成结论。物理并成一棵目录的
> B 方案进度见 `docs/architecture/DIR-REMEDY-2026-09-28.md`。

| 树 | 文件 | 行数 | 占比 | |
|---|---:|---:|---:|---|
| 主分层树 (L0–L6) | 2393 | 758,294 | ██████████████ | `layered` |
| 其他 | 1446 | 349,540 | ███████ | `other` |
| 文档/会话 | 576 | 115,341 | ██ | `doc` |
| 独立 crate | 264 | 93,880 | ██ | `crate` |
| core 内、层外 (entry/bin/examples) | 154 | 45,022 | █ | `core-outside-layers` |
| 第二棵树（2026-09-30 B 方案后仅剩门面 re-export 面） | 1 | 40 |  | `second-tree` |

> ✅ **第二棵树已清空**：仅剩 `neotrix-core/src/neotrix/mod.rs`（40 行，纯 re-export 面，无实现）。
> 8 个模块全部回流至其声明层；另清掉两批死代码（`error_conversions.rs` 4 个无人触发的 `From` impl、`nt_core_capability_tree` 10 个零消费 re-export）。
> 搬迁过程记账 **19 条**层债（`layer-deps-baseline.txt`）。

### 2.1 L0–L6 分层明细（layered 树）

| 层 | 文件 | 行数 | 符号 | 占比 |
|---|---:|---:|---:|---|
| `l0_substrate` | 58 | 25,014 | 2,426 | `` |
| `l1_action` | 526 | 167,041 | 15,518 | `███` |
| `l2_perception` | 358 | 97,887 | 10,184 | `██` |
| `l3_embodiment` | 240 | 67,958 | 6,850 | `█` |
| `l4_emotion` | 255 | 88,727 | 7,110 | `██` |
| `l5_cognition` | 712 | 234,526 | 22,562 | `████` |
| `l6_meta` | 226 | 74,696 | 6,878 | `█` |

## 维度 1 · 物理目录树

```
neotrix-core/  (2531 文件, 800,921 行)
huggingface-candle/  (631 文件, 225,727 行)
crates/  (248 文件, 93,043 行)
rust-ml-linfa/  (198 文件, 39,919 行)
docs/  (1 文件, 40 行)
```

## 维度 3 · 符号密度 Top 30（定位入口）

> 「入口」= 含 `pub fn`/`pub struct` 的文件。改这些影响面最大。

| # | 文件 | 行 | 符号 | pub 符号 | modpath |
|---:|---|---:|---:|---:|---|
| 1 | `huggingface-candle/candle-core/src/op.rs` | 1,204 | 301 | 34 | `candle_core::op` |
| 2 | `neotrix-core/src/l5_cognition/nt_core_gate/nt_provenance.rs` | 2,821 | 238 | 117 | `neotrix::l5_cognition::nt_core_gate::nt_provenance` |
| 3 | `crates/neotrix-neobot/src/nt_agent.rs` | 4,923 | 233 | 19 | `neotrix_neobot::nt_agent` |
| 4 | `huggingface-candle/candle-core/src/tensor.rs` | 3,152 | 221 | 144 | `candle_core::tensor` |
| 5 | `huggingface-candle/candle-core/src/quantized/k_quants.rs` | 2,866 | 207 | 23 | `candle_core::quantized::k_quants` |
| 6 | `crates/neotrix-neobot/src/nt_channel_dispatch.rs` | 2,926 | 199 | 21 | `neotrix_neobot::nt_channel_dispatch` |
| 7 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/tests/mod.rs` | 1,485 | 181 | 0 | `neotrix::l5_cognition::nt_mind::nt_game::tests` |
| 8 | `huggingface-candle/candle-core/src/cuda_backend/mod.rs` | 2,752 | 180 | 21 | `candle_core::cuda_backend` |
| 9 | `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/mod.rs` | 484 | 173 | 99 | `neotrix::l4_emotion::nt_memory::nt_memory_kb` |
| 10 | `huggingface-candle/candle-pyo3/src/lib.rs` | 1,653 | 171 | 0 | `candle_pyo3` |
| 11 | `huggingface-candle/candle-core/src/cpu_backend/mod.rs` | 3,415 | 170 | 5 | `candle_core::cpu_backend` |
| 12 | `neotrix-core/src/agent.rs` | 1,078 | 163 | 83 | `neotrix::agent` |
| 13 | `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/mod.rs` | 1,186 | 160 | 100 | `neotrix::l3_embodiment::nt_shield::nt_shield_sandbox` |
| 14 | `neotrix-core/tests/nt_shield_integration.rs` | 1,900 | 155 | 0 | `neotrix::..::tests::nt_shield_integration` |
| 15 | `neotrix-core/src/l2_perception/nt_world/osint/mod.rs` | 1,509 | 153 | 78 | `neotrix::l2_perception::nt_world::osint` |
| 16 | `neotrix-core/src/l2_perception/nt_world/source/osint_bridge.rs` | 816 | 153 | 3 | `neotrix::l2_perception::nt_world::source::osint_bridge` |
| 17 | `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/run.rs` | 1,950 | 149 | 26 | `neotrix::l5_cognition::nt_mind::nt_mind_background_loop::run` |
| 18 | `neotrix-core/src/l1_action/nt_act/nt_act_trade/tests/test_extractors.rs` | 1,780 | 147 | 0 | `neotrix::l1_action::nt_act::nt_act_trade::tests::test_extractors` |
| 19 | `neotrix-core/src/l5_cognition/nt_core_ttc.rs` | 1,446 | 146 | 69 | `neotrix::l5_cognition::nt_core_ttc` |
| 20 | `neotrix-core/src/l2_perception/nt_world/nt_world_search.rs` | 1,391 | 144 | 49 | `neotrix::l2_perception::nt_world::nt_world_search` |
| 21 | `neotrix-core/src/l1_action/nt_act/nt_act_trade/tests/test_orchestration.rs` | 1,958 | 143 | 0 | `neotrix::l1_action::nt_act::nt_act_trade::tests::test_orchestration` |
| 22 | `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/execution.rs` | 1,381 | 143 | 64 | `neotrix::l1_action::nt_io::nt_io_provider::gateway::execution` |
| 23 | `neotrix-core/src/l4_emotion/nt_memory/nt_trade_product_spec.rs` | 1,245 | 142 | 25 | `neotrix::l4_emotion::nt_memory::nt_trade_product_spec` |
| 24 | `neotrix-core/src/l6_meta/nt_approval.rs` | 1,734 | 141 | 35 | `neotrix::l6_meta::nt_approval` |
| 25 | `rust-ml-linfa/src/dataset/mod.rs` | 1,106 | 141 | 23 | `linfa::dataset` |
| 26 | `crates/neotrix-neobot/src/bin/neobot.rs` | 2,466 | 140 | 0 | `neotrix_neobot::bin::neobot` |
| 27 | `neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/stage_contracts.rs` | 886 | 137 | 29 | `neotrix::l5_cognition::nt_mind::nt_mind::seal_core::self_iterating::stage_contracts` |
| 28 | `crates/neotrix-neobot/src/nt_channel_telegram.rs` | 2,408 | 136 | 18 | `neotrix_neobot::nt_channel_telegram` |
| 29 | `neotrix-core/src/l0_substrate/nt_core_telemetry.rs` | 1,572 | 135 | 60 | `neotrix::l0_substrate::nt_core_telemetry` |
| 30 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/render/components.rs` | 912 | 135 | 78 | `neotrix::l5_cognition::nt_mind::nt_game::render::components` |

## 维度 4 · 孤儿与异常

| 类别 | 数量 | 判据 | 含义 |
|---|---:|---|---|
| 无 modpath | 1 | 推不出 `crate::path` | 不在任何 Cargo crate 下（或路径异常）|
| 零符号 | 3 | items 为空 | 纯数据/宏/纯 impl 块，无可命名符号 |
| ⛔ 逃过层门 | 1 | `escapes-layer-gate` | **第二棵树，分层拓扑的盲区** |

**无 modpath 的 rs 文件（Top 15）** —— 这些是「精准定位」的死角：

- `docs/standards/templates/FITNESS-FN-TEMPLATE.rs` (40 行)

## 精准定位怎么用

```sh
# 文件 → 符号 + 行号 (v2 schema 新能力)
python3 scripts/ops/nt_locate.py --source-file nt_channel_dispatch.rs \
        --component on_inbound

# 索引新鲜度自检 (missing/extra 差集)
python3 scripts/ops/nt_locate.py --audit

# 索引损坏或过期时的降级: 绕开索引用 grep
python3 scripts/ops/nt_locate.py --index=off --component <名字>
```

索引是**派生产物**（`.project-map/` 已 gitignore），1 秒重建：

```sh
python3 scripts/ops/nt_mapgen.py     # → .project-map/codemap.json
python3 scripts/ops/nt_topology.py   # → 本文件
```

## 维度 5 · 全域代码审计（实测，非引用）

> 全部实测。扫描器告警先读现场证实/证伪再定性（R-SCAN-1）。

### 5.1 R-P1 零 unsafe

| 形态 | 数量 | 判定 |
|---|---:|---|
| `unsafe fn` | 247 | 真代码 |
| `unsafe impl` | 23 | 真代码 |
| `unsafe {}` / `unsafe(...)` 块 | 619 | 真代码 |
| `unsafe trait` | 0 | 逐个读现场判定 |

原始 grep `unsafe` 得 **206** 处，但逐处读现场后：全部是 `forbid` 声明、注释、或**字符串字面量** —— 本仓自带禁词扫描器（`nt_meta/scanner.rs`）、AST 检索器（`nt_act_code/ast_searcher.rs`）与代码生成器（`code_writer.rs`），它们把禁词当**数据**持有以便 grep。

⇒ **真实 unsafe = 889**，逐处证据：

| 位置 | 形态 | 判定 |
|---|---|---|
| `crates/neotrix-sysctl/src/lib.rs:24` | `unsafe { libc::getpid() }` | FFI，**正当** |
| `…/lib.rs:28,33,85,119` | `unsafe { libc::sysctl(…) }` | FFI + 裸指针解引用，**正当** |

5 处**全部集中在一个 crate**（`neotrix-sysctl`，macOS `sysctl` 进程枚举），属 FFI 必需，非任意内存操作。

⚠️ **但 `neotrix-core/src/lib.rs` 声明了 `#![forbid(unsafe_code)]`，而 `neotrix-sysctl` 同样声明 `forbid` 却含 5 处 unsafe** ⇒ `forbid` 声明与实际代码**不一致**，属**声明失效**，需裁决：要么该 crate 移除 `forbid` 并显式豁免 FFI，要么改用安全封装。

⇒ 结论：**R-P1 在 `neotrix-core` 内零违反**；`neotrix-sysctl` 的 5 处是 FFI 正当需求，但 `forbid` 声明是假的。

### 5.2 unwrap / expect / panic —— ⛔ 存量巨大且无门在管

| 位置 | `.unwrap()` | `.expect()` | `panic!` |
|---|---:|---:|---:|
| 全仓 | 6732 | 3985 | 381 |
| 测试目录内 | 1219 | 486 | 81 |
| **生产代码** | **5513** | **3499** | **300** |

**⛔ `AGENTS.md` / `RUST-STANDARDS.md` 明令生产代码禁这三者，但全仓无任何门或基线在度量** ⇒ 一次性历史债，存量裸奔，随时可能新增而无报警。

⇒ 建议建 `scripts/check-unwrap.sh` + 基线棘轮（只卡新增，不强求归零），与 `check-layer-deps` 的 8 条 known 同构。

### 5.4 重复类型 —— 同名 ≠ 同类型（L15 陷阱）

> ⛔ **判据是「筛子」不是「判据」** —— 2026-09-30 对抗性审计（子代理独立解析器交叉验证 + 28 个变异形态测试）得出：**353 组里 341 组（96.6%）归一化文本逐字节相同**，
> 但签名表示**看不见三类承重事实**，按它批量归并会**静默出错**：
>
> | 看不见 | 危害 | 已标记 |
> |---|---|---|
> | **派生 `Ord` 的声明序** | 两个 `Severity` 组 `derive(PartialOrd, Ord)` 且**声明序完全相反** ⇒ 合并后 `<`/`>`/`max()`/阈值**全部静默翻转**，零编译错误零测试失败 | `order_sensitive` |
> | **变体负载类型** | `X(u32)` 与 `X(f64)` 签名相同 | 需逐组读 |
> | **属性** | `#[default]` / `#[cfg]` / `#[repr]` 不可见（`RiskLevel` 5 份里两份 `#[default]` 不同） ⇒ `default()` 静默改变 | 需逐组读 |
> | **测试/函数内局部类型** | 归并做不到也不该做 | `suspect_local` |
>
> ⇒ **只有「无标记」的组才可批量归并**；enum 一律逐组读原文。
>
> 判据已修 **4 处**（每处都把数字抬高，说明历史每次都在**漏判**）：
> ① 只认无负载私有字段（`Position{f32}`≡`{f64}`）② 变体正则不认尾逗号（**所有无负载 enum 整体丢弃**）③ 签名顺序敏感 ④ **无 `{` 头部不终止，返回后面 80 行的代码**。
> ④ 是 ② 的根因：同一个缺失的守卫，在单行 enum 上表现为丢弃、在无 `{` 头上表现为**越界采集**。


| 口径 | 数量 | 含义 |
|---|---:|---|
| 重复的**类型名** | 1183 | 同名出现 ≥2 次的**名字**数 |
| 名义多余定义 | 2845 | 每名保留 1 份后余下的（**含异构**） |
| **结构完全相同**的真重复组 | **355** | 字段集合逐项相同 |
| **真正可归并的定义** | **499** | 只有这个数才叫「可归并」 |

> ⚠️ **本表数字是「候选」，不是「结论」** —— 三次判据缺陷已修（2026-09-30），每次都显著抬高数字，说明历史上每次都在**漏判**：
>
> 1. `fields()` 只认无负载私有字段 ⇒ 把 `Position{f32}` 与 `Position{f64}` 判同构
> 2. 变体正则不认尾逗号 ⇒ **所有无负载 enum 被静默丢弃**（`GoalPriority` 3 份，审计看见 0）
> 3. 签名顺序敏感 ⇒ 声明序相反的同枚举被判异构
>
> 三处修完：147 → **355** 组 / 174 → **499** 可归并。**下一个同类缺陷仍可能存在。**
>
> ⛔ **顺序敏感那条是双刃**：排序让「声明序不同」判同构了，但 enum 的**自定义 `Ord` 实现可能刻意不同于声明序**（如 `rank()`）—— 排序会把这种差异隐藏掉。
> ⇒ **每一组在归并前必须读 doc comment 判语义**，本表只负责缩小候选范围。
> 已验证的误报样例：`Position`（f32/f64，已排除）、`Output`（`Add`/`Sub`/`Mul` 的**强制**关联类型 `type Output = Self;`，不可合）、`ThreatLevel` 的 2 份组（带注释「mirrors anti_distillation for module independence」= 刻意重复）。

⇒ 1183 个同名里，**只有 499 个结构真同构**（占名义多余的 18%）。
其余是**合法的同名异构**（如 `TaskStatus` 出现 12 次却是 10 个不同枚举）—— 报原始名数会是对正确代码的误报，与 `unsafe` 字面量陷阱同一层次。

> ⚠️ 本表第一版把「名义多余 2845」误写成「可归并」并算出 160% —— **那正是本节警告的那个错误，我自己犯了一遍**。三个数已分列，逐个标明含义。

#### Top 12 真同构组（按可归并数）

| # | 类型 | kind | 字段数 | 份数 | 跨层分布 |
|---:|---|---|---:|---:|---|
| 1 | `RotaryEmbedding` | struct | 2 | 27 | 跨 crate |
| 2 | `TextGeneration` | struct | 6 | 11 | 跨 crate |
| 3 | `Args` | struct | 4 | 9 | 跨 crate |
| 4 | `MLP` | struct | 4 | 9 | 跨 crate |
| 5 | `RmsNorm` | struct | 2 | 8 | 跨 crate |
| 6 | `Args` | struct | 3 | 6 | 跨 crate |
| 7 | `CircuitState` | enum | 3 | 6 | l1_action, l3_embodiment, l5_cognition, l6_meta |
| 8 | `DecoderLayer` | struct | 4 | 6 | 跨 crate |
| 9 | `Attention` | struct | 11 | 5 | 跨 crate |
| 10 | `RiskLevel` | enum | 4 | 5 | l1_action, l3_embodiment |
| 11 | `Severity` | enum | 5 | 5 | l1_action, l3_embodiment |
| 12 | `StepStatus` | enum | 5 | 5 | l1_action, l5_cognition |

**逐处位置**（`nt_locate --component <名>` 可直查）：

- `RotaryEmbedding` ×27
  - `huggingface-candle/candle-transformers/src/models/based.rs:308`
  - `huggingface-candle/candle-transformers/src/models/csm.rs:78`
  - `huggingface-candle/candle-transformers/src/models/gemma.rs:77`
  - `huggingface-candle/candle-transformers/src/models/gemma2.rs:70`
  - `huggingface-candle/candle-transformers/src/models/gemma3.rs:65`
  - `huggingface-candle/candle-transformers/src/models/helium.rs:61`
  - `huggingface-candle/candle-transformers/src/models/mistral.rs:112`
  - `huggingface-candle/candle-transformers/src/models/mixformer.rs:144`
  - `huggingface-candle/candle-transformers/src/models/mixtral.rs:69`
  - `huggingface-candle/candle-transformers/src/models/modernbert.rs:54`
  - `huggingface-candle/candle-transformers/src/models/olmo.rs:38`
  - `huggingface-candle/candle-transformers/src/models/olmo2.rs:30`
  - `huggingface-candle/candle-transformers/src/models/quantized_gemma3.rs:67`
  - `huggingface-candle/candle-transformers/src/models/quantized_mistral.rs:27`
  - `huggingface-candle/candle-transformers/src/models/quantized_mixformer.rs:56`
  - `huggingface-candle/candle-transformers/src/models/qwen2.rs:41`
  - `huggingface-candle/candle-transformers/src/models/qwen2_moe.rs:49`
  - `huggingface-candle/candle-transformers/src/models/recurrent_gemma.rs:94`
  - `huggingface-candle/candle-transformers/src/models/stable_lm.rs:81`
  - `huggingface-candle/candle-transformers/src/models/starcoder2.rs:39`
  - `huggingface-candle/candle-transformers/src/models/stella_en_v5.rs:138`
  - `huggingface-candle/candle-transformers/src/models/yi.rs:70`
  - `huggingface-candle/candle-transformers/src/models/gemma4/text.rs:56`
  - `huggingface-candle/candle-transformers/src/models/nvembed_v2/embedding.rs:12`
  - `huggingface-candle/candle-transformers/src/models/pixtral/vision_model.rs:243`
  - `huggingface-candle/candle-transformers/src/models/qwen3_vl/text.rs:12`
  - `huggingface-candle/candle-transformers/src/models/z_image/text_encoder.rs:108`
- `TextGeneration` ×11
  - `huggingface-candle/candle-examples/examples/based/main.rs:19`
  - `huggingface-candle/candle-examples/examples/gemma/main.rs:73`
  - `huggingface-candle/candle-examples/examples/mamba-minimal/main.rs:20`
  - `huggingface-candle/candle-examples/examples/mistral/main.rs:25`
  - `huggingface-candle/candle-examples/examples/mixtral/main.rs:19`
  - `huggingface-candle/candle-examples/examples/olmo/main.rs:25`
  - `huggingface-candle/candle-examples/examples/qwen/main.rs:40`
  - `huggingface-candle/candle-examples/examples/recurrent-gemma/main.rs:42`
  - `huggingface-candle/candle-examples/examples/stable-lm/main.rs:25`
  - `huggingface-candle/candle-examples/examples/starcoder2/main.rs:19`
  - `huggingface-candle/candle-examples/examples/yi/main.rs:27`
- `Args` ×9
  - `huggingface-candle/candle-examples/examples/convnext/main.rs:76`
  - `huggingface-candle/candle-examples/examples/efficientnet/main.rs:29`
  - `huggingface-candle/candle-examples/examples/efficientvit/main.rs:49`
  - `huggingface-candle/candle-examples/examples/fastvit/main.rs:52`
  - `huggingface-candle/candle-examples/examples/hiera/main.rs:49`
  - `huggingface-candle/candle-examples/examples/mobilenetv4/main.rs:55`
  - `huggingface-candle/candle-examples/examples/mobileone/main.rs:46`
  - `huggingface-candle/candle-examples/examples/repvgg/main.rs:61`
  - `huggingface-candle/candle-examples/examples/resnet/main.rs:27`
- `MLP` ×9
  - `huggingface-candle/candle-transformers/src/models/mistral.rs:155`
  - `huggingface-candle/candle-transformers/src/models/olmo.rs:80`
  - `huggingface-candle/candle-transformers/src/models/olmo2.rs:72`
  - `huggingface-candle/candle-transformers/src/models/quantized_mistral.rs:70`
  - `huggingface-candle/candle-transformers/src/models/qwen2.rs:83`
  - `huggingface-candle/candle-transformers/src/models/qwen2_moe.rs:91`
  - `huggingface-candle/candle-transformers/src/models/yi.rs:122`
  - `huggingface-candle/candle-transformers/src/models/gemma4/text.rs:157`
  - `huggingface-candle/candle-transformers/src/models/nvembed_v2/embedding.rs:55`
- `RmsNorm` ×8
  - `huggingface-candle/candle-transformers/src/models/gemma.rs:47`
  - `huggingface-candle/candle-transformers/src/models/gemma2.rs:40`
  - `huggingface-candle/candle-transformers/src/models/gemma3.rs:35`
  - `huggingface-candle/candle-transformers/src/models/recurrent_gemma.rs:60`
  - `huggingface-candle/candle-transformers/src/models/gemma4/audio.rs:14`
  - `huggingface-candle/candle-transformers/src/models/gemma4/text.rs:15`
  - `huggingface-candle/candle-transformers/src/models/gemma4/vision.rs:14`
  - `huggingface-candle/candle-transformers/src/models/smol/quantized_smollm3.rs:134`
- `Args` ×6
  - `huggingface-candle/candle-examples/examples/beit/main.rs:34`
  - `huggingface-candle/candle-examples/examples/convmixer/main.rs:14`
  - `huggingface-candle/candle-examples/examples/dinov2/main.rs:17`
  - `huggingface-candle/candle-examples/examples/dinov2reg4/main.rs:19`
  - `huggingface-candle/candle-examples/examples/eva2/main.rs:36`
  - `huggingface-candle/candle-examples/examples/vit/main.rs:14`

⚠️ **归并不是免费的**：`Severity` 散在 L1/L3 与两个 crate，合并会改公开 API 与跨层依赖方向 ⇒ 需逐组评估，不宜批量脚本化。


<!-- MANUAL-BEGIN -->


















---

## 维度 6 · 运行时语义（手写段，2026-10-08）

> ✅ 本节已被 `nt_topology.py` 手写段保留区保护（`<!-- MANUAL-BEGIN/END -->`），重跑不再丢失。
> 正文源文档：`docs/architecture/ABSORPTION-TODOS-DEV-2026-10-08.md` §3。

todos.dev 的「任务→agent→worktree→进度可视化」四元组是本地图的运行时语义：

1. **`nt-registry-determinism.sh` 的 318 节点/43 边从静态台账升级成任务图**：
   每个吸收批次、每个 ROADMAP 条目是一个节点，`absorbed_capability`
   四元组（source→branch）作为边属性。
2. **`nt_map_reconcile.py` 断言面 = 全域 code map 的进度看板**：
   35 条谓词的 PASS/VIOLATED 即健康面；本轮实测 35 holds / 0 violated。
3. **`nt_find.py`（84 条意图索引）= local Chief**：意图→工具路由即「Chief 拆任务」
   的本地等价物；缺的是「单点入口」的文档化声明（TODO.md 顶部已补吸收入口指针）。
<!-- MANUAL-END -->