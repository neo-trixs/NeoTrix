# 吸收批次：OPF / 本地模型网关（JEPA-Anything + magpie）— 2026-10-11

> 五段式：信号初筛 → 零克隆取源 → 熔炼成束 → **化为已有** → 落账。
> 本批结论：**2 源均 MIT；一处结构性同构早已达成，一处已落成晶体插件；
> N6.3 协议翻译网关按主人裁决「不开」。本批不新增任何外部依赖。**

## 1. 来源核实（B10.4：记录真伪是唯一硬停）

| 仓 | 许可 | 实现源码在仓内？ | 核实路径 |
|---|---|---|---|
| `Gen-Verse/JEPA-Anything` | **MIT**（`LICENSE` 200） | ✅ Python（`jepa-anything-core/pyproject.toml` 200） | `raw.githubusercontent.com`（主路径，非 API） |
| `yeti/magpie` | **MIT**（`LICENSE` 200） | ⛔ **否** —— 仓内仅 `CLAUDE.md`；`package.json` / `gateway/package.json` / `src/index.ts` / `site/package.json` **全部 404**（二进制走独立仓 `magpie-releases`） | 同上 |

⛔ **magpie 无可抄的源码**。它仓库里只有使用说明，实现不在本仓 ——
「照抄源码」在这条上**物理上不成立**，只能取其**设计主张**。

## 2. 熔炼成束

- **JEPA-Anything 的核心主张**：以 **Orthogonal Predictive Factorization (OPF)**
  取代单体 target 表征 —— 隐状态拆成互补预测因子、各走独立预测通路、再重组成完整状态。
- **magpie 的核心主张**："every agent's model, one place" —— 一个本地网关统一服务多个
  agent，一个模型清单，配额耗尽时路由组静默切到下一个账号/模型。

## 3. ⭐ 化为已有（逐条比对本仓真实实现，非凭印象）

### ① OPF —— **结构性同构早已达成**

| | NeoTrix 现有 |
|---|---|
| 因子分解 | `nt_world_jepa.rs::FactoredPredictor { latent_dim, factors: Vec<FactorSpec> }`（「覆盖 `[0, latent_dim)`，互不重叠」） |
| 确定性 OPF 基线 | `with_factored(latent_dim, n_factors)`，文档原话「带确定性 **OPF 基线**的构造」；`predict` 返回「OPF 基线 `(预测, 能量)`」 |
| 诚实声明 | 「这是**未训练占位**，不是学到的 —— 训练后整块替换」；`predict` 在 dim=0 时 `Err(JEPA_NOT_WIRED)`；`encode` 标注「无训练编码器时 encode ≡ 因子投影」 |

⇒ **唯一真缺口 = 训练路径**。JEPA-Anything 的 `pyproject.toml`：
`dependencies = ["torch>=2.1"]`。

⛔ **该缺口在既定约束下不可补**：主人 2026-10-10 明确「**不进行外部依赖**」。
引入 PyTorch 即违反该约束。故本项**结项为「已评估、不可补」**，不再投入。

> 📌 **顺带记为无主事项**：`FactoredPredictor` 注释说「训练后整块替换」，
> 但**替换口子在哪、由谁填，当前无主**。若哪天真要训练路径，那是独立议题，
> 且要先解决「是否接受重型训练依赖」这个前提。

### ② 本地模型网关 —— **真缺口已定位并补上**

`neotrix capabilities` 实测（补前）：列得出 `trade_kb` / `genoffice` /
`nt_hf_bridge` / `nt_jev_agentjev`，**唯独列不出本机本地模型**。
而本机同时具备：`models/` 权重（`LOCAL-LLAMA-2026-09-28.md` 记录 12.2 GB / 157 文件，
现 3 个模型目录）、`llama_process.rs::model_search_dirs()` 完整搜索路径、
`config.toml` 的 `provider = "llamacpp"`。
⇒ **「模型在跑、能力视图看不见」** —— operator 靠 `capabilities` 判断这台机器能干什么时
得到的是不完整真相。这正是 magpie 核心主张在 NeoTrix 的对应物。

**处置**（`71df5daec`）：新增晶体插件 `nt_local_model`
- 只读探测：权重在不在、解析出哪些模型目录、多少 gguf、总容量、搜索路径按
  `LOCAL-LLAMA` **同一优先级**展开（`NEOTRIX_MODEL_DIRS` → `CARGO_MANIFEST_DIR/../models`
  → `models` → `$HOME/.cache/neotrix/models`，去重保序）
- ⛔ 不启动 llama.cpp、不推理、不下载、不改任何启动 flag
- ⛔ **不声称已验证可推理**：`--jinja` / `--reasoning off` / `--ctx-size` 显式 /
  `--no-prefill-assistant` 任缺一条都会「装完开不了话」，而那四条真源在
  `llama_process.rs` 与 `LOCAL-LLAMA-2026-09-28.md`。插件只报到「权重可发现」，
  summary 明写免责
- ⛔ **不复制 `LOCAL-LLAMA` 的知识** —— 复制即制造第二个会漂移的真源

实测：`crystal plugins` 现已含 `nt_local_model`。

### ③ magpie 的网关/路由能力 —— **早已在仓，且注释自称对齐**

| magpie 主张 | NeoTrix 现有 |
|---|---|
| 多 agent 共用一个本地网关 | `nt_gateway` 已分发 `POST /v1/chat/completions`（OpenAI 形）、`/v1/messages`（Anthropic 形）、`/v1/responses`（OpenAI Respons 形）、`/v1/embeddings`（本地确定性 hash） |
| 配额耗尽切下一个账号 | `nt_routing`：`order`/`rotate`/`usage` 三档挑选 + 可重试失败，注释原话「对齐 **Magpie** routing group」 |
| per-client key + 日/周/月限额 | `quota_limits` 表（N6.1 P0 已落地）+ 本轮 N6.1 P1 只读探针（`300207d1c`） |

⇒ **网关与路由不是缺口**，缺口只在「没登记为能力」，已由 ② 补上。

## 4. ⛔ N6.3 协议翻译网关：按主人裁决「不开」

TODO 原条目：`N6.3 · 本地协议翻译网关（N5-1，独立大件，单开窗口 · 设计已就绪，待主人拍依赖口径）`。
主人 2026-10-11 裁决 **不开**。原条目保留不动，仅在此记录裁决与理由，
避免下一窗把它当成「漏做的事」重新排期。

## 5. 落账产物

| 文件 | 动作 |
|---|---|
| `nt_crystal_core/plugins/nt_local_model.rs` | **增** —— 本地模型池能力插件（`71df5daec`） |
| 本文件 | **增** —— 批次记录 |

**本批零新增外部依赖**（无新 crate、无 npm、无 PyTorch、无 MCP 注册外部服务）。

## 6. 复核

```bash
curl -sS -o /dev/null -w '%{http_code}\n' https://raw.githubusercontent.com/Gen-Verse/JEPA-Anything/main/LICENSE   # 200
curl -sS -o /dev/null -w '%{http_code}\n' https://raw.githubusercontent.com/yetone/magpie/main/package.json        # 404 ⇒ 无源码
curl -sS https://raw.githubusercontent.com/yetone/magpie/main/jepa-anything-core/pyproject.toml 2>/dev/null | grep dependencies
./target/debug/neotrix capabilities | tail -1        # crystal plugins: … nt_local_model
rg -n 'OPF' neotrix-core/src/l2_perception/nt_world/nt_world_jepa.rs
```

⚠️ 行号与计数仅本次取证用；长期引用请按符号名（`FactoredPredictor` / `NtLocalModel`）。
