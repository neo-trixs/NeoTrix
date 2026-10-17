# Handoff — 构建缓存/编译速度 + 跨层解环（2026-10-09）

> **窗口任务**：清理垃圾缓存 → 解决编译速度与构建产物占用 → 处理 L1→L5 跨层债。
> **结论**：缓存与产物**已根治**（217G→22G）；编译速度**已定位真瓶颈**（不是缓存）；
> 跨层债 **13→12 sites**。共 11 个提交，全部在 HEAD。

---

## 1. 成果总表

| 指标 | 前 | 后 | 手段 |
|---|---:|---:|---|
| `target` 体积 | **217G** | **22G** | 删 incremental + `cargo clean --profile dev` |
| 可用磁盘 | 33Gi | **183Gi** | 同上 |
| 全量重建（冷） | 5m51s | **2m44s** | sccache（**2.1×**） |
| 日常 `check` vs `build` | — | **61~63s vs 115~240s** | 零改码，2~3.9× |
| 层间债务 | 13 sites | **12 sites** | S1 删死方法 |
| `nt_tui_app` 跨层 | 13 处 | **3 处** | S2 走 facade |
| 根层 ABSORPTION 文档 | 67 | **47** | 归档 20 份 |

**提交**：`e24f563e` `591575a1` `9cb092c3` `3f4265f4` `77baf157` `871c7de3`
`2018b179` `a20b3aa1` `240effd9` `5244ff0b` `ee97080f`

## 2. 门状态（收工时实测）

| 门 | 结果 |
|---|---|
| `check-layer-deps.sh --strict` | ✅ RC=0，**12/13 PASS 0 new** |
| `nt_lock_audit.py neotrix-core/src` | ✅ **0 处** |
| `cargo test -p neotrix --lib` | ✅ **13,698 passed / 0 failed** |
| `check-feature-gates.sh --quick` | ✅ **PASS 8/8**（干净检出实测，desktop/gateway-http/ios-bridge/onnx/sandbox/simd-vsa/telemetry/wecom-channel 全 ok） |
| `cargo check -p neotrix --lib` | ✅ 0 error，warning 数与基线同 |

## 3. 关键发现：编译慢的真正瓶颈

冷构建 `--timings` 实测（隔离 target + 关 sccache，无缓存污染）：

| 事实 | 值 |
|---|---|
| wall | 351s |
| **`neotrix` 单 crate** | **256.8s ＝ 73% wall** |
| 第 2 名 `chromiumoxide_cdp` | 35.5s（**短 7.2 倍**） |
| `cargo check`（仅 frontend） | **61~63s** |

⇒ **瓶颈不在依赖/linker/缓存，而在 `neotrix-core` 这一个 crate**（2,550 文件 /
817,129 行，独占关键路径尾巴）。frontend 不可并行，是那 73% 的主体。

## 4. ⛔ 四个被实测否决的方案（勿再尝试）

| 方案 | 否决依据 |
|---|---|
| 摘 `crate-type` 的 `cdylib` | 实测 rustc 命令行是 `--crate-type rlib --crate-type cdylib`（**一次调用、codegen 只做一遍**）⇒ 边际成本仅多一次 link（dylib 7.8MB vs rlib 729MB），远小于估计，却要断 iOS/Android uniffi |
| 降 `debug`（`none`） | 实测**慢 1.6×**（中位 419s → 667s），复现了 profile 注释里已有结论。降 debug 省体积有效、**提速无效** |
| 按 L 层拆 crate | 层间 **234 处向上引用（成环）**，Cargo crate 依赖必须无环 ⇒ **拆不了**，非工作量大 |
| 上移 trait 定义到 L1 | 会令 L5 反向依赖 L1，**制造新环** —— 用解环手段造环 |

## 5. 后续核心 TODO

| 优先级 | 事项 | 说明 |
|---|---|---|
| **P0** | **`-fuse-ld=lld` 同样是硬假设** | `ee97080f` 已用 shim 消除 sccache 的同类问题；lld **刻意未修** —— 改 linker 影响实际链接行为需实测。macOS runner 无 lld 会失败 |
| **P0** | **日常回路用 `cargo check`** | 61~63s vs 115~240s，零改码 |
| **P1** | **残余 3 处引擎簇裁决** | `CrystalCore`/`NtInnerLoop`/`NtTaskLoopConfig` —— 属「L1 驱动认知引擎」**架构立场**，非机械去重，需专门排期 |
| **P1** | 补测 sccache 完整收益 | 现有 2.1× 系部分命中；缓存已 1 GiB，重建后命中率应更高，**未实测** |
| **P2** | 46 份「留原位」吸收文档 | 若要清空根层须先解引用（唯一图纸/标准正典/`.rs` 源码/脚本） |
| **P2** | `.worktrees` 清理 | `merge-b`(3处) / `verify-0910` / `verify-0910c` 有他窗 WIP，**勿手删**；`target` 累计 28.6G 可回收 |

