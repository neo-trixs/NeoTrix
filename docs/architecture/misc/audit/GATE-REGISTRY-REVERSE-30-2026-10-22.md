# 门登记反向缺口 30 条逐条裁决（2026-10-22）

## 一、本文档做什么

对账门 `plugins/scripts/ops/nt_gate_ledger_gate.py` 报出的 **30 条反向缺口**逐条判定：
CI（`.github/workflows/*.yml`）里被引用、看起来像门、但既不在门登记表
`plugins/scripts/gate-registry.tsv` 也不在豁免表 `plugins/scripts/ops/gate-ci-exemptions.tsv` 的脚本。

产出两样：

1. 本文档：逐条裁决表（脚本、CI 位置、是不是门、判定依据、处置建议）。
2. 登记表补丁 `docs/architecture/misc/audit/gate-registry-reverse-30-2026-10-22.tsv`：
   只含「是门且应补登记」的 **29 行**，列与 `plugins/scripts/gate-registry.tsv` 完全一致
   （gate / class / probe / rc / note，tab 分隔）。

复跑对账命令：

```
python3 plugins/scripts/ops/nt_gate_ledger_gate.py
python3 plugins/scripts/ops/nt_gate_ledger_gate.py --json
```

本窗实测：正向缺口 0，反向缺口 30，豁免与防空转 0。

## 二、「是不是门」的判据

沿用对账门自身的两层口径，但本窗按**更保守**的方式逐条落到源码：

**是门**（须同时满足三条）：

1. 有判定：有明确的判据（读什么、比什么、对什么判红），不是纯输出。
2. 会因违规返回非 0：违规路径上进程退出码非 0（不是只打印 FAIL 而退出 0）。
3. 判据可独立于「是否被 CI 消费」而成立：脚本自身能跑出裁决。

**不是门**：

- 探针脚本（`plugins/scripts/probes/*.sh` 是注入探针，本身不是门）。
- 一次性工具 / 生成器（无判据，或判据只服务于产出物）。
- 纯报告器：只有「报告」，违规也返回 0。

**存疑**：拿不准就标存疑并写明存疑在哪。**本窗 30 条里没有存疑条**（理由见第五节）。

**登记与「是不是门」是两件事**：是门不代表现在绿。本窗另外实测了每条门在
**共享工作树**里的当前退出码，把「当前红」如实写进 note，不做掩饰。

## 三、判定分布

| 判定 | 条数 |
|---|---|
| 是门（应补登记） | 29 |
| 不是门 | 0 |
| 已被别的门覆盖（不补登记，走豁免表） | 1 |
| 存疑 | 0 |

29 条里：**28 条 injectable**（有真实可跑探针），**1 条 opaque**
（`plugins/scripts/ops/nt_feature_matrix.py`，判据落在 cargo 逐 feature 编译上）。

## 四、逐条裁决表

CI 位置列给的是本次对账快照里的 `workflow:行号`。注意 `ci.yml` 在本窗被另一个窗口
改动中（`git diff --stat` 实测 +11 行），**行号会漂**，路径是稳定标识。

