# 吸收：`Leonxlnx/earshot` —— 编码 agent 的「耳朵」（音频证据 MCP · forge 自我聆听闭环 · kit 可复现音轨）（2026-10-19）

> **入参**：用户 URL —— `https://github.com/Leonxlnx/earshot/`
> **钉版**：main @ `925ebe56a1b755e5d354ab642bb8f344440cfa9c`（commits atom + `git ls-remote` 双证；2026-10-18T07:21:47Z）
> **许可**：MIT（raw LICENSE 实读，Copyright (c) 2026 Leon Lin；API `license=mit` 互证）
> **仓库面**：1210★ / 66 fork / Python（≥3.10）· 建于 2026-10-15（4 天龄）· 0.3.0（2026-10-18 发布）· topics：`ai-agents` `audio` `claude-code` `mcp` `sound-design`（API 实读）
> **取源**：零克隆（raw README/LICENSE/pyproject + commits atom + API 元数据）；本篇 ⛔ 未取逐字代码。

## 1 源面（是什么）

**Ears for coding agents** —— 把声音变成 agent 可推理的证据；本地 CPU；三面同源：CLI / Python API / **MCP 服务器（16 工具）**。

- **听见**：文字描述音频文件 · 与描述匹配度 · 长录音最佳时刻 · 真实录音 vs 代码合成 · 整片逐秒聆听转写 · 注解图 · 对专业发射片记分卡对比。
- **造声**：`forge` 在代码里造声并**自我聆听改进** · `fit` 把录音翻译成可变化的代码 · 0.3 音库（forge v2 183 音 + 15 个 CC0 fit + pluck）· `sfx` 单音 · `kit` 整片音轨包（init / render / check / audition）。
- `measure` / `sfx` / `kit` **不载模型**（无模型路径可跑）；CLAP + AST 模型按需（CLAP 快照 776MB；pin 到 safetensors 修订：CLAP `16c8cc3` / AST `f826b80`）。

## 2 机制清单（可移植判据）

| # | 机制 | 证据口径（atom 提交正文 / README / pyproject） |
|---|---|---|
| E1 | **模型装载三律** | 只从缓存本地快照装载（绝不静默下载）· **绝不设置/清除用户 HF 离线旗标**（只读）· 缺文件 = 报错点名（本地文件夹回归修复；44 快速测试挂假缓存 + 无网慢测） |
| E2 | **渲染保真对拍** | 音库 build 重渲染对拍：183/183 与交付 WAV 差 ≤1.2e-7，否则**拒建** |
| E3 | **可复现音轨锁** | `kit.lock.json` 按（音库条目 / 种子 / pitch / edits / max_s / sr / 版本）缓存每个 take 的实测 onset/peak/end/loudness；audit 不过 → 种子 +1000j 重掷；锁里没的旧文件被清除 |
| E4 | **生成自审** | 每次渲染跑 audit（pitch-glide 上升检测、叠加攻击/预扫启发，以「角色」为语境） |
| E5 | **用户品味 ≠ 全体指令** | 0.2.1 修正案：把「用户拒绝合成感音频」从工具描述/技能中移除、改中立测量口径；**跨面 deny-list 回归测试**（tool descriptions / INSTRUCTIONS / README / docs / skills / eval 结果） |
| E6 | **意图感知评分** | 合成本身不是缺陷：`--synth-intended`（MCP `synth_intended`）声明合成即意图，再裁 |
| E7 | **测量驱动选型** | 预设成员每角色附原因；替换以实测裁决（CLAP match / LUFS / click 落点按实测分音校准） |
| E8 | **指纹交付** | 每个 take 带 measured 指纹；盲测教训写进选择依据（「taps 与敲击铃读起来像真录音」） |
| E9 | **三面同源** | `cli.py` / `api.py` / `mcp_server.py` 同一引擎；MCP 16 工具（`sfx_list` / `sfx_render` / `kit_render` …） |

## 3 化为已有（NTS-B10.2）

| 上游 | 我方对应（实测面） | 判定 |
|---|---|---|
| 听觉域整体 | `plugins/skills/nt_multimodal`（Qwen-MM MCP 桥 = 媒体感知消费面）· neobot MCP 热插（`crates/neotrix-neobot/src/nt_mcp_bridge.rs`）· `nt_assembly_audit.rs`（mcp.json 配置漂移审计，B1 无 spawn 版） | **记录** —— 重评：出现音频证据需求时接线；路径 = mcp.json 登记 + assembly audit 自检 |
| E5 中立叙述纪律 | `nt_meta/scanner.rs`（禁词扫描器族）同律侧写 | **对照**（记录） |
| E3 锁文件纪律 | ADR-RUST-PYTHON-SEAM（`.done` 幂等）· OSC 2048B 预算（他窗 `07adf2ded`） | **同律确认** |
| E1 装载纪律 | `LOCAL-LLAMA-2026-09-28`（启动必带 `--ctx-size` 等） | **对照**（互补：本地模型装载防踩坑清单） |
| E2/E8 保真与指纹 | 本窗今日 mermaid 双渲染器对拍 26/26（`5bb6c72ad`） | **同律确认** |
| forge 自我聆听闭环 | `evolve-search` / `autoresearch`（变异 → 评估 → 保留） | **对照**（跨域同构） |

## 4 接线账

- **KB 收据**：`absorb-node --url` 写入 `external-absorption` 节点「Leonxlnx-earshot」+ smelt 收据 `smelt_node_1792416484_1`（written=1, conf=1.00；同秒双写致键相同，两节点均已入 nodes 表）。
- **台账**：`repos.csv` / `LICENSES.md` 各一行（随本件同批提交）。
- ⛔ 不新增 TODO（无即时落点；接线路径与重评条件见 §3）。
- **未实测**：未本地安装（torch CPU + CLAP 权重 776MB 成本高）；装载/离线行为以 atom 提交正文为据。

## 5 未核 / 重评条件

- **未核**：`skills/earshot` 与 `skills/real-sound` 技能全文 · `docs/{SFX,FIT,INTEGRATION}.md` 全文 · `mcp_server.py` 16 工具逐项 · 真机安装运行。
- **重评条件**：任一出现 → (i) 音频证据类 agent 任务（视频配音、发布片验收）；(ii) NeoTrix 感官桥扩张（MCP 感知域）；(iii) 需要「生成物可复现锁」（kit.lock 模式）的任何域。
