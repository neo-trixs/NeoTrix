# DSH 完整替换路线图 — 设计（2026-10-13）

> **本文只做阶段二（脱 DSH）的路线与门禁，不含实现。**
> 阶段一（M1–M4：借 DSH 的壳把 nth 的脑装进去）已封顶，见
> `NTH-DSH-INVERSION-2026-10-12.md` §6 及本轮提交
>（nth 侧 `e0e567287`、`65aa9d9b2`；桌面侧 `a6712f5`、`c44c968`、`524b59e`；
> 双半 E2E + Rust 客户端 live 字节证据齐）。
> 本文回答：**壳一层层换成 nth 自己的顺序、每层的等价门、回滚开关**。
>
> ⛔ 取证纪律同正典：结论带 `文件:行`，区分**活路径**与**仅导出/声明**。
> 2026-10-13 双仓实测清单为依据（DSH 7 面 / nth 7 面，要点见 §1–§2，明细备查会话记录）。
> 未复核的一律是推测，动手前必须重验——两仓都有他窗 WIP，任何“现状”都可能过期。

---

## 0. 一句话与非目标

- **一句话**：阶段一证明了“nth 决策 + DSH 干活”；阶段二按**依赖与风险排序**逐层摘除 DSH，
  每层都是“先有 nth 自有实现 + 等价门，再切默认”，**不允许先关后补**。
- **非目标**：重写桌面壳的已有价值（更新/safe-mode/repair-agent/移动配对/office-ppt/
  desktop-control 是桌面资产，不是 DSH，还在 R6 之后保留）；语义向量记忆（增强项，非 parity，
  归 D6 推迟）；重造 cordis loader（归 D2，默认不做）。

---

## 1. DSH 待替换面（7 面，每面一句话 + 成本锚点）

| # | 面 | 实质 | 替换成本锚点 |
|---|---|---|---|
| S1 | Electron 壳 | 窗口/托盘/菜单/更新/开屏/locale/GPU/safe-mode（`neobot-dsh/src/main/index.ts:981/965/1208/2525` 等，活） | 中：标准 Electron 工程，但更新源/skip、gpu-fallback、launch-root 等落盘契约（`userData/*.json`）必须逐位保留 |
| S2 | Harness 运行时 | profile 维护 + pnpm 安装 + patch 三层叠加 + 端口预留 + `?token→cookie` 握手 + 日志桥（`src/main/runtime/harness-runtime.ts:49/502`，活） | **最高之一**：叠加顺序即语义，重放稍错是“慢启动而非报错”，只能靠等价门锁，不能靠 code review |
| S3 | Web 前端 | 聊天/边栏/设置/workbench/主题/HMR——**实体在 170+ 上游 `dsh-client-ui-*` 包**，桌面只占槽位+品牌（`packages/dsh-desktop-client-ui`，活） | **最高**：去壳 = 重写整个对话 UI；UI 栈选型（D1）是全路线最大成本项 |
| S4 | 插件系统 | cordis loader + 三层 patch（root/market/用户）+ dshmarket + 预设迁移；能力唯一接缝 `ctx.connection.fetch.register`（`packages/neobot-dsh-capabilities/index.js:171`，活） | 高：能力声明散在各包，无中央注册表可抄，只能逐包 grep 重建，遗漏即静默失效 |
| S5 | 模型与循环 | `llm-pi-ai` providers 桥（M3-a）、`dsh-agent-loop` 整轮委托（M3-b，已 patch） | 低（已摘）：M3-a/M3-b 后循环与推理归属已是 nth，R1 只做收口 |
| S6 | 持久化 | `DSH_HOME` 布局（settings/credentials/docs/sessions/storages/workspace.json，由 Harness 读写；`src/main/index.ts:760` 定根，活）+ 桌面私有文件（agent-presets/desktop-storage/control-ledger 等 10+，活） | 中：读 map 已清（`state/web-home-import.ts:26-41`），写侧迁移是 R3 主体 |
| S7 | 操控与周边 | desktop-control（loopback 单 token，`desktop-control/server.ts:65`，活）、移动配对、repair-agent、office/ppt runtime | **不替换**：桌面资产，R6 后保留；唯一工作是“去 DSH 依赖”（如 office skills 经 workspace 插件挂载的改道） |

---

## 2. nth 可承接的家底（7 面，每面一句话 + 缺口）

