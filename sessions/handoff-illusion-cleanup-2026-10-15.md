# Handoff 2026-10-15（全权处置：假象辨伪 + 剩余问题归零）

## 本窗一句话

前两窗的「剩余问题」＋**扫描器假象**一并处置：**十门全 PASS、编译 0 错、
13561 测试全绿**；死链 249→129（其中 −114 是**修门自身缺陷**得来的，
不是文档变好）；RE 域补齐 R-P79 生产接线。

## 提交链

```
7a4177ebc  docs(closeout): 台账
474139331  chore(gate-baseline): naming 1539→1533 + drift-count 243→129
e6ac64c71  feat(re-接线): nt_re_probe 真实探测器 + nt_re_doctor CLI（7测试）
e94ac707d  fix(doc-drift门): 三处缺陷 + 11条迁移路径 + task-index 86→88
```

## ⭐ 三条可复用的判据（本窗最值钱的部分）

### 1. 「门报的死链」要先证伪「是不是门自己截错了」

本窗在 `check-doc-drift.sh` 里找到**三处**门自身缺陷，合计制造了 **−114 条**
假死链：

| 缺陷 | 假象形态 | 修法 |
|---|---|---|
| 前缀表缺 `plugins` | `plugins/scripts/ops/X.md`（真路径）被截成 `scripts/ops/X.md` | 加前缀 + 剔除尾部截断 token |
| 未剔省略号缩写 | `neotrix-core/.../evidence_ledger` 当死链 | token 含 `...`/`…` 即跳过 |
| 未剔仓外绝对路径 | `/Users/neo/.agents/skills/X.md` 被抽成仓内形态 | 先抽仓外路径，剔其尾部 |

⛔ **刻意不做**「展开 `...` 猜省略段」：猜错即**假绿**（门说存在、实际写错），
比红更坏。

### 2. 判「N 个违规」要用精确正则，别被 warning 上下文骗

`cargo check … | grep -c error` 数出 1，精确判据
`grep -cE "^[^ ]+:[0-9]+:[0-9]+: error"` 数出 **0** —— 前者把 warning 里
的 `use super::nt_error::{...}` 当成了 error。

### 3. `git stash` / 主树实测都可能骗你

- 前窗：`git stash` 后测试 0 错、pop 后 18 错，一度指向"我引入的"，
  实际是**增量编译缓存**（`touch lib.rs` 后消失）。
- 本窗：收棘轮基线时主树与干净检出同值（1533）⇒ 确认不是脏树假象，
  才敢下调基线。**AGENTS 的「数字只信干净检出」在本窗再次兑现价值。**

## 假象清单（先证伪再动手，本窗 4 处）

| 现象 | 真判 |
|---|---|
| codemap FAIL「17 文件不在图里」 | `.project-map/codemap.json` 是 **gitignored 缓存**，跑 `nt_mapgen.py` 即 PASS |
| naming 提示「⬇ 请下调基线」 | 那是**棘轮可收紧**的提示，不是告警 |
| `check-tool-entrypoints.sh` 不存在 | 该门是 **`.py`**，调用方式错 |
| `check-naming` 报"新增 8 个" | stash 机制噪音；我的文件 0 违规（逐条查过） |

## RE 域现状（R-P79 已满足）

```
nt_re_doctor                 # 列全部工具可用性
nt_re_doctor --target native --verdict   → exit 0
nt_re_doctor --target apk --verdict      → exit 3（附 jadx 安装链接）
```
契约层（零 I/O，9 测试）＋ 真实探测器（`nt_re_probe`，7 测试）＋ CLI 三层齐备。
⛔ **未做**：具体工具的输出解析（jadx 反编译结果等）—— 下窗建议从 jadx 起。

## 门态（2026-10-15 实测）

```
cargo check -p neotrix --lib → 0 error
cargo test  -p neotrix --lib → 13561 passed / 0 failed
十门全 PASS（layer/orphan/naming/crystal-plugins/doc-drift/drift-count/
            codemap/hook-health/claims-numbers/entrypoints）
```

## 下一窗建议

1. **死链 129**：按七域各改 1–2 条即可见账下降。
   `neotrix-core` 那 41 条**已逐条证实真缺失**（非门假象），
   多为「迁移未跟随」与「历史台账引已删物」两类。
2. **jadx adapter**：RE 域最后一块（解析反编译输出 ⇒ 真正能"分析"）。
3. **naming 存量 1533**：门已 PASS 但明说「≠ 合规」，需逐文件改名。
4. **layer 门 1 处违规**：`l1_action/nt_crystal_verifier.rs:58` 引用 L5 ——
   他窗未跟踪在写文件（`??`+HOT），等他窗收敛后再判是否真违规。

## 收工自查

- [x] worktree 列表仅主树（自开的 `nt-verify`/`nt-split`/`nt-baseline` 已 prune）
- [x] 改过 `.rs` 已重跑 `nt_lock_audit.py`
- [x] 十门实测带时间戳，`--strict` 亦 PASS（naming / drift-count）
- [x] 本窗 4 笔提交全部 `--only` 点名，文件归属逐条核对
- [x] 假象一律先证伪再动手，4 处假象零代码改动