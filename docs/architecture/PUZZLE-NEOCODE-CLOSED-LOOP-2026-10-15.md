# 拼图计划：旧缺陷 × 吸收目标 → 闭环构建（2026-10-15）

> **性质**：10 旧缺陷 × 7 吸收目标 → 8 拼图块，一块一块补，补一块闭一环。
> 方法：URL-only 零克隆（仓库页 About＋README 全文）；许可硬门（NTS-B10.4）先行；
> **零新增依赖**（10 候选全不在 `Cargo.lock`，本轮一块不引 —— 小协议手写，大解析推迟）。
> 闭环定义（可证伪）：每缺陷有主人模块＋失败测试＋生产消费者；复审消费矩阵全绿。

---

## §1 旧缺陷清单（证据链， audit 2026-10-15）

| # | 缺陷 | 证据 |
|---|---|---|
| G1 | TUI 零消费 rules | `nt_tui_app`/`nt_dialogue_tui` 内 `nt_neocode_rules::` 零命中 |
| G2 | 证据门未进真输入环 | 消费点仅 `reassemble` demo（`nt_neocode.rs:369-374,1904-1940`） |
| G3 | 权限无执行强制 | `can_act` 仅 doctor 展示矩阵（`:1746-1748`）；产品自述"只展示不执行" |
| G4 | TTY 零证据 | 矩阵空表在位（`NEOCODE-TTY-MATRIX.md`），16 格全 ⬜ |
| G5 | 图片显示链缺失 | I1/I2/I5 纯表在位；I3/I4 渲染无；解码器未定（读路只认魔数不解码） |
| G6 | 会话屏/落地页/选择器缺失 | L1/L6/F5/F9/picker 纯模型在位；屏渲染无 |
| G7 | hooks 引擎不存在 | 表就绪（CC-H2/H3/H4/H5/H10）；派生/HTTP/MCP 执行面无 |
| G8 | 后台/多 backend/vim/光标（P2） | 设计位，无代码 |
| G9 | D10 三站点未裁决 | `nt_policy`×shield-approval×`can_act` 分工未定（G3 的前置） |
| G10 | doom/skill/agent 未接消费 | 纯表在位；drive 环/描述组装无调用 |

## §2 吸收目标裁决（信号＋许可，2026-10-15 实取）

| 目标 | 信号 | 许可 | 处置 |
|---|---|---|---|
| `ratatui/ratatui-image` | 406★/437 commits/ratatui 官方 org | MIT | ✅ 形状：Picker 两阶段（env 猜→query 实测）／无状态优先／重编码线程卸载／14 端兼容矩阵／已知 issue（sixel 末行滚屏） |
| `atanunq/viuer` | 363★/137 | MIT | ✅ 形状：Kitty 分块传输＋halfblocks 回退；dump 模型拒（TUI 不友好，比较页自认） |
| `dalance/termbg` | 108★/97 | Apache-2.0/MIT | ✅ 形状：查询→100ms 超时→回退链（win32 API／COLORFGBG）＋Y＞0.5 明暗阈＋**不支持名单（含 Windows Terminal）** |
| `1Password/arboard` | 972★/352 | Apache-2.0/MIT | ✅ 概念：ownership 纪律（数据留置待取＋`wait` 同步退出）＋非官方产品注记；执行面零取（后端重，平台工具已够） |
| `helix-editor/nucleo` | 1.5k★/124 | **MPL-2.0** | ⛔ 依赖豁免（本仓 MPL 不合，noVNC 同律）；仅 README 文档化原理（预分段/预过滤/字位优先/长匹配回退） |
| `nushell/reedline` | 823★/821 | MIT | ✅ 形状：trait 分解（Completer/Menu/Highlighter/Hinter/Validator/History/EditMode 含 Vi＋Helix）＋Signal 三态＋external_printer；dep 过重不引 |
| `pulldown-cmark/pulldown-cmark` | 2.7k★/1916 | MIT | ✅ P2 候选（pull 事件流＋零拷 Cow＋source map；**流式需整窗重解**注记）；本轮不引依赖 |

## §3 拼图 8 块（序＝依赖序；每块独立可发）

