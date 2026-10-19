# neobot 产品就绪调查（2026-10-19，本窗实测口径）

> 定位：回答「桌面产品（`desktop-ui/` = neobot 0.1.0）离可用还差什么」。
> 本篇 = 当日 P0 修复 + R1–R4 执行 + 遗留清单，全部结论为**当次命令实测**，复跑命令随行。
> ⛔ 编号空间：本篇 R1–R4 是**产品就绪会话内编号**，与
> `NEOBOT-RELEASE-GATES-2026-10-16.md` 的 R0–R6（DSH 替换阶段）不同空间，引用勿混。

## 1. P0：发送链路整条静默死（根因 → 修复 → 真窗复验）

### 根因链（五环当天逐一实测吻合）
1. `desktop-ui/` 无 `capabilities/default.json`；
2. tauri-build 生成 `gen/schemas/capabilities.json` = `{}`；
3. `plugin:event|listen` 被 ACL 拒；
4. 前端 `await listen()` 拒绝，且 `send()` 调用死在其 try **之外**；
5. 症状：无状态文案 / 无乐观行 / 无 invoke / 零 DB 行 —— **静默**。

潜伏第二缺陷：`ensureStream.done` 在 `await` **之前**置位 ⇒ 首败毒化（重试跳过重注册）。

### 修复（同会话落盘 + 复验）
| 件 | 内容 |
|---|---|
| `desktop-ui/capabilities/default.json`（新） | `core:default` + `windows:["main"]`；description 写明「ACL 空表 = 全链静默死」的根因链 |
| `parts/10-script-chat.html` | ① `done` 移到两路 listen 注册成功**之后**（防毒化）② `ensureStream()` 进 try/catch：显式报错且失败保留输入 ③ `e.nativeEvent?.isComposing` → `e.isComposing` |
| 评测纪律（教训） | `/tmp/build-harness-v2.py`（注入 mock `__TAURI__` 的评测 harness）给出过**假绿**：mock 绕过真 ACL ⇒ **harness 绿 ≠ 真窗绿**。本窗复验一律真窗，配方见 `plugins/skills/dev-tools/real-window-probe/SKILL.md` |

### 复验证据（正向，真窗）
发「自检：发送链路修复验证（capabilities + event.listen）」后：
- `messages`：seq 26 user → seq 27 `neobot(echo): …`（同一时间 03:07:43Z，完整回环）；
- `run_facts`：`echo | done`；`tasks`：done；`ledger`：`command/chat` 遥测落行；
- 屏幕：两条气泡 + 右栏任务列表出现该任务（截图存会话档案）。

### 复验证据（负向，真窗）
目标 = provider `neotrix`（服务未运行，curl :3000 = 000）：
- `tasks` `e0e65ddc` **failed**，`error = engine 'http:neotrix-crystal': transport: http://127.0.0.1:3000/v1/chat/completions: … Connection refused (os error 61)`；
- UI 状态行显式显示同款错误（`失败：` 前缀 → part10:241 的 `chat-error` 事件处理器——**正是被修复的 ACL 通道**，负向样本二次证明通道活着）；
- ⇒ 不再静默死，错误可读。

## 2. R3：CLI `run` 尊重 `NEOBOT_ENGINE`（修复 + 单测 + 四例实证）

**修前实证（缺陷）**：`NEOBOT_ENGINE=http …dead… neobot run` ⇒ rc=0、`run_facts echo|done`
——env 被 `resolve_run_engine` 的「空串/echo 灵魂分支」整条吞掉。

**修复**（`crates/neotrix-neobot/src/bin/neobot.rs`）：
- `--engine` clap 缺省由 `"echo"` 改 `Option<String>`（None = 未指定，与显式 echo 可区分）；
- `resolve_run_engine` 空串分支新增 **env 优先**（`env_engine_name(&cfg.engine)` 投影 `http`/`opencode`/命令名；`Echo` ⇒ 落回灵魂/回显缺省链）；
- `is_http`（stream banner）收敛为「provider | 显式 http | 空串+env=http」三条件（显式 echo/cli 即使 env=http 也不算，防 banner 谎报）；
- `-p` 协议叶子**显式分道**：不随 env（叶子确定性；行为未变，注释写明）。

**修后四例实证**：A) env=http → 真的尝试 http（rc=1 + task failed transport；修复前是 echo|done）；
B) 无 env 基线 `echo|done` 不变；C) env=http + 显式 `--engine echo` ⇒ 旗标赢 `echo|done`；
D) `-p` 在 env=http 下仍 `neobot(echo): ping`。

**单测**：`cargo test -p neotrix-neobot --bin neobot` **14/14**（+2：`run_engine_defaults_to_unspecified`、`env_engine_name_projects_engine_kind`）。

