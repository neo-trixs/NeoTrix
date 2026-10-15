# 剩余问题处置台账（2026-10-15 集中调查 + 自审）

> 承接前两窗：本窗全权调查剩余死链 + 自审方法论。
> **本窗最大产出不是数字，而是两个「差点骗过自己」的发现。**

## 一、⭐ 两个自审级发现

### 发现 1：我自己的还原脚本是破坏性的（368 行丢失）

为撤销"（当时路径）"污染，我写了「按 HEAD 行集回配」的还原脚本，
结果**误删 368 行**（HEAD 有、工作树没有的非空行，全被它判为"该删"），
94 个文件受影响——包括 AGENTS.md 里**活的命令行**。

**正确做法**（本窗最终采用）：`git checkout -- <file>` 整文件回滚，
或**逐串替换**（`python3 fix_one.py doc old new`，带行数守恒自检）。

⛔ **教训**：任何"原地文件重写"型还原都必须带**行数守恒断言**；
没有断言的还原，等于相信自己的正则不会失手——它会的。

### 发现 2：门的计数口径 ≠ 输出行数（曾让我差点误判）

门报 `80 paths` 但**实际输出 130 行** ⇒ 我一度以为"还有 50 条未分类"。
真相：输出含 known（已在基线的已裁决债）+ DEAD（账本外新增）两类，
而 `drift-count` 只读 DEAD 那一列。两个数都对，只是口径不同。
已在门输出里补一行写明，并注明消费方。

## 二、门的七处缺陷（全部带变异自证）

| # | 缺陷 | 假象形态 | 修法 |
|---|---|---|---|
| 1 | 前缀表缺 `plugins` | `plugins/scripts/ops/X.md` 被截成 `scripts/ops/X.md` | 加前缀 + 剔尾部截断 |
| 2 | 未剔省略号缩写 | `neotrix-core/.../x.rs` 当死链 | token 含 `...` 即跳过 |
| 3 | 未剔仓外绝对路径 | `/Users/…/x.md` 被抽成仓内形态 | 先收仓外路径再剔尾 |
| 4 | 未剔 URL 内部路径 | `https://github.com/…/crates/x` 被抽成仓内 `crates/x` | 先收 URL 全段 |
| 5 | 口径说明缺失 | 输出 130 行 vs 报 80，人误判"又欠 50" | 补一行口径说明 |
| 6 | 家目录路径被当本仓 | `~/.config/manicode/x.json` 被剥成 `config/…` | outside 补 `~/` ＋ 相接判据补 `*/.$p` |
| 7 | 裸域名 URL（无 scheme） | `code.claude.com/docs/en/hooks` 抽出 `docs/en/hooks` | 结构式域名+路径判据（非白名单） |

**累计消除假象约 −170 条**。每处都做了"去掉判据 ⇒ 数字回升"的变异自证。

## 三、文档侧处置（行数守恒、逐串替换）

已完成并提交：外部仓（xai/rutis/rea/opencode/karpathy/TORCH/mygo/
design-taste/MITRE）的仓内结构去 `crates/`、`docs/`、`skills/` 前缀，
改标「<仓名>仓内 <相对路径>」——这些文件**在本仓从未存在**，
改指是伪造、保留原样则是真债。

**安全机制**：本窗新增 `check-path-rewrite-safety.sh`（四判据：
双前缀/吞斜杠/正典指针/新增路径存在性）。本窗它**拦下我 3 次真实损坏**
（反引号嵌套、`codegen/xai-acp-lib` 被覆写成 `codegen/`、`.agents/skills/`
从 `/` 后重新抽取）——没有它，这些会直接提交进去。

## 四、剩余 80 的性质与处置建议

```
neotrix-core 24 ｜ plugins 21 ｜ skills 9 ｜ docs 8 ｜ config 6
sessions 5 ｜ crates 5 ｜ src-tauri 1 ｜ scripts 1
```

**逐条溯源后的定性**（不是猜，是 `[ -e ]` + 上下文取证）：

| 性质 | 条数 | 说明 | 建议 |
|---|---|---|---|
| 历史台账引已删文件 | ~30 | `DEBT-LEDGER`/`TERM-VIZ-MIGRATION`/`ORPHAN-CODE-AUDIT` 等**审计债表**记录当时的位置，文件现已删 | **入 baseline**（基线的正用途），不改文档 |
| 外部仓/站点路径残留 | ~20 | `docs/*.en.md`、`crates/rutis-dsh/*`、`skills/main/*` 等 | 同上前两批手法；但**他窗 2026-10-15 仍在新增同类** |
| 缩写路径（可改指） | ~15 | `plugins/nt_*.rs` → `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_*.rs`（真身已 find 验证） | 改指 |
| 家目录/运行时形态 | ~10 | `config/db/`、`config/mcp/`、`config/nextest.toml` | 部分已由门缺陷 6 处理 |
| 他窗新债 | 3~5 | 2026-10-15 新台账引入 | 告知 owner |

## 五、为什么不建议继续平推

1. **他窗在并发改同一批文件**（本窗回滚后仍有 528 文件 diff，其中
   md 部分与他窗重叠）⇒ 我继续改 = 并行改同文件，违反同文件不并行纪律。
2. **剩余大头是"历史台账引已删文件"** —— 它们**本该保留**（记录当时的
   审计发现），正确归宿是 baseline，不是改文档。
3. 剩余改动的边际收益已低于风险。

## 六、给下一窗的执行方案（按序）

| 步 | 动作 | 判据 | 成本 |
|---|---|---|---|
| 1 | 把剩余 80 条逐条定性后，凡「引已删文件的历史台账」进 `doc-drift-baseline.txt` | `[ -e ]` 不存在 + 来源文档是债表 | 40 min |
| 2 | 「缩写路径」类改指（真身 `find` 验证） | 目标文件 EXISTS | 20 min |
| 3 | 与他窗确认 `docs/*.en.md` 等外部仓清单是否统一去前缀 | 该批锁定在他窗新台账 | 10 min |
| 4 | drift 棘轮收到新实测值 | 干净检出 | 5 min |
| 5 | 若他窗收敛，跑一次全量 `check-naming` 收紧 | 干净检出 | 10 min |

## 七、门态（本窗末次实测）

```
cargo check -p neotrix --lib  → 0 error
cargo test  -p neotrix --lib  → 13564 passed / 0 failed
十一门 PASS（含新增 check-path-rewrite-safety）
drift 棘轮 88 → 80（--strict PASS）
```

## 八、提交链（本窗）

```
38f11948e  chore(gate-baseline): drift-count 88→80（含破坏性还原教训入账）
6ea8dea97  fix(doc-drift门第七处缺陷): 裸域名 URL 内部路径（变异自证 83 vs 80）
```