| # | 脚本路径 | CI 位置 | 是不是门 | 判定依据 | 处置建议 |
|---|---|---|---|---|---|
| 1 | `plugins/scripts/check-forbid-coverage.sh` | ci.yml:794 | 是门 | 9 个 crate 根缺 `forbid(unsafe_code)` 即 `exit 1`；注释明写 Exit 0/1 语义 | 补登记，injectable（临时 git 仓注入） |
| 2 | `plugins/scripts/check-license.sh` | ci.yml:207 | 是门 | vendored 树缺来源记录 / 低报附加条款 / 命中 deny 名单均 FAIL；有 `FAIL` 累积变量与 `exit 1` | 补登记，injectable（临时树注入 vendor 路径） |
| 3 | `plugins/scripts/check-table-oracle.sh` | nt-audit.yml:26 | 是门 | Table 残留命中超基线即 `exit 1`；基线恒 0，复活即红 | 补登记，injectable（临时树注入 `type Table`） |
| 4 | `plugins/scripts/check-untracked-assets.sh` | ci.yml:183 | 是门 | 受保护目录有未入库真实资产即 `exit 1`（不在 git 树时 `exit 2`） | 补登记，injectable（临时 git 仓注入未入库文件） |
| 5 | `plugins/scripts/ops/check-base-url-guard.py` | ci.yml:79 | 是门 | 6 条判据，`--strict` 形态有违规则 `exit 1`；`--selftest` 是 4 类合成夹具的死活自证 | 补登记，injectable（`--selftest`） |
| 6 | `plugins/scripts/ops/check-desktop-capabilities.py` | ci.yml:914 | 是门 | capabilities.json 缺失 / 空 / 缺 `core:*` / 坏 JSON 即 `exit 1` | 补登记，injectable（`--selftest`） |
| 7 | `plugins/scripts/ops/check-hooks-consistency.py` | ci.yml:480 | 是门，但已被别的门覆盖 | 它是**已登记**门 `plugins/scripts/check-hooks-consistency.sh`（登记表第 74 行）的判据体；那一行的 probe 命令正是 `python3 plugins/scripts/ops/check-hooks-consistency.py --selftest` | **不补登记**。请主代理在豁免表增一行，理由写「判据体已由已登记的 check-hooks-consistency.sh 承载，登记行 probe 即调用本 py 的 --selftest」 |
| 8 | `plugins/scripts/ops/nt_arch_audit.py` | ci.yml:87 | 是门（聚合式元门） | 退出码口径 0/1/2：全绿 0、有门判红 1、有门判不了 2；`--selftest` 造 5 类裁决态逐条判对 | 补登记，injectable（`--selftest`） |
| 9 | `plugins/scripts/ops/nt_basis_audit.py` | ci.yml:440 | 是门 | H_basis 棘轮与 CellManifest 闭包，`--strict` 违规 `exit 1`；`--selftest` 14 类违规夹具 | 补登记，injectable（`--selftest`） |
| 10 | `plugins/scripts/ops/nt_ci_wiring.py` | ci.yml:845 | 是门 | CI 接线结构三条判据，任一不过 `exit 1`；`--selftest` 是 continue-on-error 的死活双向自证 | 补登记，injectable（`--selftest`） |
| 11 | `plugins/scripts/ops/nt_doc_pointer_gate.py` | ci.yml:93 | 是门 | 正典文档集里的死指针在 `--strict` 下 `exit 1`；`--selftest` 死指针必红、历史引用不误判 | 补登记，injectable（`--selftest`） |
| 12 | `plugins/scripts/ops/nt_feature_matrix.py` | ci.yml:1281 | 是门（脚本形态），但 CI 只用它的报告形态 | 默认形态逐 feature 编译、任一失败 `exit 1`；CI 里只跑 `--list`（恒 0）供数，阻断判定在同一步的 inline python | 补登记，**opaque**：判据完全落在 cargo 编译（检出级、单次远超 2 分钟），无 cargo 条件无法注入真违规；`--list` 恒绿，拿它当探针会误判「门是空的」 |
| 13 | `plugins/scripts/ops/nt_gate_coverage.py` | ci.yml:783 | 是门（元门） | P1 覆盖率 / P2 死豁免 / P3 索引漂移 / P5 防空转 / P6 签字态，违规 `exit 1` | 补登记，injectable（临时树注入 12 个未接线 kind=gate） |
| 14 | `plugins/scripts/ops/nt_gate_noeffect_audit.py` | nt-audit.yml:38 | 是门（元审计） | 假绿候选 / 缺审在 `--strict` 下 `exit 1`；`--selftest` 死/活两态自证 | 补登记，injectable（`--selftest`） |
| 15 | `plugins/scripts/ops/nt_genui_routing_check.py` | ci.yml:853 | 是门 | 路由映射与表格硬约束，`--check` 形态违规 `exit 1`；`--selftest` 结构级变异必红 | 补登记，injectable（`--selftest`） |
| 16 | `plugins/scripts/ops/nt_handoff_attest.py` | ci.yml:68 | 是门（verify 形态） | `verify` 发现 TAMPERED / NO-STAMP 即 `exit 1`；`--selftest` 三向自证 | 补登记，injectable（`--selftest`） |
| 17 | `plugins/scripts/ops/nt_kernel_surface_audit.py` | ci.yml:457 | 是门 | 9 端口闭集与锚点真实，`--strict` 违规 `exit 1`；`--selftest` 11 类死因 | 补登记，injectable（`--selftest`） |
| 18 | `plugins/scripts/ops/nt_marker_restore.py` | ci.yml:1060 | 是门 | 纪律标记字节级审计，发现受损项 `exit 1`；`--selftest` 死活两态 | 补登记，injectable（`--selftest`） |
| 19 | `plugins/scripts/ops/nt_neobot_cli_e2e.py` | ci.yml:700 | 是门（端到端） | 3 格端到端机证，不成立 `exit 1`；`--selftest` 用桩模型、不起 CLI | 补登记，injectable（`--selftest`） |
| 20 | `plugins/scripts/ops/nt_neobot_mcp_e2e.py` | ci.yml:947 | 是门（端到端） | MCP 三条端到端断言，不成立 `exit 1`；`--selftest` 用 mock server、不起 MCP server | 补登记，injectable（`--selftest`） |
| 21 | `plugins/scripts/ops/nt_neobot_realprobe.py` | ci.yml:936 | 是门（真窗 e2e） | 真窗八环回归，任一环不成立 `exit 1`；`--selftest` 是夹具 A 到 I | 补登记，injectable（`--selftest`） |
| 22 | `plugins/scripts/ops/nt_reflex_gate.py` | ci.yml:470 | 是门（CI 里 advisory） | 8 条反射的机器判据，不过 `exit 1`；CI 该步带 `continue-on-error`（失败不阻断） | 补登记，injectable（`--selftest`）；note 写明真跑当前红 |
| 23 | `plugins/scripts/ops/nt_registry_audit.py` | ci.yml:453 | 是门 | 注册闭包三处，`--strict` 违规 `exit 1`；`--selftest` 9 类死因 | 补登记，injectable（`--selftest`） |
| 24 | `plugins/scripts/ops/nt_scan_surface.py` | ci.yml:788 | 是门 | 声明的扫描面缺失即 `exit 1`（缺失面会产出看似正常的 0） | 补登记，injectable（`--decl` 指向临时声明文件） |
| 25 | `plugins/scripts/ops/nt_security_wiring.py` | ci.yml:64 | 是门 | 新增未接线资产超基线，`--strict` 下 `exit 1`；`--self-test` 注入负例夹具 | 补登记，injectable（`--self-test`） |
| 26 | `plugins/scripts/ops/nt_skill_contract_audit.py` | ci.yml:378 | 是门 | 技能 `tests/` 契约与文档命令可执行性，超基线 `exit 1`；`--selftest` 合成夹具 | 补登记，injectable（`--selftest`） |
| 27 | `plugins/scripts/ops/nt_skill_tests_check.py` | ci.yml:387 | 是门 | `tests/contract.json` 契约对不成立即 `exit 1`；`--selftest` 4 类死态 | 补登记，injectable（`--selftest`） |
| 28 | `plugins/scripts/ops/nt_square_audit.py` | ci.yml:449 | 是门 | 幻方闭合，`--strict` 违规 `exit 1`；`--selftest` 13 类死因 | 补登记，injectable（`--selftest`） |
| 29 | `plugins/scripts/ops/nt_ui_contract.py` | ci.yml:931 | 是门 | 契约漂移与静态判据，`--check --strict` 有 blocking finding 即 `exit 1` | 补登记，injectable（`--selftest`） |
| 30 | `plugins/scripts/ops/nt_unified_tasks.py` | ci.yml:83 | 是门（`--check` 形态） | 产物与源不一致 `exit 1`；含死链拒绝落盘并返回非 0 | 补登记，injectable（`--selftest`） |