| # | 面 | 现状 | 缺口（替换前必须补） |
|---|---|---|---|
| N1 | 对话循环 | `run_local_turn` 五入口 + 取消/租约（`nt_agent.rs:398-555`，活） | 会话级租约/超时抢占无，只有步间轮询（R1 不堵，R4 之前补齐取消语义对齐） |
| N2 | HTTP 面 | 7 路由 + 真 SSE×2（`nt_gateway/mod.rs:83-105`，活） | **零鉴权**（`Bearer/Authorization` 零命中，复验过）——R0 必补，否则替换即越权 |
| N3 | 模型引擎 | Echo/Cli/Opencode/Http + provider/路由组/quota（活）；无 DshEngine（DSH 只以工具出现） | 长流中游失败无续跑（`nt_routing.rs:259`）；vision/tools 按模型诚实拒是优点，保持 |
| N4 | 工具与契约 | `TOOL_ROUTES` 18 名 + 双注册 + 审计/outbox（活）；DSH 仅 `file.read/write` 契约化 | 其余 DSH 能力无契约即 fail-closed（R2 逐个契约化 + 自有实现） |
| N5 | 会话与持久化 | 单 SQLite ~20 表 + 每域 CLI（活）；记忆 = `MEMORY.md`（`nt_memory.rs:6`） | 无向量检索（D6 推迟，不堵 parity）；会话导入工具 R3 做 |
| N6 | 交互面 | **无**：`apps/` 为空（复验过），无 Tauri/Web/TUI 依赖（复验过），只有 headless CLI + telegram/wecom 渠道 | **壳从零起**（R4 主体；`workspace/panel` 只是 Rust 地基） |
| N7 | 多模态与文件 | 图魔数门/PDF 原生坐标/Qwen-MM 外挂/自有 jail 文件（活）；embeddings = 词法 hash 非语义（复验语义） | 真 OCR/语义检索无（外补或扩契约，不堵 parity，先诚实拒） |

---

## 3. 替换总序（依赖 × 风险，每步可跑可退）

```
R0 地基（无行为变化）→ R1 推理收口 → R2 能力 → R3 持久化 → R4 前端 → R5 运行时退役 → R6 收尾
```

**为什么是这个序**（正典“依赖倒着摘”的细化；相邻不可对调的理由）：

- **R0 先行**：R1–R5 全部依赖“鉴权 + 等价门 + 数据 map”三件套；R0 零行为变化，随时可合。
- **R1 在 R2 前**：能力调用发生在轮内，轮的审计/预算归属必须先是 nth 的（M3-a 已大半，R1 只做收口：长流续跑 + 取消语义对齐 + “100% 轮经 nth 引擎”审计证据）。
- **R2 在 R3 前**：会话迁移（R3）要先知道会话操作语义（R2 把 `session.*` 契约化）；否则迁移的是“看不懂的字节”。
- **R3 在 R4 前**：新 UI（R4）第一天就要读写会话/设置，底座必须是 nth store；不能让新 UI 先接 DSH 再迁一次。
- **R4 在 R5 前**：Harness 退役（R5）的前提是“没有任何 UI 表面再向它发请求”；R4 切流完成是 R5 的入口条件。
- **R6 最后**：删 harness 拉起/loop/UI 包，保留桌面壳价值；DSH 进程与 `dsh-*` 运行时依赖清零是出口判据。

---

## 4. 各阶段卡（目标 / 入口 / 出口门 / 回滚）

通用门（每阶段出口必备，复用本仓纪律）：**G-UNIT**（干净检出 `cargo xl` + 桌面全量绿）
**G-MUT**（新门配 `--selftest` 双态夹具 + 变异见红）**G-LIVE**（凡动传输/鉴权，字节回执 +
token 卫生）**G-DOOR**（§5 等价门）**G-ROLLBACK**（开关双向实测：关→开→关不断流）
**G-NO-REGRESS**（DSH 全量 + 桌面 targeted 绿）。

- **R0 地基**：目标＝网关鉴权（推荐 D4-B：0600 Bearer 文件，与 M4 连接文件同律）+
  等价门框架（§5）+ `DSH_HOME` 只读 map 落文档。入口：无。出口：未鉴权请求 401（变异：摘鉴权即红）；
  门框架能录 DSH 行为。回滚：纯加法，无需开关。