## 3. R4：desktop-ui 纳入 CI（「一次性 spike」改判 + 门固化）

- `ci.yml` desktop job 原注释判词：「desktop-ui … 不纳入 CI；后继产品在仓内落地时另开新步」。
  **产品已落地**（0.1.0）⇒ 本窗兑现：新步
  `neobot desktop shell (build --locked + capabilities ACL non-empty)`；
- 判据脚本：`plugins/scripts/ops/check-desktop-capabilities.py`
  —— 消费**生成物** `gen/schemas/capabilities.json`（存在 / 非空 / 含 `core:*`），
  ⛔ 不看源码存在性（「有源文件」≠「ACL 装进产物」）；
- **门自证**：`--selftest` 四夹具两态全判对（空表红 / 缺 core 红 / 坏 JSON 红 / 正常绿）；
  **删源耦合实测**：移走 `capabilities/default.json` → 重建 → 产物变 `{}`
  （⇒ 判红路径真实可达，非纸面推断）；
- 结构门复验（编辑后）：`check-ci-refs.sh --strict` rc=0、`nt_ci_wiring.py` PASS、YAML 解析 23 步含新步；
- ⚠️ **诚实边界**：新步在真实 GitHub runner 的**首跑未验证**——本地无 act；且实测
  `ci.yml` 触发面 = `push→main` / `pull_request→main` / `workflow_dispatch`
  ⇒ **推 feature 分支不触发 CI**（2026-10-19 下午核 on 段；本机无 gh CLI，
  dispatch 留待有凭据环境）。首跑验证要等 PR / 合并动作。

## 4. R1/R2 附记

- **R1 改名**：`desktop-ui/Cargo.toml`（name `neobot` / 0.1.0）、`tauri.conf.json`
  （productName `neobot` / id `com.neotrix.neobot` / 0.1.0）；skills 例子同步
  （dev-tools ×1、real-window-probe ×4；两文件改前均 git-clean）；
- **R2 parts 入库**：`desktop-ui/parts/`（11 parts + `build-prototype.sh`）；
  组装产物 `prototype/index.html` md5 `e0984a0c406024064a901c84baed15b6`（双面一致，含 P0 修复）；
- 发布产物：`desktop-ui/target/release/neobot` 全链重建 5m00s；
  `gen/schemas/capabilities.json` 非空已入库（ACL 嵌入的证据 = 生成物本身）。

## 5. 遗留清单（按优先级；未做 ≠ 没发现）

1. ✅ **已解决（2026-10-19 下午，同批提交）**：`routine fire/sweep/daemon` + `handoff fire`
   四入口的 `--engine` 已对齐 `run` —— 缺省 = `Option`/None ⇒ `""` 进
   `resolve_run_engine` ⇒ env（`NEOBOT_ENGINE`）优先 + 灵魂链；显式给出 ⇒ 按名直解。
   修前实证（旧 bin）：`NEOBOT_ENGINE=http routine fire` ⇒ `status=done`（静默 echo）；
   修后五例：A env=http→`engine from NEOBOT_ENGINE: http`+任务 failed+rc=1；B 无 env→done 不变；
   C 显式 `--engine echo` 旗标赢；D `sweep`+env=http→`t2: blocked`（非 done）；E `sweep` 无 env→done。
   单测 +1（bin **15/15**）。⚠️ daemon 解析是**启动期一次**（起后 env 变化不生效，代码已注明）。
2. **`-p` 是否跟随 env**：本窗裁决「不随」（协议叶子确定性）；如需跟随，先审
   `nt_engine::CliEngine` 读端再动。
3. **桌面壳前端无自动化真门**（**半落地**，2026-10-19 傍晚）：**静态面已入库** ——
   `plugins/scripts/ops/nt_ui_contract.py`（契约生成器 + J1/J2/J3/J4/J7/J9 blocking 判据 +
   `--check` 漂移门 + `--selftest` 16 项）+ `desktop-ui/ui-contract.json` + CI 步 + README；
   首跑即抓到并修复真缺陷（`task_steps` 载荷键 `task_id`→`taskId`，`0d9c9f1bb`）。
   ✅ **真窗自动化已落地（2026-10-19 晚，四环 live 全绿 GATE-RC=0）**：`nt_neobot_realprobe.py`
   R1–R4 = boot 亮横幅 / 重试复隐 / 发送失败重亮 / **任务面详情回归**（种子任务 schema 自适应 +
   ⌘K「任务」导航 + AX 优先寻行 + ledger `task_steps` 判据（IPC 真达才落行）+ 绿点 Δ 判据）；
   5 个 AX 模板改手动遍历 `every process` 匹配 unix id（`first process whose unix id` 不可靠）；
   selftest 夹具 A–G（含 osacompile 真语法校验）**7/7**；task-index 登记（97 条）+ CI desktop
   job 新步（只接 `--selftest` 形态）。不重建 mock harness（已为 ⛔ 拒绝项）。