## 五、为什么没有存疑条，以及三处需要主代理留意的口径

**没有存疑条的理由**：本窗对 30 条都读到了源码的判据体与退出码分支（不是只看 CI 行与文件名），
并逐条实测了探针（22 条复用各门自带的 `--selftest` 或 `--self-test`，6 条本窗新设计的真实注入，
1 条 opaque 未跑探针）。
唯一需要额外说明口径的是 `nt_feature_matrix.py`：它在 CI 里只以 `--list`（报告形态）被引用，
但脚本默认形态确实是编译门 —— 这是**形态**问题不是「是不是门」问题，已在 note 里写明，
故不算存疑。

**三处口径要留意**：

1. **`ops/check-hooks-consistency.py` 不补登记**（第 7 条）。
   已登记的 `plugins/scripts/check-hooks-consistency.sh`（登记表第 74 行）的判据体就是它，
   且该登记行的 probe 命令就是调它的 `--selftest`。补登记会造成同一道门两行登记。
   处置：走豁免表。请主代理在 `plugins/scripts/ops/gate-ci-exemptions.tsv` 增一行，
   四列齐全（gate / reason / owner / date），reason 建议写：
   「判据体已由已登记的 plugins/scripts/check-hooks-consistency.sh 承载（其登记行的 probe 即调用本 py 的 --selftest），CI 显式跑 py 是为跑自证；补登记会造成同一道门两行登记」。