- **R1 推理收口**：目标＝引擎 parity（长流续跑、取消对齐）+ 审计证“100% 轮经 nth”。
  入口：R0 出口。出口：审计查询语句 + 7 天窗口数据（或等效回放）；`llm-pi-ai` 桥**保留**
  （R4 前不拆，M3-a 是生命线）。回滚：`NEOBOT_NTH_DRIVER` 关即回 DSH 全栈（M4 已验证）。
- **R2 能力**：目标＝按使用频率逐个契约化（`workspace.*` → `session.*` 读 → 写）+
  nth 自有实现（已有 read/write/edit + ChangeSink）优先，DSH 适配器兜底；默认翻转为
  “nth 主、DSH 备”。入口：R0 门框架 + R1 审计。出口：每能力一扇等价门（字节 + 错误形全对）；
  缺契约的调用仍 fail-closed（禁含糊降级）。回滚：逐能力的 `NEOBOT_CAP_<name>=dsh` 开关。
- **R3 持久化**：目标＝copy-out 迁移工具（docs/sessions/storages → nth SQLite；settings/credentials
  显式确认后导入；**永不动 DSH_HOME 原位**）+ 桌面私有文件不动。入口：R2（会话语义已懂）。
  出口：迁移 dry-run 报告 + 会话回放一致（抽样字节比对）；默认 D3-B（新起 + 按需导入）。
  回滚：DSH_HOME 原样即回滚（未动过）；nth 侧删库即退。
- **R4 前端**：目标＝新交互壳，分四刀——R4a 只读伴侣（看会话/审计，不可发言，最快拿到
  用户反馈）→ R4b 聊天（发一轮 + 流式 + 取消）→ R4c 设置/workbench parity → R4d 切流
  （默认 UI 翻转，DSH 前端保留 1 个版本作逃生舱）。入口：**D1 选型 + R1–R3 出口**。
  出口：每刀一扇 UI 等价门（录屏级用例：同一操作双 UI 结果一致）+ 真机验收。
  回滚：启动 flag 切回 DSH 前端（逃生舱保留到 R5 后）。
- **R5 运行时退役**：目标＝Harness 不再被拉起；cordis/market/plugin 按 D2 裁定
  （默认 D2-A：钉死 DSH 版本作 legacy 能力包，只收安全补丁）。入口：R4d（零 UI 请求打到
  Harness，审计为证）+ R2（零能力调用走 cordis）。出口：连续 1 个版本无 Harness 进程；
  `pnpm install` profile 链路删除。回滚：legacy 包 + 拉起开关保留 1 个版本。
- **R6 收尾**：目标＝删 harness/loop/UI 包与 `dsh-*` 运行时依赖；保留 S7 全体 +
  更新/safe-mode/repair-agent/移动配对/agent-presets。出口：`node_modules` 无 `dsh-*`；
  安装包体积/启动时间不劣化；全量绿。回滚：版本回退（此步无开关，靠发版）。

---

## 5. 等价能力门框架（R0 交付、R1–R4 共用）

- **录制**：在 DSH 侧录“输入 → 输出字节 + 错误形”（ Nangate：利用现有审计/Harness 日志，
  不侵入 DSH 源码；录制夹具进仓，版本化）。
- **回放**：同一输入打 nth 实现，断言**字节一致 + 错误形一致**（错误文案不同即红——
  文案是契约的一部分）。
- **覆盖律**：R2 每能力一扇；R3 会话回放抽样（全量太大，按“最近 N + 最长 N + 随机 N”三层抽）；
  R4 每刀 5–10 个录屏级用例。门本身配变异：把 nth 实现换成错的，门必须红。
- **禁什么**：⛔ 拿“感觉一致”当通过；⛔ 只录 happy path（401/越界/超限/取消必录，
  M4 的反例表是最小集）。

---

## 6. 数据迁移律（R3 细则，提前定死）

1. **永不动 DSH_HOME 原位**：迁移 = copy-out 到暂存 → 校验 → 导入 nth SQLite；
   DSH_HOME 是 R5 前的回滚锚，动了等于烧桥。
2. **密钥显式确认**：`.credentials.yaml` 不静默导入；UI 出确认页（R4a 就有这页），
   用户点头才进；ledger/audit 只迁“看”，不迁“信”。
3. **桌面私有文件不动**：agent-presets/desktop-storage/control-ledger/mobile-pairing/
   update-skip/gpu-fallback/launcher-root 全是桌面资产，不在迁移范围内。