| # | 缺陷 | 目标＋锚点 | 落点 | 验收 |
|---|---|---|---|---|
| P-FUZZ | L13 精度 | nucleo 原理：预分段一次／ASCII 快径／字位优先／长匹配 O(N) 回退（本扫描已线性，回退免做＋注记） | `nt_neocode_complete` 内重构（等价性单测＋保序） | 等价（ASCII≡unicode 路径）＋旧序全保＋探针（快径分叉即红） |
| P-OSC11 | F1 auto 落空 | termbg 链：OSC 查询→100ms 超时→COLORFGBG→Y＞0.5；不支持名单进 TTY 矩阵 | 纯解析进 `nt_neocode_theme`（`parse_osc11_reply`＋`luminance_dark`），I/O 查询进 bin 执行面 | 合成回复解析单测；超时回退单测（mock 时钟） |
| P-CLIP | L15 复制路 | arboard 纪律：长驻句柄／`wait` 同步退出 | TUI 复制路文档＋OSC52 发送后 wait 注记（行为不断言时序，只断言"发且留痕"） | 复制留选单测已备；纪律进注释 |
| P-PICKER-PROTO | I1 探针空转 | ratatui-image Picker 两阶段：env 猜→query 实测→缓存 | bin 探针执行（term 探测＋结果缓存＋`TermCaps` 组装） | 无图形终端永不发像素序列（集成断言）；缓存命中不二次探针 |
| P-EDIT | L8 设计 | reedline trait 分解：Completer／Hinter／Validator／Signal 三态对照 `apply_key` 状态机 | L8 设计注记（Validator 完整性＋Hinter 历史联想取舍；Signal 三态已由 outcome 覆盖则不引） | 设计先行，不直接排代码 |
| P-IMG-DECIDE | G5 解码 | ratatui-image（无状态优先＋线程卸载律）× viuer（dump 拒） | 决策：`image` crate 最小特性 vs 推迟解码（缩略图可否先 halfblocks 占位） | 决策文档＋预算对照表；决策前 I3/I4 不开工 |
| P-MD | F6 升级 | pulldown-cmark pull 流（P2，流式整窗重解注记） | —（本轮不动；F6 行投影已够首屏） | 推迟项，不建任务 |
| P-COMPAT | G4 取证面 | ratatui-image 14 端矩阵＋termbg 不支持名单 | TTY 矩阵行扩展（测哪 6 端＋不测哪端＋理由） | 文档行，无代码 |

拼装序：P-FUZZ → P-OSC11（纯部）→ P-CLIP（注记）→ P-PICKER-PROTO → P-EDIT（设计）→ P-IMG-DECIDE（决策）→ P-COMPAT（矩阵行）；P-MD 推迟。
闭环判据：G1–G10 每项在 §1 行尾标注去向（W3-Bx 或 Px），无"以后再说"项。

## §4 去向总账（G1–G10 全有主）

G1→W3-B11/B12/B13 · G2→W3-B11 首任务 · G3→D10＋W3-B14 · G4→P-COMPAT＋TTY 矩阵 ·
G5→P-IMG-DECIDE→I3/I4 · G6→W3-B13/B5 · G7→W4（表就绪） · G8→W4（P2） ·
G9→D10（读码先行） · G10→W3-B3/B4/B9。

## §5 许可与未闭合

- nucleo **MPL-2.0**：只取 README 文档化原理，零代码＋零依赖（本仓 MPL 豁免，沿用 noVNC 判例）。
- 其余 MIT/Apache-2.0：形状吸收＋重写＋重取证；逐字段落前复核 LICENSE＋补 NOTICE。
- 本轮新增依赖数：**0**（`Cargo.lock` diff 为空即门过）。

## §6 落账

| 块 | 提交 | 单测 | 探针 |
|---|---|---|---|
| P-FUZZ | `8bc43ae3b` 预分段＋ASCII 快径＋字位优先（`nt_neocode_complete` 内重构） | 364→366（等价＋CJK） | 快径分叉红（首版用例饱和掩盖已加固） |
| P-OSC11 纯部 | `18f6dce32` 回复解析＋Y＞0.5 明暗阈（`nt_neocode_theme`） | →369（解析＋阈值＋全链） | 阈值漂移红（注：u8 下恰等 0.5 不可达，探的是阈值） |
| P-PICKER env | `b1caa4473` 环境证据组装（`nt_neocode_img_probe`；仅 xterm-kitty 直断，其余运行时 query） | →372 | 复用器一路缺失红 |
| P-CLIP | 本行即交付（纪律，无代码）：复制后发送即留痕，退出前 wait（arboard 同律）；OSC52 路径已在 L15 内 | — | — |
| P-EDIT | 设计定稿（L8 输入）：Validator→完整性检查采用；Hinter→延期（`Ctrl+R` 历史已够）；Signal 三态→outcome 已覆盖不引；Vi→随 vim（P2）；Helix→不采用 | — | — |
| P-IMG-DECIDE | 裁决：解码走既有 `image` 0.25（png/jpeg，neotrix-core 执行面，`Cargo.toml:227` 在位，零新增下载）；rules 侧永不解码（零 I/O 纯度）；Kitty 分块编码手写（base64 0.21 在位）；gif/webp→元数据回退；ratatui-image/viuer 不引依赖（形状已吸） | —（决策；I3/I4 开工前置条件满足） | — |
| P-MD | 推迟（F6 行投影已够首屏；pulldown 引入意味整窗重解架构，P2） | — | — |
| P-COMPAT | TTY 矩阵 T0 分级行（见 `NEOCODE-TTY-MATRIX.md`） | —（文档） | — |