## 6. 本轮经验（下一位必读）

1. **「方案受阻」时先分清目标与手段是否绑定** —— 我两次把「facade 转出」误当成
   「必须上移 trait 定义」，于是把一行 `use` 的改动误判为「需架构讨论」。
   AGENTS.md 早有纪律「改跨层引用唯一合法通道是消费方自己那层的 facade」，
   **我没把已有纪律与当前任务联系起来**。
2. **grep 命中数会严重高估工作量** —— 234 处向上引用里，77 处已被作者标
   `ALLOW` 论证合法、64 处本身就是 facade 收敛点，**真实待办 93 处**。
   AGENTS.md「导出 ≠ 调用」已错过 3 次，本轮再次应验。
3. **复杂实现比不实现更危险** —— 为覆盖 6 处跨行 `ALLOW`，我用 `rg -B1`，
   **连干净树都报 60 new**（上下文行污染 + `file-318-` 格式击穿行首判断）。
   最终只支持行尾写法，**宁可误报也不留「看似在豁免、实则对某些写法无效」的规则**。
4. **共享 index 事故本轮实测两次** —— `git add -u <dir>` 扫进他窗 8 个文件；
   修正后首次提交仍裹入 2 个，是 `git show` 自查抓到的。
   ⇒ **`--only` 挡不住别人把你扫进他的 commit，提交后必须自查归属**（L9）。
5. **注释里的行号引用会腐化** —— `l1_facade_meta.rs` 76 处指向
   `l1_facade.rs:125-128`，实际理由在 `:138`（125-128 是无关的 `l2_perception`
   重导出）。已改为「行号 + 理由原文」双写。
6. **`.rs` 源码里的文档引用最易漏** —— 归档文档时 `git grep` 不加
   `-- '*.rs'` 扫不到，会静默断掉源码注释里的溯源链。

## 7. 正典位置

- 裁决全案：`docs/architecture/ADR-nt-crystal-core-layer-adjudication-2026-10-09.md`
  （含 B/D 否决证据、E 解环清单、§8 存疑项补全、§9 S2 落地与自我推翻）
- 缓存/耗时取证：`docs/sessions/2026-10/handoff-build-cache-opt-2026-10-09.md`
- 构建配置不变量：AGENTS.md §4.3（`incremental=false` 与 sccache **必须成对**）
- sccache 降级 shim：`scripts/ops/nt_sccache_shim.sh`（无 sccache 时裸调 rustc）

## 8. 收工自查（§8 必填）

### 8.1 worktree 去向
本会话**新建 4 个**，全部已收：
`cdylib-bench`（A/B 测量）、`dering`（门豁免）、`s2`（S1 验证）、`s2v`（S2 门验证）。

```
$ sh scripts/ops/nt_worktree_gate.sh check
worktree=6 个 | 合计 29048M | target 占 28618M
带未提交改动: 2 个 | 近3h有改动: 1 个
```
⛔ `merge-b`(3 处) / `verify-0910` / `verify-0910c` **他窗 WIP，未动**
（`prune` 对 `merge-b` 报「先兜底」并已自动 patch，按 R-DISK-5 保留）。
⚠️ 它们的 `target` 累计 28.6G，**零风险可回收**：
`sh scripts/ops/nt_worktree_gate.sh clean`（须无 cargo 在跑）。

### 8.2 未提交改动的去向
**本会话 11 个提交全部已入库**，无残留。
工作区余下脏文件**全部是他窗 WIP**（`neotrix-core` 多个 `.rs`、
`apps/neobot-desktop/*`、未入库的 `bin/nt_source_score.rs` 等），**我未触碰**。

### 8.3 门状态
见 §2，全部绿。

---

## 9. ⛔ 交接时仍在进行的两处（**已停止，非我遗漏**）

1. **feature 门已出 PASS 8/8** 后被手动停止（用户指令）—— 结果有效，
   日志 `/tmp/s2v_gates2.log`。
2. **`nt_source_score.rs`**（未入库，他窗新建）致 `--tests` 编译失败
   （E0308 `match` arms 类型不兼容）。**非本会话引入**，需该窗口自行修复。
