# Handoff — 撤销栈吸收 + 执行 P0-2（门 selftest）（2026-10-12 第四窗口）

## 0. 触发

用户第四次要求「整体核心和插件梳理，给出核心建议」。
已写两份评审文档 ⇒ **本次不再写第三份，改为执行自己评审里的 P0 建议**。

## 1. 本次做完的

### 1.1 吸收：撤销栈（最后一条纯规则）

`nt_neocli/nt_neocli_undo.rs`（229 行 / 10 测试）。
上游明写 `stack capped at 100`；提交/历史回话/会话切换**结束历史**。
纯泛型 + 容量显式，夹具锁死「第 101 次丢最旧」。

### 1.2 执行 P0-2：给 `check-crystal-plugins.sh` 补 `--selftest` ✅

这是我在 `CORE-PLUGIN-REVIEW-FULL-2026-10-12.md` 里点名的 P0 建议，
现在**真的做掉了**，不再只是文档。

改动（3 文件之一）：
- 抽出 G1/G2/G3 三门检查为函数（真树与 selftest 共用）；
- `ROOT` 改为 `CRYSTAL_CORE_ROOT` 可覆盖；
- 加 `--selftest`：合成夹具（`plugins::` 回指 / 未声明插件 / 残留 `pub mod`）
  证明三门**各自都能报红**。

实测：
```
PASS(selftest): all three gates detect their synthetic violation.
  G1=1 G2=1 G3=1 rc=1
```
真树 `--strict` 全 clean、`bash -n` 语法 OK。
依据 AGENTS.md「新门必须先证明自己会失败」—— 此门是既有的且原先没有自证。

### 1.3 评审文档更新

`CORE-PLUGIN-REVIEW-FULL-2026-10-12.md`：
- 新增 §6.5 吸收清单（9 条纯规则全表）；
- P0-2 标记 ✅ 已执行（附实测值）。

## 2. 吸收总览（dsh-TUI → `nt_neocli/`）

9 个模块 / ~3,500 行 / 141 测试。全部零 I/O、无 `unsafe`、无 `unwrap/expect/panic`。

## 3. 验证

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib` | **13440 passed / 0 failed**（含我的 141） |
| `cargo clippy --all-targets` + 三 lint | 我的文件 **0 命中** |
| `check-crystal-plugins.sh --selftest` | **PASS**（G1=1 G2=1 G3=1） |
| `check-crystal-plugins.sh --strict`（真树） | 全 clean |

## 4. 仍未做的建议（诚实清单）

| 建议 | 状态 |
|---|---|
| P0-1 裁决两 L5 核心关系 | ⬜ **需作者输入**（设计意图 or 合并） |
| P0-2 能力树 / 技能审计的 selftest | ⬜ 仍缺（crystal-plugins 已补） |
| P1-1 四套插件机制统一命名 | ⬜ 文档有对照表，代码未改 |
| P1-2 零消费者插件接线/归档 | ⬜ 未做 |
| P2-1 serve 注册点不一致 | ⬜ 未做 |
| P2-2 同名消歧 / P2-3 薄壳标注 | ⬜ 未做 |

## 5. 提交

| commit | 内容 |
|---|---|
| `4b5aaf0b5` | 3 文件 / +336 −47（undo 模块 + 门 selftest） |
| `d8dafc3d2` | 1 文件（评审文档更新） |

`git show --stat` 自查：**只含我的文件，零他窗文件**。

## 6. 收工自查

- [x] `nt_worktree_gate.sh check` 已跑（`/private/tmp/nt_wt8` 非本会话所开）
- [x] 本会话**未开任何 worktree**
- [x] 本 handoff 已写
- [x] 本会话我的文件 **0 未提交**
- [x] 全程未碰他窗活跃文件
