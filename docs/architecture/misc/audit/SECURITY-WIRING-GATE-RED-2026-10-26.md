# Security-wiring 门既存红：173 条新增的归因（2026-10-26）

## 结论先行

`plugins/scripts/ops/nt_security_wiring.py --strict` 在 **clean HEAD** 上 rc=1
（新增 173：ZERO_CONSUMER 108 / PATH_ONLY 57 / TEST_ONLY 8）。

这不是本批引入的缺陷：本批只往 `security-wiring-baseline.txt` 追加了 8 行 R1 登记，
而**往基线里加条目只能减少判红、不可能增加判红** —— 追加前后该门输出逐字相同
（干净检出差量实验，见下）。红线是**存量**，成因是基线未随代码刷新。

## 归因：基线刷新滞后

| 事实 | 证据 |
|---|---|
| 基线最后被改动 | `546f7dcdf`（2026-10-21，`fix(zero-consumer): 订正「下划线 = 私有」的误判`） |
| 之后提交的 `.rs` | `git log --since=2026-10-19 --name-only -- '*.rs'` ≈ **1826** |
| 基线条目 | 2152（HEAD） |
| 当前发现 | 2295 |

⇒ 五天里新增的 pub 资产全部落在基线外 ⇒ 判红。这与
`TODO.yml`（`.bak-before-trackc-20261023`）里 `security-wiring-gate-preexisting-red`
记的「新增 76 条，非本窗引入」是**同一机制的延续**，量已从 76 涨到 173。

## 这 173 条是真死还是误报？（逐条复核，非抽样）

用门自己的掩码器与 `prod_and_test()` 重建语料（3021 文件，口径与门一致），
对 173 条逐条找「生产区里紧跟左括号的调用」：

| 类别 | 条数 | 说明 |
|---|---|---|
| 真零消费者（`ZERO_CONSUMER` 判据成立） | 156 | 生产区无任何调用，仅测试或仅 `pub use` 再导出 |
| 同名遮蔽（非误报） | 17 | 调用方文件确实出现同名标识符，但那是**局部变量 / 字段 / 形参**，不是对该资产的调用 |

17 条同名遮蔽的样本（门判「无调用」是正确的，勿据此改门）：

- `nt_anonymity_pool.rs::geo_count` ← `nt_crawl_geo.rs:89` 是 `let mut geo_count = 0usize;`
- `nt_gateway_middleware.rs::streamed` ← `nt_channel_dispatch.rs:815` 是 `let streamed = ...`
- `nt_self_regulation.rs::used` ← `bin/nt_crystal_serve.rs:1949` 是 `let mut used: usize = 0;`
- `nt_persona_decision.rs::is_hard_constraint_kind` ← `mod.rs` 只 `pub use` 再导出，无调用

唯一需要**语义判断**的两条（其余 171 条是机械判定）：

- `nt_neocode_session_core.rs::admit_prompt` / `try_admit_prompt`
  —— 在 `crates/nt-neocode-rules/src/lib.rs:215-216` 被 `pub use` 再导出，但全仓
  **零调用**（`rg_reliable.py` 带对照探针：`pattern='admit_prompt' hits=37 trusted=True`，
  37 命中全部落在定义文件、doc 注释与那条 `pub use`）。这正是交接件里
  「session-core 执行面接线仍属既有登记项（`TODO.yml:absorb-opencode`）」的同一块。

⇒ **判据无需修**：门把这 173 条判成未接线是**对的**。

## 为什么不能靠「重算基线」糊过去

`nt_security_wiring.py --baseline` 会把当前 2295 条**全部合法化**（含这 173 条）。
项目既有教训（`AGENTS.md`「新门必须先证明自己会失败」/「报 PASS 比报东西更危险」）
明确指出：让门变绿而不消除缺陷，等于把缺陷藏进基线。所以本批**不重算基线**。

## 处置（下一步，非本批范围）

按「审计问题即时解决」的口径，这 173 条须逐条落到三选一：① 接线 ② 删除 ③ 显式 design-only。
优先级建议（按消费价值，不按目录）：

1. **先接 17 条同名遮蔽里真正有价值的**：它们是「已有生产语义、只差一次调用」的候选，
   开码即可确认，成本最低。
2. **`admit_prompt` / `try_admit_prompt`**：随 `absorb-opencode` 的 session-core 执行面
   接线一起做（接上就有真实消费者），不单独下线。
3. **剩下真零消费者**：按 `zero-consumer-pub-api-batch9` 的口径逐条 adjudication，
   进 R1 基线或删；每 20~30 条一个批次，落 `docs/architecture/misc/audit/`。

验收：`nt_security_wiring.py --strict` rc=0，且 `--ledger` 的 pending-review 归零。

## 复现命令

```sh
# 干净检出上的红线（勿在主工作树跑：他窗 WIP 会掺入）
git worktree add --detach /tmp/ntprobe HEAD
python3 plugins/scripts/ops/nt_security_wiring.py --strict   # rc=1, 新增 173

# 对照实验：追加 8 行 R1 前后逐字相同 ⇒ 本批不是成因
```
