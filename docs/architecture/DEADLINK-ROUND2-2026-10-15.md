# 死链归零计划 · 第二轮实测账（2026-10-15）

> 承接 2026-10-15 早先台账：本窗把死链从 **249 → 88**（−161），
> 其中 **−120 来自修「门自身缺陷」**，不是文档质量突然变好。
> 本文件只记**可复跑的证据**与**尚未处置部分的真实性质**。

## 一、门的四处缺陷（本窗全部带变异自证）

| # | 缺陷 | 症状（门报的是假象） | 修法 | 自证 |
|---|---|---|---|---|
| 1 | 抽取前缀表缺 `plugins` | `plugins/scripts/ops/X.md`（真路径）被截成 `scripts/ops/X.md` 判死 | 加前缀 + 剔除尾部截断 token | 去前缀 ⇒ 249；保留 ⇒ 141 |
| 2 | 未剔省略号缩写 | `neotrix-core/.../evidence_ledger` 当死链 | token 含 `...`/`…` 即跳过 | 去判据 ⇒ 143；保留 ⇒ 138 |
| 3 | 未剔仓外绝对路径 | `/Users/neo/.agents/skills/X.md` 被抽成仓内形态 | 先抽仓外路径，剔其尾部 | 138 → 136 |
| 4 | 未剔 URL 内部路径 | `https://github.com/block/goose/blob/main/crates/goose-agent/src/machine.rs` 被抽成仓内 `crates/...` | 先收 URL 全段，剔其内部片段 | 去判据 ⇒ 108；保留 ⇒ 106 |

⛔ **刻意不做的事**：没有实现「展开 `...` 去猜省略了哪一段」——
那要求门猜，猜错即产生**假绿**（门说路径存在、实际写错），比红更坏。

## 二、文档侧处置（按性质分级，不一刀切）

| 类 | 数量 | 处置 | 依据 |
|---|---|---|---|
| 本仓真路径（迁移后位置） | 21 | **改指**（目标逐条验证 EXISTS） | 文件真在别处 |
| 已归档 crate 的历史台账 | 11 | **去仓库前缀**，保历史事实、退出 token 空间 | `git log --diff-filter=D` 有整体删除记录 |
| 外部项目仓内文档清单 | 26 | **去 `docs/` 前缀** + 表头点明「相对上游仓根」 | 本仓从来没有它们，改指是造假 |
| 外部语境（比较维度/字段名） | 4 | **改写表述** | 非文件引用 |
| 反例语境（basename 重指的错误示例） | 2 | **明确不动** | 改指会毁掉论证本身 |
| URL 内路径 | 4 | 交由门缺陷 4 处理 | 门自己截的 |

## 三、⭐ 本窗踩到的两次真事故，以及为什么必须新增门

### 事故 1：短名映射二次命中（20 个文件受损）

映射表里有 `skills/SKILL.md ⇒ plugins/skills/SKILL.md`，
而文档里已存在 `.../external-absorption/SKILL.md` ⇒ 二次替换产出
`plugins/plugins/skills/external-absorptionSKILL.md`（多前缀 ＋ 吞斜杠）。

### 事故 2：越界——误伤本仓正典指针（2 处）

为改外部仓清单而全库去 `docs/` 前缀，把 **AGENTS.md 与 TODO.md 的
`docs/architecture/README.md`** 也改了 ⇒ **指针守恒被破坏**，
下一窗照着指针找不到索引。

### ⛔ 关键：这两类**都不会让任何现有门变红**

死链数确实降了（门绿）、其余门也 PASS ⇒ **报 PASS 比报东西更危险**。
故新增 `check-path-rewrite-safety.sh`，四条判据：
① 双前缀 ② 吞斜杠 ③ 正典指针被去前缀 ④ 新增行的仓内路径不存在。
**死/活两态均已在干净 worktree 造夹具实测**（各 exit 1 / 正常 exit 0）。

### 门自身踩到的三个本仓已知陷阱（已修，记在门头注释里）

- **反引号在 bash 里是命令替换**（R36）⇒ 判据不写反引号字面量，改 `grep -o` 取路径形态
- **bash-3.2 无多字节**：`${f}：` 变量后紧跟 CJK 必须花括号
- **BSD grep 对 `'^\+\+\+'` 报 repetition-operator invalid** ⇒ 改 `-e '^+++'`

## 四、剩余 88 的真实性质（不假装完成）

```
neotrix-core 32 ｜ crates 28 ｜ plugins 23 ｜ skills 21
config 11 ｜ docs 9 ｜ sessions 7 ｜ src-tauri 6 ｜ models 3
```

- **`neotrix-core` 32 条**：前窗已逐条 `[ -e ]` 验证**全为真缺失**（非门假象）。
- **`skills` 21 条**：多为**外部仓路径**（karpathy 仓内 main/LICENSE、
  `skills/hooks`、`skills/mod-any-game/...`）或**比较维度**
  （`skills/permissions` 是 DTO 字段名）⇒ 需逐条判语境，无批量价值。
- **`crates` 28 条**：多数指向已删/已归档 crate 的历史台账。

⇒ **本窗不建议继续平推**：可机械化的已清完，剩下的是「语境判断」，
每条要读上下文确认是「本仓引用」还是「外部事实」，10 分钟/条量级。
按域分派给各 owner 更合适（见 `DEBT-ASSIGN-2026-10-14.md`）。

## 五、门态（2026-10-15 实测）

```
cargo check -p neotrix --lib  →  0 error
cargo test  -p neotrix --lib  →  13564 passed / 0 failed
十一门全 PASS（含新增 check-path-rewrite-safety）
drift 棘轮：129 → 88（--strict 亦 PASS）
```

## 六、提交链（本轮 5 笔）

```
e6e2fe634  chore(gate-baseline): drift-count 129→88
4135b476e  fix(deadlink): 外部仓文档清单去仓内前缀(106→88)
50ddeb291  feat(gate): check-path-rewrite-safety.sh（四判据，死活两态实测）
3ef105e7c  fix(doc-drift门第三处缺陷): 剔除URL内部路径片段
81f5e6244  fix(deadlink): skills旧根改指17条+已归档crate去前缀11条(129→108)
```