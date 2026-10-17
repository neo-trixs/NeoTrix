# Handoff — nt-desktop 快速构建框架 + 三仓熔炼（2026-10-13）

## 1. 本窗交付（两提交，均已验归属）

- `5da25f3ae` 框架：`nt_desktop_shell.rs`（IPC/背压/事件/插件/manifest 三层归一）+
  `nt_desktop.rs` bin（init/validate/gen-client/build/dev/doctor）+
  `unified_cmd` 目录校验与 TS 渲染 + `ABSORPTION-{MYGO,REUI,TINYJSAPP}-2026-10-13.md`
- `14a0c7405` 更新线：`verify_update` 防回滚（CVE-2026-95625）+ `UpdateManifest` +
  `nt-desktop keygen`（desktop 门后）+ 修既有错断言（key_id 16 hex）+
  `ABSORPTION-TAURI-UPDATER-2026-10-13.md`

## 2. 验证快照（干净检出可复跑）

- 默认：`cargo test -p neotrix --lib -- unified_cmd nt_io_plugin` → 53/53
- `--features desktop`：`nt_io_desktop` → 6/6；`nt-desktop` bin 双分支端到端实测全通
  （init/validate/gen/build/dev/doctor/keygen + 漂移/通配/重 init 负例）
- `nt_lock_audit.py` 0 处；`check-layer-deps.sh --strict` PASS

## 3. 未提交改动去向（本窗：无）

本窗 10 文件全进提交；当前 `git status` 的 M 项皆他窗；stash 3 项皆他窗历史；
本窗无 worktree；`/tmp` 本窗产物已清（nt_demo/nt_svc/nt_keys/测试残留）。

## 4. 他窗现场（只报不碰，均已取证）

- `nt_shield/binary_analyzer.rs` test 语法断裂、`nt_output_distill.rs` 花括号断裂、
  `nt-core-capability-tree` 借用错、`neotrix-neobot` safe_mode 初始化缺失
  （feature 门 6/7 红，零条本窗）——本窗测试曾 3 次被连带阻断。
- feature 门红时先 `grep` 报错文件名归属再定责（本窗实测：全部他窗）。

## 5. 下轮入口（缺陷建议详见交接回复正文 §核心建议）

1. `[updates]` 执行接线（`check-update` 拉取→裁决）+ manifest 信封签名（CVE 上移一级）
2. keygen 私钥文件 0600 权限硬化（5 行）
3. catalog handler 注册表（目录有 71 命令，handler 随 src-tauri 已删——名实缺口）
4. 运行时决策 ADR（Tauri-webview vs Dioxus-desktop），定了才有资格谈组件吸收

## 8. 收工自查

- [x] `nt_worktree_gate.sh check`（3 worktree 230M，0 带脏，0 近3h活跃；主树 120 未提交皆他窗）
- [x] 无自开 worktree，无需 prune
- [x] 未碰近 10min 他窗文件（动前 `find -mmin` 全查；`updater_signing.rs` 动前确认 60min 无他窗）
- [x] 变异探针零停留（extend 摘除探针：见红→还原→38/38 绿，全程分钟级）
- [x] 交接表动作与实际命令一致（`git diff --cached --name-only` 自查过两次提交）