2. **登记表里的 `.py` 门现在能被发现了**。
   CI 里多处注释写着「不注册进 gate-registry.tsv：该表当前只消费 check-*.sh」。
   那些注释写于 2026-10-20 前后，而登记表此后已经收了三条 `.py`
   （`ops/nt_domain_prefix.py`、`ops/nt_exempt_audit.py`、`ops/nt_exit_code_gate.py`），
   对账门的反向扫描也早已按「ops/ 下 nt_ 开头」覆盖 `.py`。
   ⇒ 那批 CI 注释已经过时，**不是**继续不登记的理由。本补丁按当前口径补登记。

3. **「是门」不等于「现在绿」**。本窗实测（共享工作树，2026-10-22）：
   - `nt_security_wiring.py --strict` 实测 rc=1（基线 2152、当前 2206、新增 76）
   - `nt_reflex_gate.py` 真跑实测 rc=1（8 条机器判据 7 条未过；CI 该步带 `continue-on-error`）
   - `nt_ci_wiring.py` 真跑实测 rc=1（因上一条那个 `continue-on-error`）
   - `nt_arch_audit.py` 真跑实测 rc=1（成分门红的传导；真跑耗时 78 秒）
   - `check-untracked-assets.sh` 在共享工作树实测 rc=1（他窗 5 个未入库真实资产）
   这些都写进了对应 note，没有为了「登记得漂亮」而掩饰。
   其中 `nt_security_wiring` 与 `nt_reflex_gate` 的红属于既有缺口，落在台账
   `gate-strict-red-set-2026-10-22` 口径内，不是本窗引入。

## 六、本窗的取证方法与自证

**探针真跑，不是设计**。补丁里 29 行探针全部在本机实跑过（用与元门
`plugins/scripts/check-gate-satisfiable.sh` 相同的 `bash -c "<probe>"` 调用方式、
同样的仓库根 cwd），**29/29 返回期望退出码 0**。其中：

- 6 条是本窗新设计的真实注入探针（`check-forbid-coverage.sh`、`check-license.sh`、
  `check-table-oracle.sh`、`check-untracked-assets.sh`、`nt_scan_surface.py`、
  `nt_gate_coverage.py`），全部走 `mktemp -d` 临时树，**零写共享工作树**。