4. 旧遗留续挂：面板 X、Dock 图标、插件 v2 真窗、端点表单真窗、Smart Ask→审批闭环、
   CLI `run --provider` 复验。
5. ✅ **已解决（2026-10-19 晚，同批提交）**：启动期依赖提示落地。后端读口
   `probe_chat_target`（TCP connect 400ms；不发 HTTP、不做 key 检查 —— 防探针假阴性；
   ok=false ⇔「发送必失败」已知因：端点不存在/停用/连接失败/未知 NEOBOT_ENGINE/坏 base）
   + 前端横幅三钩子（boot / 发送失败 / 切目标；重试=force 再探；×=本会话忽略同目标，
   重启必再亮）。真窗四环（全带前/后实证）：× 关闭（红扫 0、遥测不变）→ 重启再亮
   （× 不持久化）→ 假监听+重试复隐 → 杀监听+真发送失败 ⇒ 横幅重亮 + 详情行
   `Connection refused (os error 61)`。遥测 ledger 6 行（surface=settings,
   detail=probe_chat_target）；单测 34/34；prototype md5 `5b52b2eca87e812b856c0d37132632ae`
   （build-prototype.sh 复跑稳定）。⚠️ 探针只覆盖「服务在不在」；key 有效性问题仍归发送面。
6. 壳的启动者决定 provider 能力：agent 环境无 `NVAPI_KEY`、本地 neotrix 服务未运行时
   provider 目标必然失败；人类自启则不同。收尾已还原 `chat_target=provider neotrix`。
7. ✅ **已解决（2026-10-19 傍晚，nsh 熔炼）**：desktop-ui 静态契约门全套入库 ——
   `nt_ui_contract.py`（拼接体解析 → 契约 JSON；blocking：invoke 键名×Rust 形参 / cmd 未注册 /
   S1 动作表缺 cli·run / 重复 id / JS 引用不存在 id；info：可及名/未解析/id 无引用；`--check` 漂移门）
   + CI desktop job 步 + `--selftest` 16 夹具 + task-index（96 条）+ 吸收记录
   `docs/architecture/absorption/ABSORPTION-NSH-UI-2026-10-19.md`。首捕真缺陷已修（见 #3）。
   提交 `f8b0588d3` / `0d9c9f1bb`。⛔ 契约门不替代真窗验证（分工见 desktop-ui/README.md）。
8. ✅ **已解决（2026-10-19 傍晚，同批）**：`nt_plugins` 未知键上桌（`unknown_keys` 缺口 +
   `nearest_known_key` 建议，非阻断）；`nt_screen_record::default_output_dir` 隔离修复
   （honor `NEOBOT_DATA_DIR`，此前隔离实例录屏写进 `~/.neobot` —— 隔离产物逃逸）。
   提交 `b5ffe129f`；`cargo test -p neotrix-neobot --lib` 1154 全绿。
   ✅ 2026-10-19 晚完成：desktop-ui release 重建（走**干净检出 worktree** —— 主树被他窗
   zip2→9 迁移 WIP 阻断，见交接补充十四）+ bundle E2E（`Resources/NeoTrix.icns` +
   `CFBundleIconFile=NeoTrix.icns` + `com.neotrix.neobot`）+ 任务面详情真窗复验（判据见 #3）。

## 6. 观察（台账记录，非断言）

- 10:31 ledger 三行（view plugins / chat_target neotrix / theme system，`actor=human`）：
  判为设置面操作；收尾按此还原 target、未动 theme/panel_width。
  ⛔ `actor=human` 无法区分真人点击与 agent 探针点击，此条为台账而非断言。
- 窗口曾被人工移动（(36,33)→(100,33)）——当日人机同屏痕迹；收尾重启后回默认位。

## 7. 复跑命令索引

```sh
# P0 四查（真窗发送后）
sqlite3 -header ~/.neobot/neobot.db "select seq, role, substr(text,1,50), substr(created_at,12,8) from messages order by rowid desc limit 4;"
sqlite3 ~/.neobot/neobot.db "select engine,status from run_facts order by rowid desc limit 1;"

# R3 判别（A 期望 task failed；B 期望 echo|done）
D=$(mktemp -d); NEOBOT_DATA_DIR=$D NEOBOT_ENGINE=http NEOBOT_BASE_URL=http://127.0.0.1:9/v1 NEOBOT_MODEL=p \
  target/debug/neobot run -x ping; sqlite3 $D/neobot.db "select status,error from tasks order by rowid desc limit 1;"

# R4 门自证 + 真产物
python3 plugins/scripts/ops/check-desktop-capabilities.py --selftest
python3 plugins/scripts/ops/check-desktop-capabilities.py
```
