# Handoff 2026-10-14（窗口：全权执行前窗遗留 5 项）

## 本窗做了什么（一句话）

前窗交接的 5 项待办**逐条处置完毕**：修了一个**门自身的缺陷**（死链 249→141）、
核实 neocli 已由他窗完成、完成 L1 分域第一刀（`nt_infra` 域 13 文件）、
建成 L2 逆向工程能力面（9 测试）、如实记录两处 404。

## 提交链（7 笔，全部 `--only` 点名）

```
0bd264b4c  docs(closeout): 台账
30f707e8e  feat(re-能力面): L2 感知层 re 域
c727346f0  fix(分域收尾): 僵尸副本6文件+hub别名模块
df70dc9e6  refactor(L1分域): 8消费文件引用跟随
ab9a74f16  refactor(L1分域第一刀): nt_infra 子域
3550d9987  docs(path-migration): 45文件
e9d5cbae9  fix(doc-drift门): 249→141
```

## ⭐ 最重要的发现：死链的真根因是门不是文档

`check-doc-drift.sh` 的抽取正则里 `scripts` 是独立分支，文档写
`plugins/scripts/ops/PATCHING.md`（迁移后的**真路径**）时，`\b` 在 `/` 后成立
⇒ 门抽出**尾部子串** `scripts/ops/PATCHING.md` 判死，而该文件真实存在。

**门报的死链是它自己截出来的碎片。** 变异自证：去掉 `plugins` 前缀 ⇒ 回到
249；保留 ⇒ 141。

> 教训可复用：**看到"大量同类死链"时，先证伪"是否门自己截错"**，
> 逐条 `[ -e "$p" ]` 验证存在性是最低成本的判据。

## 三条纪律的实际兑现

1. **新门/改判据必须自证会红** ⇒ 变异探针做了，且**立即提交**（不留工作树）。
2. **不 `--no-verify` 绕过门** ⇒ pre-commit 拦下 13 个无 `nt_` 前缀文件后，
   改为**改名保留前缀**（`tracing.rs`→`nt_tracing.rs`）过门。
   这改变了我的原设计，但门的判据是对的。
3. **`git stash` 对照法有陷阱** ⇒ stash 后测试 0 错、pop 后 18 错，
   一度指向"我引入的"，实际是**增量编译缓存**（`touch lib.rs` 后消失）。
   ⛔ 任何 stash 基线对照必须配 fresh 编译。

## 他窗 WIP：一律不代改，只定位

| 项 | 文件 | 状态 |
|---|---|---|
| DPO 测试 2 红 | `nt_crystal_smelter.rs` / `nt_crystal_dialogue.rs` | 进行中 |
| `format!` 18 处修复 | `nt_mind/…/build_context.rs` 等 3 文件 | 修好在 worktree `6c940b10a`，**未合** |
| `plugins_dispatchable` 字段 | `nt_core.rs` / `nt_crystal_serve.rs` | 修好在 worktree `0824eff99`，**未合** |
| 死链余 141 | 七域 owner | 见 `DEBT-ASSIGN-2026-10-14.md` |

### worktree 里的两笔待合（本窗已修好，他窗收敛后可直接 cherry-pick）

```
0824eff99  fix(neobot前置): hub别名 + plugins_dispatchable 前后端闭环
6c940b10a  fix(test-原生): 18处format!漏{}占位符
```
⚠️ 两笔都可能与他窗后续改动冲突；冲突时**以他窗为准**，
本窗修改点是注释里的 `NTS-B10`/`HEAD 原生` 字样与字段声明。

## 门态（2026-10-14 实测）

- `cargo check -p neotrix --lib`：**0 error**
- `cargo test -p neotrix --lib`：13546 过 / **2 红（DPO，他窗）**
- PASS：layer-deps / orphan-dirs / doc-drift / drift-count
- deadlink：141 paths / 1149 mentions（棘轮基线待更新）

## 下一窗建议（按优先级）

1. **DPO 收敛后合入那两笔 worktree 提交** ⇒ 全量测试应转 13546/13546 全绿。
2. **死链 141 分账**：按七域各改 1–2 条引用即可见账下降；
   `plugins/scripts/*` 14 条是真缺失，需恢复或改引用。
3. **L1 分域第二刀**：`nt_act` 内子域已成形（trade/geo_seo/code/…），
   `l1_action/nt_io` 182 文件待分。**沿用本窗做法**：独立 worktree、
   单域单提交、双遍 `cargo clean && cargo build`。
4. **RE 域接线**：当前只有契约层，`nt_re_capability` 零生产消费者。
   若要做成真能力，需①注入真实探测器（`which`/`--version`）②至少一个 adapter
   （建议 jadx，纯 CLI 输出好解析）。⚠️ 按 R-P79，**没有消费者就不算建成**。

## 收工自查

- [x] `nt_worktree_gate.sh check` 通过（worktree 列表仅主树）
- [x] 自开 worktree（nt-verify / nt-split）已 prune
- [x] 改过 `.rs` 已重跑 `nt_lock_audit.py`（可疑 0 处）
- [x] 六门实测带时间戳
- [x] 本窗文件归属已逐笔核对（45 文件纯迁移 vs 4 混 WIP 主动排除）