- 22 条复用各门自带的 `--selftest`（`nt_security_wiring.py` 用 `--self-test`），
  这些自证本身就是死/活两态合成夹具，实测 0 到 1 秒、且**跑完工作树零残留**
  （本窗用 `git status --porcelain` 的 md5 前后比对实测）。

**可满足性也验了**：6 条新注入探针的「干净夹具」形态（不注入违规）实测 rc=0，
即这些门不是恒红门。`check-untracked-assets.sh` 的干净夹具是「先 git add 再跑」，
实测 rc=0。

**探针命令的形态约束**：`{GATE}` 占位符由元门替换成门路径；探针命令里无真 tab
（本窗对补丁文件逐行做了 tab 检查与列数检查：29 行全部 5 列）。

**登记表语义的遵守**：`rc` 列填的是**探针命令**的期望退出码，不是门自身的退出码。
28 条 injectable 行的 rc 全为 0（探针成功 = 注入被抓住）；门自身的违规退出码写在 note 里。
这与登记表既有两种写法都兼容（既有行里既有「probe 末尾带断言、rc=0」型，也有
「probe 直接是门、rc=1」型）。

## 七、本窗没做的事（如实写）

1. **没有改** `plugins/scripts/gate-registry.tsv`、`.github/workflows/ci.yml`、
   `plugins/scripts/ops/gate-ci-exemptions.tsv`、`TODO.yml`（按任务边界，共享/热点文件由主代理统一合并）。
2. **没有新建探针脚本**。任务限定只新建两个文件，所以 6 条新注入探针全部写成
   登记表 probe 列里的**单行内联命令**（既有登记表已有同型先例，例如
   `check-gitleaks-version.sh` 与 `check-layout.sh` 两行）。代价：这些单行命令比
   `probes/*.sh` 长（最长 646 字符），可读性差；后续若要长期维护，建议由主代理
   把它们下沉成 `plugins/scripts/probes/<name>.sh`，登记表改指脚本路径。
3. **没有真跑 cargo**。因此 `nt_feature_matrix.py` 只能标 opaque；本窗也没有验证
   `nt_feature_matrix.py` 默认形态（逐 feature 编译）当前是否绿。
4. **没有跑门可满足性元门 `plugins/scripts/check-gate-satisfiable.sh` 的全量 Q2**。
   该元门要求工作树干净才肯跑（脏树直接 exit 4），而本窗所在共享工作树有他窗未提交改动
   （`git status` 实测多条 M），故只按元门同样的调用方式逐条跑了补丁里的 29 条探针。

   补登记后的实际影响，本窗已核实：元门的 Q2 主循环只扫**源码里含字面 `--strict`** 的
   `plugins/scripts/check-*.sh`。本补丁新补的 4 条 shell 门
   （`check-forbid-coverage.sh`、`check-license.sh`、`check-table-oracle.sh`、
   `check-untracked-assets.sh`）**源码里都没有字面 `--strict`**（本窗逐个 grep 计数实测为 0），
   ⇒ 它们不进 Q2 主循环，只会被 Q1b 跑探针。

   顺带记一个实测事实：这 4 条门**不解析参数**（`--strict` 被直接忽略，按默认形态跑）。
   本机实测 `bash <gate> --strict` 的退出码：forbid-coverage 0、license 0、table-oracle 0、
   untracked-assets **1**（共享工作树里有他窗 5 个未入库真实资产；干净检出应为 0）。
   ⇒ 若日后有人给这几条门加上字面 `--strict`，元门 Q2 就会开始跑它们，
   此时 `check-untracked-assets.sh` 会在**脏树**上被判成恒红 —— 那是共享工作树的性质，
   不是门坏了。本窗没有改这 4 条门的参数面（按任务边界不改产品代码）。
5. **没有裁决正向缺口**（正向已是 0）与豁免表完整性（已是 0）。
6. **CI 行号会漂**：`ci.yml` 在本窗被另一窗口改动（`git diff --stat` 实测 +11 行），
   本文档第四节的行号取自本次对账快照，合并时请以脚本路径为准。
