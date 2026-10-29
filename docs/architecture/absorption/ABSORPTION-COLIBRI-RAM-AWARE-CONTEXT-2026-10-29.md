# ABSORPTION — colibri：把「先量内存再动窗口」熔进动态上下文（2026-10-29）

> 入参：裸 URL `https://github.com/JustVugg/colibri`（NTS-B10.1 URL-only 等价入参）。
> 动机（本窗任务）：动态上下文窗口要做到「对话不因 `context_length_exceeded` 中断」。
> 扩窗 = 重启 `llama-server`。**一次注定失败的扩窗比不扩窗更糟**：原窗口 + 出口压缩还能
> 继续跑，失败的重启会把正在服务的进程杀掉再回滚 ⇒ 用户看到的就是中断。
> 本档吸收的正是 colibri 在这件事上的工程纪律，⛔ 不吸收其 MoE/流式专家实现。

## §0 许可与来源真伪（B10.4：记录真伪是唯一硬停）

| 项 | 实测值（本窗现取） |
|---|---|
| LICENSE | **Apache-2.0**（`raw.githubusercontent.com/JustVugg/colibri/main/LICENSE` 全文可读，非 API） |
| NOTICE | `Copyright 2026 Vincenzo Fornaro`，Apache-2.0，另列第三方（`antirez/ds4` + ggml，MIT） |
| HEAD | `git ls-remote` → `e0db083cdc9e563e0766cc6fc661ef23c32298e0` |
| 取码方式 | 逐字节读 `c/colibri.c`（820,461 B / 14,149 行）到本地临时文件后 `rg` 定位 |
| 许可结论 | Apache-2.0 → **允许吸收方法学**；本窗仍**不搬代码**（C → Rust 重写属再实现，且我方判据口径不同），只取**纪律形状**并署名 |

一句话：**它证明的不是「大模型能装进小内存」，而是「任何拿内存做决策之前，必须先量、量不到必须喊」。**

## §1 熔炼的三条判据（外部证据 → 我方落点）

### 1.1 「量可回收的，不是总量的」—— 扩窗前先测可用内存

上游证据（`c/colibri.c`，本窗读原文）：
- `cap_for_ram()` 在 `ram_gb<=0` 时取 `ram_gb = g_mem_avail_boot*0.88`，注释写明该值是
  **「misurata PRIMA del load」**（载入**前**实测，已常驻的部分下面另扣，不重复计）——
  colibri_c.c:11790。
- 判据不假装与「总量」等价：它用 **MemAvailable**（OS 口径的可分配量），并在
  `ram_gb<4` 时**打出 stderr 一句** "MemAvailable is unreadable or too low; assuming 8 GB"
  —— colibri_c.c:11792。

我方落点（file:line，本窗现查）：
- 落点 crates/neotrix-neobot/src/nt_llama.rs:540 —— `HardwareProfile::reclaimable_ram_gb()`：
  `vm_stat` 的 free + inactive + speculative 页 × 页大小 ⇒ **可回收** GiB；读不到 ⇒ `None`
  （**不兜底成一个数**：兜底会把「不知道」伪装成「够」，比 None 危险）。
- 落点 crates/neotrix-neobot/src/nt_llama.rs:154 —— `ctx_grow_fits_memory()`：
  纯函数，判据用**增量**（`target − current`）而不是 `target` 全量。理由：KV 已分配部分
  不会重新要；按全量判会把「49152→57344」这种小步扩窗误拒（本窗实测这条误拒过一次，见 §2）。
- 落点 crates/neotrix-neobot/src/nt_llama.rs:1790 —— `LlamaProcessManager::grow_ctx_for_request()`
  在真正 `adjust_ctx()`（= 重启）之前调用该判据；判不过 ⇒ **不扩**，日志一句「交给出口压缩」。
- 口径同源：我方既有门 `plugins/scripts/ops/nt_mem_gate.sh`（free+inactive+speculative）——
  三档相加这一点在 2026-09-30 已因「只读 free ⇒ 门恒 BLOCKED」被修过一次，本窗复用同一口径，
  ⛔ 不新造第二份内存判据。

### 1.2 「兜底必须喊出来」—— 静默默认值会让下一个读数的人上当

上游证据：
- `cap_for_ram()` 兜底 8 GB 时 `fprintf(stderr, "…unreadable or too low; assuming 8 GB")` ——
  colibri_c.c:11792；
- `rss_guard()` 的容忍度写成 `lim*1.02+0.3`（2% + 300MB）并在超限时**主动逐出**专家缓存，
  而不是任由 OOM killer 处理 —— colibri_c.c:9805。

我方落点：
- 落点 crates/neotrix-neobot/src/nt_llama.rs:526 —— `detect_ram_gb()` 读不到 `hw.memsize` 时
  仍兜底 16 GB，但**新增 `log::warn!("[llama] hw.memsize unreadable; assuming 16 GB …")`**。
  改前是静默 `16`（所有内存推导建立在一个没人知道的猜测上）。
- 落点 crates/neotrix-neobot/src/nt_llama.rs:1209 —— `largest_affordable_ctx()` 收到非有限值
  ⇒ `log::warn!` 一句「RAM budget unreadable … booting at the floor」，而不是默默按 0 处理。
