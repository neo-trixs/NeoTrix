# 本地大件存储正典（2026-10-28）

> 立规原因：同一天里，项目数据被临时放到 `~/Downloads/Neo/`，随后又全部搬回仓内。
> 教训是「归属」与「缓存」被混为一谈。本文件定义两者的边界，`.gitignore` 的
> `/.neotrix/archive/`、`/.neotrix/provenance/`、`/.neotrix/neobot-probe-bin-*/`
> 三条规则直接引用本文件作判据。

## 1. 判据

**项目数据只放项目目录。** 凡是 NeoTrix 自己产生的、删了就难以重建的东西
（权重、归档模型、扫描器二进制、探针二进制、评测产物），一律落在仓内，
并用 `.gitignore` 显式忽略，避免把大 blob 塞进 git 历史。

**工具缓存不搬。** 第三方工具按标准路径解析自己的缓存（`hf`/`transformers`
读 `~/.cache/huggingface`，`llama.cpp` 读 `~/.cache/llama.cpp`）。
把它们搬走等于让工具找不到缓存，属于错误优化，不是"整洁"。

**软链只能当别名，不能当归属。** 如果数据本体在仓外、`~/.cache` 只是软链，
那数据归属仍然是仓外，违反本判据。2026-10-28 已把这类软链全部去掉。

## 2. 路径表

| 路径 | 内容 | 是否被模型扫描 | git |
|---|---|---|---|
| `<repo>/models/<模型目录>/*.gguf` | 当前在用的权重 | 是（`scan_models` 下探一层） | 忽略（`models/*`） |
| `<repo>/models/selection_log.jsonl` | 选型决策审计（含 `pin` 字段） | 否 | 忽略（`models/*`） |
| `<repo>/models/quality_gates.json` | 质量否决登记表 | 否 | 忽略（`models/*`） |
| `<repo>/.neotrix/archive/models/*` | 归档权重（可逆保留，不参与选型） | 否 | 忽略 |
| `<repo>/.neotrix/provenance/` | 安全扫描器（gitleaks 等） | 否 | 忽略 |
| `<repo>/.neotrix/neobot-probe-bin-*/` | 真窗探针二进制 | 否 | 忽略 |
| `~/.cache/huggingface` | HF 下载缓存（工具缓存） | 否 | 不适用 |
| `~/.ollama/models{,/blobs}` | Ollama（若安装） | 是（搜索目录之一） | 不适用 |

归档权重为什么**不**放 `models/archive/`：`scan_models` 只下探一层，
`models/archive/<名>/x.gguf` 恰好扫不到，但这是**偶然性质**，不是契约。
把归档放到搜索根之外，扫不到才是**按设计**。

## 3. 选型与钉住

`select_best_model()` 的优先级（2026-10-28 起）：

1. `NEOTRIX_LLAMA_MODEL` 钉住：模型名精确匹配（大小写不敏感），或直接 `.gguf` 路径。
2. `NEOTRIX_ALLOW_UNVETTED=1`：绕过质量否决。
3. 体积降序 + 质量否决。

配置侧接线：`entry/brain.rs::ensure_provider_env_from_config()` 在本地 provider
（`llamacpp` / `local` / `lm-studio`）下把 `config.default_model` 翻译成
`NEOTRIX_LLAMA_MODEL`；环境变量已显式设置时不覆盖（运维可临时压过配置）。

审计：`models/selection_log.jsonl` 每条记录带 `pin` 字段（有钉住时），
可回查「这次到底按什么选的」。

## 4. 复算

```bash
# 搜索目录真源
grep -n 'fn model_search_dirs' -A30 crates/neotrix-neobot/src/nt_llama.rs

# 当前忽略规则
git check-ignore -v .neotrix/archive/models/* .neotrix/provenance/* .neotrix/neobot-probe-bin-*/*

# 仓内大件盘点
du -sh models .neotrix/archive .neotrix/provenance .neotrix/neobot-probe-bin-* 2>/dev/null

# 仓外不应再有 neotrix 数据
ls -la ~/.cache | grep -i neotrix || echo 'none'
```