4. **会话默认 D3-B**：新起 + 按需导入（最近会话一键搬），不做全量自动搬。
5. **迁移报告**：每条记录 `ok/skip(原因)/fail(原因)`，fail 必须可重跑；报告本身进审计。

---

## 7. 开关矩阵（回滚总表，每行开合都实测）

| 开关 | 关（默认） | 开 | 退役 |
|---|---|---|---|
| `NEOBOT_NTH_DRIVER` | DSH 全栈（M4 已验） | nth 脑 + DSH 壳 | R6 |
| `NEOBOT_CAP_<name>`（R2 起） | 该能力走 DSH | 走 nth 自有实现 | R5（能力全自有后） |
| UI `NEOBOT_UI=nth\|dsh`（R4 起） | DSH 前端 | 新 UI（逃生舱保留） | R5 后删 dsh 侧 |
| Harness 拉起（R5 起） | 拉起 legacy 包 | 不拉起 | R6 删代码 |

---

## 8. 决策点（D1–D6：选项 + 权衡 + 推荐，拍板归用户）

- **D1 UI 栈（最大成本项；2026-10-13 用户已拍板 Tauri）**：A. 保 Electron 壳、只换 Web 前端（壳风险最小，复用更新/托盘/
  safe-mode；Web 框架再选）**← 推荐（绞杀榕：壳不动，只换面）**；B. Tauri（壳也重写，
  仓里零依赖，风险最大）；C. TUI 先行（聊天 parity 最快，workbench/设置弱，宜作 R4a
  伴侣而非终点）；D. 原生（Lorca 系有血缘但跨端成本最高）。**R4 不开工直到 D1 落定（已落定：Tauri，2026-10-13）。**
- **D2 插件生态去留**：A. 钉死 DSH 版本作 legacy 能力包（只收安全补丁）；
  B. 重写 cordis 兼容 loader（成本高、价值低）；C. 干净切断（market 丢、预设迁）。
  Glidepath：A 先行，用量归零再谈 C。
  - **2026-10-13 修订（用户拍板：重写进自有市场）**：C 升级为系统性重写，
    A 缩成 P3 过渡短桥（1 个版本）。终态：一套 manifest、一套安装器、一个市场、
    零 cordis。详见 §11。
- **D3 会话迁移范围**：A. 全量导入；B. 新起 + 按需导入**← 推荐**（§6.4）。
- **D4 网关鉴权模型**：A. 维持 loopback 裸奔（现状，文档化风险）；B. 0600 Bearer 文件
  （与 M4 连接文件同律）**← 推荐**；C. 配对制（如 desktop-control/mobile PIN，最重）。
  R0 必选 B 及以上，否则替换即越权。
- **D5 桌面壳范围**：A. 保 Electron 壳只换面**← 推荐**；B. 连壳重写（无理由不选）。
- **D6 语义记忆**：推迟（词法 + MEMORY.md 足够 parity；属增强，非替换）。

---

## 9. 与正典的关系（本次只记录，不擅改他人台账）

1. **本文扩展** `NTH-DSH-INVERSION-2026-10-12.md` §6（阶段二 5 步纲要→本路线 R0–R6 可执行卡）。
2. **正典状态差**（提案，改前需与台账窗对齐）：Inversion §6 表格仍写 M2/M3/M4“待做”，
   实测已封顶——M1（`84bbeb1b7`）· M2（`6b70be7`）· M3-a（`26e6ed704` + `227eea4`）·
   M3-b（`a6712f5` + `c44c968`）· M4（nth `e0e567287` + DSH `524b59e` + live `65aa9d9b2`）。
   修表是 5 行状态字，不动任何判据。
3. **台账冲突未动**：Inversion §5.5 记的与 `NTH-DSH-RECONCILIATION` §2.3/§3 互斥，
   R4 开工前必须裁决（D1 落定之日就是修台账之时）；此前任何实现不得引用台账旧结论。

---

## 10. 风险 Top（诚实边界）

1. **S3 是无底洞候选**：上游 170+ 包的交互细节（边栏/工作台/主题/HMR）只能逐个 parity，
   R4 工期方差最大——R4a 只读伴侣是止损阀，先拿到反馈再决定 R4b 的投入。
2. **S2 重放陷阱**：patch 顺序/pnpm 钉死/端口回落“错了也不报错”，R5 的唯一判据是
   等价门 + “连续 1 版本无 Harness 进程”，不许靠读代码下结论。