- 落点 crates/neotrix-neobot/src/nt_llama.rs:1790 之后的 `room.is_none()` 分支：无证据时
  **放行但如实记**「grow without memory evidence (vm_stat unreadable)」——
  一台取不到 `vm_stat` 的机器不该因此永久停在收缩档。

### 1.3 「峰值占用要按最大瞬时算」—— 长窗口的隐性大块

上游证据（本窗最有价值的一条，因为它记录了一个**它自己踩过的坑**）：
- 注释 `#768`：one-shot `kvb_all` 缓冲在 **ctx 262144 时需要 30.1 GB**，而 `cap_for_ram`
  把它**永久预留**（尽管它只在 prefill 期间存在）⇒ 饿死专家缓存，吞吐从
  **5.46 tok/s 掉到 0.86 tok/s**；修法是超过 `KVB_FLASH_MB` 改为 tiling（峰值降到
  「tile + 每 (row,head) 2 个 float」）—— colibri_c.c:5146-5158。

我方吸收为**判据边界**（不是性能改造 —— 我方不做 prefill 内核）：
- 「窗口 × 每 token KV」不是长上下文的**全部**峰值：还有随 ctx 线性增长的瞬时缓冲。
  因此落点 crates/neotrix-neobot/src/nt_llama.rs:154 的判据明确定位为**粗判**（够不够得着
  一档），并且把 `None`/无证据一律朝「不阻断服务」的方向回落，⛔ 不假装它是精确预算。
- 文档化在落点 crates/neotrix-neobot/src/nt_llama.rs:1381 的 ctx 预算注释块：
  口径是「相对比较」，不做绝对承诺（与 §17.11 取证粒度纪律一致：证据粒度=结论粒度）。

## §2 本窗实证（改前 vs 改后）

| 判据 | 改前 | 改后（实测） |
|---|---|---|
| 扩窗前是否量内存 | 否（直接重启，失败才回滚） | `ctx_grow_fits_memory` 先判，不过则不重启 |
| 读不到内存 | 静默 `16` | `log::warn!` 留痕（1.2 两条） |
| 增量 vs 全量 | —— | 单测锁定：`57344←49152 @0.5GB` 放行；`65536←49152 @0.5GB` 拒绝 |
| 首版页大小解析 | **写错**：按 `Page size` 开头的键值行取 ⇒ 恒 `None` | 按实测首行 `Mach Virtual Memory Statistics: (page size of 16384 bytes)` 取括号内数字 |

第 4 行是本窗真实翻车并当场改回的记录：判据写完没跑真格式（`parse_vm_stat_page_size`，crates/neotrix-neobot/src/nt_llama.rs:130）就报「可用」，正是 R-GRAN
「手推 ≠ 实证」。`vm_stat` 现跑一次拿到首行原文，才把解析改对，并加
`vm_stat_page_size_parses_the_measured_format` 把格式钉住。

测试证据：`cargo test -p neotrix-neobot --lib nt_llama` = **41 passed / 0 failed**
（含 `grow_gate_uses_delta_not_absolute_and_never_refuses_without_evidence`、
`vm_stat_page_size_parses_the_measured_format`、`reclaimable_ram_is_plausible_or_none_never_negative`
—— 后者**不断言本机具体值**，只锁「>0、<4096、不超过总量」的关系，避免换机漂移）。

## §3 不吸收什么（写清楚，防止后来者误搬）

- ⛔ **MoE 专家流式加载 / SSD 常驻划分**：我方本地推理走 llama.cpp，不由我实现权重调度；
  已有的 `ssd_offload`（`--no-mmap`，Edge0 吸收）覆盖同一需求，不再造第二套。
- ⛔ **其 KV tiling / flash-softmax 内核**：C 实现，且属推理引擎内部，我方不接管 llama.cpp 内核。
- ⛔ **`rss_guard` 的主动逐出**：我方没有可逐出的专家缓存；对应物是「收缩一档窗口」，
  已实现于 `LlamaProcessManager::shrink_ctx_once()`（落点 crates/neotrix-neobot/src/nt_llama.rs:1777）。
- ⛔ 不引用其 README 的性能数字作为我方依据（不同模型/不同引擎，不可比）。

## 证据 / Evidence

- 上游：https://github.com/JustVugg/colibri （HEAD `e0db083`，Apache-2.0，NOTICE `Copyright 2026 Vincenzo Fornaro`）
  - c/colibri.c:11790（`ram_gb = g_mem_avail_boot*0.88`，载入前实测）
  - c/colibri.c:11792（unreadable ⇒ stderr 留痕 + 兜底 8GB）
  - c/colibri.c:9805（`rss <= lim*1.02+0.3` 容忍度 + 主动逐出）
  - c/colibri.c:5146-5158（#768：ctx 262144 的 30.1 GB 瞬时缓冲 ⇒ 5.46→0.86 tok/s）
  - c/colibri.c:11780（`cap_for_ram` 本体）
- 我方落点（本窗 `rg -n` 现查）：
  - crates/neotrix-neobot/src/nt_llama.rs:130 · 154 · 526 · 540 · 1209 · 1381 · 1777 · 1790
  - plugins/scripts/ops/nt_mem_gate.sh:12-20（同一 avail 口径的既有门，非本窗新增）
- 落点文件存在性：以上路径本窗均实测存在；行号取自 2026-10-29 工作树（引用一律**按符号名**，
  行号仅供当次定位）。
