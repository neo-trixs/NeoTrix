# Handoff：成熟度清扫轮（2026-10-16 午后–晚）

> 接 `handoff-queue-sweep-2026-10-16-pm.md`。用户指令：同步后续任务依次执行，
> 缺什么搜 GitHub 熔炼补上，目标 neobot 完全成熟。本窗只动 neobot 运行时 +
> Tauri 壳 + spike-ui + docs；neotrix-core 等他窗文件一律未碰。

## 本窗提交（git log 可查，逐个 `--only` + 归属自查）

1. `neobot evolve status`（S2 只读眼）：模式表 + 否决之王 + 首改门态；
   可单测内核 `evolve_status_text`；零否决不断言 king（并列字典序 artifact）。
   生产 85 行实测门关。
2. 技能进提示词（OpenUI 库→提示熔炼）：`nt_skills::skills_for_config`
   + `HttpEngine.skills_context` + `chat_body` 拼接 + CLI 两处接线；
   细则经 bash `neobot skill show` 按需取（jail 决定）。1114 绿。
3. 聊天流式+取消（R4b 壳兑现）：`nt_agent::run_local_turn_stream_as_with_stop`
   （`stop=None` 与旧路逐位等价）+ 壳 StopToken 注册表 + `chat_send_stream` /
   `chat_cancel`（delta/done 事件）+ 渐进气泡 + 取消钮。同步 `chat_send`
   行为逐位不变（同轮测试覆盖）。18 + 1114 绿。
4. `plugin install`（skill install 同构）：坏包/非 json/重名（含隔离区）/
   自装拒；真机验证。
5. 消息全文搜索（qqcli-rs 熔炼）：FTS5 trigram 外部内容表 + 增删触发器 +
   sqlite_master 存在性回填 + `search_messages`（消毒/双明 SQL/snippet）+
   `convo search` + `convo_search` Tauri + 聊天搜索框。真机 «» 高亮验证。
   附赠教训 4 条（COUNT 读穿 / <3 字零行 / DELETE 清不动 / AND 按行），见吸收档。
6. 上下文水位：`convo_context_marks`（trim/degrade 计数）+ cost 聚合加两键 +
   聊天成本行显形（“满过”证据版指示，非预测）。
7. 供给↔注册表全量逐字对账门：开火即擒 dsh 双描述漂移（已对齐为 HTTP 字面量，
   authority 保持 ExternalService）；P2 单源就绪（生成先不切）。
8. 吸收落账：`ABSORPTION-DEEPSEEKBOT`（MIT 核验；effort 延期有据；
   pins/用量/凭据强确认）+ `ABSORPTION-QQCLI` + `ABSORPTION-CODE-COMMENTS`
   （无 LICENSE 只取设计；3 确认 + 1 观察）。
9. OpenUI 文档覆盖事故已书面纠正（`79237f0ed`：他窗 §0–§2 逐字恢复 + §3 追熔炼，
   diff 零删除已验证）。

## 未提交（阻塞中，非弃用）

| 文件 | 内容 | 状态 |
|---|---|---|
| `src-tauri/src/main.rs` | 聊天引擎可选（`resolve_chat_engine`：echo 缺省 / http / opencode；回执加 engine；确定性单测） | ⛔ 待他窗修好 `nt_crystal_dialogue.rs` 花括号后补编译+测试再提交 |
| `spike-ui/index.html` | 状态行加 engine 显示（node --check 已过） | 同上，一起提交 |

- 阻塞证据：`cargo check` 报 `neotrix-core/.../nt_crystal_dialogue.rs:1968
  unclosed delimiter`（他窗 WIP，`git status M`，mtime 持续更新），后变为
  struct/impl 嵌套错（仍在改）。本窗未碰该文件。
- lib 侧（`cargo test -p neotrix-neobot --lib`）1124 绿，不受影响。

## 待用户拍板（接 pm 档 3+1，新增 0，状态更新）

1. Plan 三问（设计档 §4，未答）。
2. S3 Slint 订阅（未答；仓内仍零 slint 依赖）。
3. R4d 翻转（SafeMode boot 本窗已交付；翻转本身需 DSH 侧）。
4. actor 标记（维持延期）。
5. 新增：workspace 注册表导入——活源 `~/.dsh/storages/workspace.json`
   实测 0 workspaces（`workspaceIds: []`），无数据可迁，票据维持关闭。

## 已知测试 flake（本窗复现，同族）

- `decision_counters_track_all_three_outcomes`（并行挂，单跑过）。
- `tool_loop_runs_bash_then_done`（本地服务时序，单跑+重跑过）。
- `nt_trade_routes::routes_shape_invariants`（他窗未入库新文件重径，非 flake，
  未碰，已告知——见吸收档 §3）。

## 8. 收工自查（必填）

### 8.1 worktree 去向

```
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
```

- 本会话新建 worktree：无（0 个，无需 prune）。
- 主树 629 处未提交：他窗共享树状态，本窗未动其中任何文件（每次提交前
  `git diff` 按文件归因，`--only` 按文件提交，`git show --name-only` 自查）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `src-tauri/src/main.rs` | 聊天引擎解析 + 确定性单测 | ☐ 待验证提交（阻塞见上，非弃用） |
| `spike-ui/index.html` | engine 状态显示（1 行） | ☐ 同上 |
| `docs/architecture/PLAN-FLOW-DESIGN-2026-10-16.md` | Plan 流设计（F2 入口） | ☐ gitignored（`PLAN-*.md` 规则），留本地工作档 |
| 他窗全部 WIP（含 `nt_crystal_dialogue.rs`） | 与本窗无关 | ☐ 不碰 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：0。
- `cargo test -p neotrix-neobot --lib`：1124 passed（最后一次全绿跑）。
- `cargo test --bin nt-spike-shell`：19 passed（搜索引擎提交时）。
- Tauri 全量：红（他窗 `neotrix` umbrella 编译失败，本窗引入——见上）。
- 分层/命名门：未跑（无结构性改动；改动限既有文件内加法）。