3. **S4 静默遗漏**：能力无中央注册表，R2 必须配“DSH 侧调用覆盖率”审计（调了但没门的，
   全进缺口清单，不许假装不存在）。
4. **长尾依赖**：office/ppt skills 经 workspace 插件挂载（S7）——R5 前必须改道完成，
   否则退役 Harness 会连带杀死文档能力。
5. **并发 WIP**：两仓长期多窗并行，本文所有“现状”自带保质期；R0–R6 每阶段开工前重验
   §1–§2 对应行（5 分钟 grep，过期即改本文）。

---

## 附：本路线 explicitly 不做什么

- 不在 R4 前动 DSH 前端一像素（阶段一纪律延续；M3-b 的 bundle 补丁在 R4d 后自然删除，
  不提前“优化”）。
- 不为“架构更干净”提前摘任何桥（llm-pi-ai 桥、legacy 包、逃生舱都有明确退役点，
  到点才拆）。
- 不把“跑起来了”当“parity 了”：每层出口都要 G-DOOR，没有门的那层不算完。

---

## 11. 自有插件市场（2026-10-13 用户拍板：重写进自有市场，终态简洁）

方向：不冻结、不桥接了事——**自有 13 包 + 社区 top（投票定）全部重写进自有市场**；
legacy 只做 P3 过渡短桥（1 个版本），R6 归零（零 cordis）。

### 11.1 重写分级（自有 13 包，零逆向成本）

| 级 | 包 | 形态 | 落点 |
|---|---|---|---|
| T0 | `neobot-dsh-capabilities`、`neobot-control`、`log-bridge` | 原生 capability/Command | M4 已同形；control 进 Tauri 后省 HTTP 一跳，直 in-process |
| T1 | `preset-transfer`、`onboarding` | 原生命令 + 表面 | zip-slip 拒绝表直用；喂 R4a 伴侣首批内容 |
| T2 | `workbenches`、`office`、`image-generation`、`ppt-runtime` | SurfaceKind 内容 + 域工具 | catalog/state 即 Sidebar/Conversation 首批真内容 |
| T3 | `market-installer` | **原生市场安装器（Rust）** | 拱心石：generations 语义熔过来；原生插件非 JS ⇒ **pnpm 整条可删**，换 tarball 拉取 + Ed25519 验签 |
| 退役 | `client-ui`（随 UI 本体退）、`hmr-fallback`、`gis` | 删 | 省 3 个 |

### 11.2 市场本体四件套

1. **分发**：npm 同轨（dshmarket 本就是 npm 发行），`neobot-*` 命名空间；
   清单 `neobot.plugin.json`（SurfaceSpec 兼容：id/version/surfaces/commands/permissions/min_host + Trust 档）。
   manifest 表面字段缺口由 D-b（`NtDesktopAppManifest.plugin_surfaces`）先行。
2. **安装器**：Rust 原生，generations 原子语义（desired-state + 锁 + 回滚 + 基线钉死），
   非 JS 插件不经 pnpm。
3. **信任**：minisign 签名强制 + Trust 默认 Restricted + 权限映射 Tauri ACL。
   密钥归属见 11.4（per-neobot 身份 owner 制，用户已裁）。
4. **店面 + 迁移**：R4 原生 UI 的 marketplace 面；安装器读旧 desired-state 出
   “已购 → 重写/退役对照报告”，用户逐个确认；预设双向转换。

### 11.3 投票驱动重写流水线（社区 top-N 不拍脑袋）

```
社区目录索引 → 市场内搜索 → 用户选择("我要这个") → 票数聚合排序
→ 后端重写队列 → parity 门 → 自有市场发布 → 通知选择者一键迁移
```

- **索引**：npm 按 cordis manifest 约定爬 + 安装量信号，后端托管（R2 可起，不依赖 UI）。
- **选择**：市场 surface 内搜 → 看 → 点，优先级 = 票数 × 安装量 × 不可替代性（人工系数）。
- **队列**：`selected → approved → rewriting → door → published → migrated`；
  legacy Harness 录行为 → manifest 转换出草稿（人工复核）→ **§5 parity 门**（字节 + 错误形全对才发布）。
- **验收**：选择者迁移成功率；宽限期后无人选的显式 sunset（不静默消失）。

### 11.4 密钥归属：per-neobot 身份 owner 制（2026-10-13 用户裁定）

