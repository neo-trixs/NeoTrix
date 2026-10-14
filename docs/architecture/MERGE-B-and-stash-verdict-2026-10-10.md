# merge-b 与 stash 处置裁定（2026-10-10）

> 三件事的结论：**cherry-pick 两笔提交是错的（已验证推翻）**、merge-b 判为**废弃保留**、
> 三个 stash **锚定后原样封存**。全部结论基于实测，非推断。

## 1. ⛔ 否决原计划：两笔提交都**不该** cherry-pick 回主树

上一轮我建议「只取那两笔已锚定的修复提交」。动手前逐项核实，**该建议被证伪**：

### ① `0f9933b6`（删孤儿 + 拓扑重算）—— 会**倒退**正确数据

| | 主树 | merge-b |
|---|---|---|
| `neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs` | **已不存在**（回流已完成，只剩 `neotrix/mod.rs`） | 存在（孤儿） |
| `CODE-TOPOLOGY.md` 的 `l5_cognition` | **712**（2026-10-10 重生成，三方核对一致） | 698 |

⇒ 孤儿在主树**已无对应物**可删；而拓扑文档 cherry-pick 会把刚校准的 712 **倒灌回 698**。
**净效果为负，不做。**

### ② `a15fe15c`（Cargo.lock 修复）—— 修的是**主树不存在**的断裂

Agent 1 的论证本身是对的（在其树内 `cargo metadata --locked` 由 101 转 0），
但结论**不可外推**：

| | 主树 | merge-b |
|---|---|---|
| `apps/neobot-desktop` 是否 workspace member | **否** | 是 |
| lock 中 tauri / neobot-desktop 条目 | 0 / 0 | 修复前 0 / 0，修复后 1 / 1 |
| `cargo metadata --locked --offline` | **rc=0**（未损坏） | 修复前 rc=101 |

⇒ 主树**根本没有这个 member**，lock 里没有 tauri 是**正确**而非损坏。
该修复只对 merge-b 自己的树有意义。**不做。**

> ⛔ 教训：`cargo metadata --locked` 退出码是**树相关**的判据，
> 在 A 树成立不代表 B 树成立。**先证明缺陷在目标树存在，再谈修**——
> 否则会把针对别处的修复搬进一个无此问题的树里，制造无谓 diff。

## 2. merge-b 判定：**废弃，但保留**（不删）

- 落后主树 **1048 个提交**；其回流目标（第二棵逃逸树）在主树**已完成**。
- 自身 3 处改动已提交并由 tag 保活（见 §4），**数据风险已解除**。
- ⛔ **仍不删除 worktree**：体量仅 66M，删除收益极小，而 `.git` 摘除属不可逆动作。
  真实风险（提交被 gc）已由 tag 消除，删除不解决任何新问题。
- 后续如需清理，须过双闸：先给 HEAD 建分支/tag（现已有 tag），再按 R-DISK-5 patch 兜底。

## 3. 三个 stash：**原样封存 + 加锚**，不 pop

有意封存（各自消息写明合入时机），**pop 会与当前已提交的真实历史冲突**。

| stash | 内容 | 文件数 | 处置 |
|---|---|---|---|
| `stash@{0}` | neobot-desktop IPC 命令（等后端重构） | 46 | 封存 |
| `stash@{1}` | plugin registry / model pool | 6 | 封存 |
| `stash@{2}` | preflight-20260928 四天多窗口产出 | 998（含 239 未跟踪） | 封存 |

- `refs/stash` 存在 ⇒ 三个 stash 均由**真 ref** 保活，不依赖 reflog。
- 已各加 tag，使内容在 `stash drop/clear` 后**依然可达**。
- ⛔ `stash@{2}` 的外部备份 `/tmp/nt-backup-20260928` 已随 /tmp 清空消失，
  但内容在本仓 git 对象中完好——**tag 即新的持久备份**。

## 4. 锚点清单（均为纯增量，只增不减）

```
salvage/merge-b-1a48ecd33   原本 0 ref，prune + gc 即永久丢失（实测 for-each-ref = 0）
salvage/merge-b-0f9933b6   孤儿删除 + 拓扑重算
salvage/merge-b-a15fe15c   merge-b 树内 Cargo.lock 修复（⛔ 不回主树）
salvage/stash-0 / -1 / -2   三个封存 stash
```

## 5. 复核

```bash
git tag -l 'salvage/*'
git for-each-ref --contains <任一锚点>       # 应各 ≥1
cargo metadata --locked --offline >/dev/null; echo $?   # 主树应为 0
```