- **每个 neobot 以自身编码为唯一身份**（Ed25519 身份对；编码 = 公钥/key-id 串），
  **本机身份权限最大**：可分发插件。
- **对外分发确权**：接收方可自主安装，**无主动分发权**（委托深度=1，不可转授；
  转授验证即红）。分发动作自动生成对应委托凭证（免手工管 key）。
- **默认中继互认**：neobot 间默认可中继通信 + 相互识别（质询-应答验身份；
  中继带环路 guard + 审计，不过裸包）。
- 取代本路线初版 D-key-A（组织离线 key 起步）：起步即身份制，不设过渡。
  主人 = 各机身份自身；发布 key 与身份 key 的关系、轮换 ceremony 随 D-c 实现落定。

---

## §12 P0 裁决记录（2026-10-13 起，逐条落定）

### P0-2（2026-10-13）：五形互补，缺一座桥——裁决“留全部 + 桥延后”

复验结论（R-GRAN：先证伪“重复”再下判）：所谓“双体系”实为**五形三分工**，
无重复，只有**一处断桥**：

| 形 | 归属 | 管什么 | 运行时对位 |
|---|---|---|---|
| `PluginManifest`（工具：name/command/args/schema/authority） | neobot | 模型可调的子进程工具 | TOOL_ROUTES / market |
| `SurfaceSpec`（UI 面：id/title_key/kind/order/needs/min_host/trust） | neobot | 宿主渲染什么 | `assemble_with_plugins`（启动审计在跑，零渲染消费者） |
| `NtDesktopPlugin`（桌面能力：name/setup） | core | 桌面壳生命周期 | capability registry（生产已接线） |
| `NtPluginSurface`（manifest 表面声明，D-b） | core | 插件“占哪些面”的声明 | ⛔ **无**：assembler 读的是工具 manifest，表面声明到不了装配 |
| `CommandSpec`（67 invoke 命令） | core | 前端调什么 | TS client-gen（他窗） |

- **裁决**：五形全留（各管一面）；断桥（manifest 表面 → 装配 Spec 的转换器，
  含 trust 默认 + needs 绑定）**只写规则不写代码**——消费者（R4 spike 渲染器）
  不存在时写转换器就是新的死代码（R-P79）。转换器落点已定：core 侧
  （core 已依赖 neobot，无新边；反向则成环，禁）。
- `TabRegistry` 零生产调用方依旧（P0-3 单独立项，不在本条裁决内）。

### P0-4 会师决议（2026-10-13，对方失联，自主裁决）
- **T1**（表面字段消费）：判给 `nt-desktop` 方（gen-client/stage）；我方不碰其文件。
  可执行票据：`NtClientGen` 为 `plugin_surfaces` 生成 TS 类型 + stage 收录表面清单。
- **T2**（catalog 命名空间）：我方已落 `nt_command_map`（66 条路由表，`c81d61671`），
  规则：`neocodex_*`→`neobot_*` 置换 + 三去向 + Pending 第一公民；同步点 CATALOG_SYNC。
- **T3**（events）：维持现状（代码留、台账 §2.1 不动、我方不用新事件），等属主复核。
- **T4**（src-tauri 重建）：选 A（本仓重建，spike 自带脚手架）；spike 动工时执行，此前不建空目录。

### P0-4 单飞决议（2026-10-14，用户取消 Oct 16 时钟，零回音即刻单飞）
- 前提实证：\`docs/sessions/\` 全仓零 `T1-A/T2-A` 回音；`NtClientGen::generate`
  仍只渲染 services + events（`nt_desktop_shell.rs:647-669`），表面未消费。
- **T1 单飞**：维持判对方（gen-client/stage 是他窗文件，不碰）；R4-0 spike
  已动工未被表面卡住 → 不等了，日后 spike 需表面则 spike 内自带最小消费。
- **T2 单飞**：已落即关闭（`nt_command_map` 3 单测本窗复绿，无腐）。
- **T3 单飞**：维持现状即关闭（本窗 B1 四码提交 diff 零事件注册，已验）。
- **T4 单飞**：A 已被他窗实现（`ebe0c408b` 脚手架 + `8ea78b597` T9-sign），
  我方无需重建，关闭（T4 原“5c02e738e 已删除”前提已过期，以本条为准）。
- **§3 共享文件**：pairing/R0-1 已双入库（`db7584343`/`ba1ba6327`，T1 项已闭环），关闭。
