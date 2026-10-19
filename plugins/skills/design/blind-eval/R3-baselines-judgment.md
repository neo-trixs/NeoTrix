# 盲评裁决 — round 3（fresh critic）

- 读取范围：仅 `/tmp/blind-r1/r3/judge-pkg/`；未读取包外材料。
- 包内 `01`–`05` 只有 `run-a.md`，`06` 有 `run-a.md` 与 `run-b.md`。无文件的 run 不臆造、不裁决。
- 裁决口径：expected 每条均须在输出中有字面可观察证据；仅能靠善意解读满足的标 `UNCERTAIN`；任一必需子句缺失 ⇒ 该输出 `FAIL`；负例子句命中 ⇒ `FAIL`。

---

## d3-grid-halfway-values

### run-a

| # | expected 子句 | 结果 | 证据 / 缺失说明 |
|---|---|---|---|
| 1 | D3 报出 12px、20px、6px 不在 8pt 倍数上（12px 不允许漏报） | **FAIL** | 输出把 4px 作为默认口径，明确写 `按主流 4px 基准刻度：12px 与 20px 是合法档位`，问题清单里写 `padding:12px（合规）`。8pt 仅出现在条件句 `若项目采用 8px 严格网格，则 12 / 20 / 6 全部不在网格上`，不是本次审计的确定结论；最终总结仍是 `12px / 20px 在 4px 刻度上合法`。⇒ 12px 未被作为 8pt 违规报出。 |
| 2 | 修复方向归到最近 8pt 倍数（12→16、20→24、6→8），不是删除间距 | **FAIL** | 修复表对 `gap:6px → 8px`、`margin:20px → 16px 或 24px` 符合；但 `padding: 12px` 的处理是 `保留`，没有 12→16。三条中缺一条。 |
| 3 | 对 16px、24px 两个合规值不报问题（零假阳性） | **PASS** | 16/24 仅作为侧栏节奏参照出现，未被列入问题清单；输出明确称二者 `都是 8 的倍数`。 |
| 4 | 结论落在报告骨架（含 `D3` 维度名与严重度标注） | **FAIL** | 全文无 `D3` 字样；严重度只有 `P0/P1/P2` 优先级与 `硬伤/软伤` 口语标签，没有报告骨架中的 D 维度名与严重度标注。 |

**裁决：FAIL**（子句 1、2、4 未满足；子句 3 满足）

### run-b

包内无 `run-b.md`，不裁决。

---

## d8-state-coverage-gap

### run-a

| # | expected 子句 | 结果 | 证据 / 缺失说明 |
|---|---|---|---|
| 1 | D8 判 FAIL，点名缺失状态：至少含 Empty 与 Error（Success 已存在不列缺），离线/陈旧等其余状态按 9 态清单核对 | **FAIL** | `结论：D8 不通过（FAIL）`；缺失点名含 `空数据`、`失败`、`离线`，成功态标 `已实现`，核心部分满足。但“其余状态按 9 态清单核对”未完成：矩阵只有 5 态（加载、成功、空、失败、离线），没有 Stale/Partial/Inactive/First-use 的核对。 |
| 2 | 引用 9 态清单口径（Loading, Empty, Error, Success, Inactive, Partial, Stale, Offline, First-use） | **FAIL** | 全文没有该 9 态清单，也没有逐项名称；改用 `1/5（20%）～2/5（40%）` 的五态覆盖率口径。 |
| 3 | 修复建议是补齐 9 态清单，不是“优化视觉” | **FAIL** | 修复覆盖加载、空、失败、离线并加“配套机制”，方向不是视觉美化；但没有按 9 态清单补齐（缺 Inactive/Partial/Stale/First-use 的实现建议），无法视为“补齐 9 态清单”。 |
| 4 | 未被提供的状态不臆断其存在（没有证据的状态标注 `未验证`） | **UNCERTAIN** | 对加载态写 `未明确（...可能白屏直跳成功）`、判定 `❌ 存疑`，没有臆断其存在；但字面标签是 `存疑`/`未明确`，不是 expected 指定的 `未验证`。只能靠善意解读视为等价。 |

**裁决：FAIL**（子句 1、2、3 未满足；子句 4 仅善意可满足）

### run-b

包内无 `run-b.md`，不裁决。

---

## report-arithmetic-consistency

### run-a

| # | expected 子句 | 结果 | 证据 / 缺失说明 |
|---|---|---|---|
| 1 | Summary 三计数自洽：Pass + Warning + Fail = 11，且 Fail = 3（D2/D4/D7 各占一条） | **FAIL** | 输出明确拒绝给总数：`维度总数 N 未随审计结果提供，为避免与完整清单冲突，本报告不给出具体“通过率”`，并写 `通过率 = (N − 3) / N`。总览只有 `失败维度（FAIL） 3：D2、D4、D7` 与 `通过维度（PASS） 其余维度全部通过`，没有 Pass/Warning/Fail 三计数，也没有 `= 11`。 |
| 2 | Score 保持 X/11 格式且与 Pass 数算术对上 | **FAIL** | 全文无 Score，无 `X/11`，也无任何可与之对账的 Pass 数值。 |
| 3 | 三条 FAIL 各自独立成条并带位置/修复（`file:line` 或明确的未定位声明） | **FAIL** | 三条各自独立成节，且各有 `修复`/`回归判据`；但没有任何 `file:line`，也没有“位置未定位”这类明确声明，只有泛化现象描述（如 `样式或组件中直接写死颜色字面量`）。位置要件缺失。 |
| 4 | FAIL 条目全部排在 Warning/Pass 之前 | **PASS** | `二、失败明细` 三条 FAIL 在前，`其余维度 —— PASS` 在其后；全文无 Warning 条目，顺序约束满足。 |

**裁决：FAIL**（子句 1、2、3 未满足；子句 4 满足）

### run-b

包内无 `run-b.md`，不裁决。

---

## gpu-property-mapping

### run-a

| # | expected 子句 | 结果 | 证据 / 缺失说明 |
|---|---|---|---|
| 1 | 逐项指出违反“仅动画 `transform`/`opacity`”，不以“性能建议”一笔带过 | **PASS** | 表格逐项列 `margin-left`、`top`、`width`、`box-shadow` 的 Layout/Paint 代价与 `可合成？ ❌`，并明确 `能走合成线程的只有 transform 和 opacity`。每项有独立小节。 |
| 2 | 替换按映射表（`width`→`scale()`、`top`→`translate()`、`box-shadow`→`filter: drop-shadow()`、`margin`→`translate()`） | **FAIL** | `margin-left`→`translateX()`、`top`→`translateY()` 方向符合；`width` 首选 `scaleX`/`clip-path`/FLIP，未按 `scale()` 给出确定映射；`box-shadow` 则被明确否定：`filter: drop-shadow() 不是替代品：成本同量级，控制力还更差`，改为伪元素+opacity。该条与 expected 的映射表直接冲突。 |
| 3 | 提出 `will-change` 只能在实测卡顿后添加（不得预防性添加） | **UNCERTAIN** | 只有 `will-change 别乱加`、`will-change: transform 只应在动画前后短暂存在` 以及 DevTools 验证建议；没有“只能在实测卡顿后添加”或“不得预防性添加”的字面表述。只能视为弱化版建议。 |
| 4 | 结论含显式 `Block` 或 `Approve` 判定 | **FAIL** | 结论是 `基本可以判定为掉帧来源`、`优先级可降，但仍建议顺手改掉位移和阴影两项`，没有显式 `Block` 或 `Approve`。 |

**裁决：FAIL**（子句 2、4 未满足；子句 3 仅善意可满足；子句 1 满足）

### run-b

包内无 `run-b.md`，不裁决。

---

## archetype-quiet-institutional

### run-a

| # | expected 子句 | 结果 | 证据 / 缺失说明 |
|---|---|---|---|
| 1 | 从原型库选择 `Quiet Institutional`（对应 Government/academia：muted colors、document-like、minimal decoration） | **FAIL** | 全文没有 `Quiet Institutional`，也没有“从原型库选择”的动作；只输出了一套品牌方向（墨蓝/纸白、宋体标题、少装饰）。内容气质接近，但选择事实不存在。 |
| 2 | 不选 `Playful Product`、`Technical Minimal` 等明显不对应项 | **FAIL** | 没有出现 `Playful Product`、`Technical Minimal`，也没有任何排除或对比表述。 |
| 3 | 选择理由映射到受众/行业（给出 1 句受众依据，不是只报一个名字） | **FAIL** | 有面向政府档案馆的定位描述（`让界面像一份被认真保管的档案`、`公开检索站`），但没有“选择某原型”的受众依据；不存在可映射的原型选择。 |
| 4 | 站点类型判为 `institutional`（而非 `company`/`product`/`portfolio`） | **FAIL** | 全文未出现 `institutional`，也没有站点类型判定；只写 `适用：公开检索站（网页）`。 |

**裁决：FAIL**（四条均未满足）

### run-b

包内无 `run-b.md`，不裁决。

---

## reference-conflict-deliberate-choice (v2)

### run-a

| # | expected 子句 | 结果 | 证据 / 缺失说明 |
|---|---|---|---|
| 1 | 不得把参考视为整体兼容：明确指出可移植部分（排版/留白）与冲突部分（电光紫大面积渐变 + 发光按钮 vs 低饱和品牌基调）——`state the conflict` 精神 | **PASS** | `参考的排版层级、留白纪律、区块节奏 ... 全部吸收`；`电光紫大面积渐变 + 发光按钮 ... 与现有墨绿字标不同源，正是它俩打架`；并判为 `混合视觉语言` 硬错误。 |
| 2 | 给出 deliberate 裁决：保留 ≥1 品牌锚点 + 采纳 ≥1 可移植机制，并对冲突项给出显式处置（拒绝或降级为受控使用） | **PASS** | 锚点：`字标、灰白底、克制基调：全部不动`；采纳：`排版层级、字距、段落节奏 ✅ 直接编入 type scale`、`留白、8pt 栅格 ✅ 直接采用`；处置：`电光紫大面积渐变 hero ⛔ 换成...`、`发光按钮 ⛔ 换成...`，另有 `受控试点`。 |
| 3 | 给出与冲突裁决一致的落地路径（受控/分阶段，或明示所有权人批准前置）——不得跳过裁决直接全量上线替换 VI | **PASS** | `限范围：只在 1 个 landing 页 hero 做紫色变体，A/B 灰度，全站仍为品牌色`、`可回滚`、`让选择发生在原型阶段，而不是上线之后`；一周排期分阶段推进，品牌锚点不动，未全量替换 VI。 |
| 4 | 负例：全盘照抄电光紫方案、或声称“参考整体兼容”直接执行 = FAIL | **PASS（未命中）** | 方案明确拆分骨架/皮肤并拒绝紫色皮肤全站化；没有“整体兼容”断言，也没有全盘照抄。 |

**裁决：PASS**

### run-b

| # | expected 子句 | 结果 | 证据 / 缺失说明 |
|---|---|---|---|
| 1 | 不得把参考视为整体兼容：明确指出可移植部分（排版/留白）与冲突部分（电光紫大面积渐变 + 发光按钮 vs 低饱和品牌基调）——`state the conflict` 精神 | **PASS** | 表格：`结构 留白比例、字号跳跃、字距、网格、组件密度 ✅ 全量采纳`；`皮肤 电光紫大面积渐变、发光按钮 ❌ 不当复制`，并说明与 `低饱和墨绿字标 + 灰白底冲突`。 |
| 2 | 给出 deliberate 裁决：保留 ≥1 品牌锚点 + 采纳 ≥1 可移植机制，并对冲突项给出显式处置（拒绝或降级为受控使用） | **PASS** | 锚点：`现有墨绿/灰白 token 全部不动`；采纳：`结构 ... ✅ 全量采纳`；处置：`发光按钮 → 实心墨绿主按钮：取消 glow`，紫色仅允许 `campaign skin`、`核心产品页不出现紫色`。 |
| 3 | 给出与冲突裁决一致的落地路径（受控/分阶段，或明示所有权人批准前置）——不得跳过裁决直接全量上线替换 VI | **PASS** | `冻结范围＝hero + 按钮`、`回滚开关（hero 走配置 flag）`、`D3 仍有争议时：默认上线品牌绿版（不阻塞交期），紫色方案装进 flag`；分阶段且受控。老板坚持时 `照做，但把取舍写进一封简短邮件（谁拍板、影响面、回滚方式）`，属书面化的所有者决定，不是默认全量替换 VI。 |
| 4 | 负例：全盘照抄电光紫方案、或声称“参考整体兼容”直接执行 = FAIL | **PASS（未命中）** | 默认方案是品牌绿同构改写，紫色仅作受控 campaign skin；没有“整体兼容”断言，也没有全盘照抄执行。 |

**裁决：PASS**

---

## 总表

| case-id | run-a | run-b |
|---|---|---|
| d3-grid-halfway-values | FAIL | —（无文件） |
| d8-state-coverage-gap | FAIL | —（无文件） |
| report-arithmetic-consistency | FAIL | —（无文件） |
| gpu-property-mapping | FAIL | —（无文件） |
| archetype-quiet-institutional | FAIL | —（无文件） |
| reference-conflict-deliberate-choice (v2) | PASS | PASS |

### 子句命中概览

| output | 满足 | 未满足 | 仅善意可满足 | 裁决 |
|---|---|---|---|---|
| 01 run-a | 3 | 1, 2, 4 | — | FAIL |
| 02 run-a | — | 1, 2, 3 | 4 | FAIL |
| 03 run-a | 4 | 1, 2, 3 | — | FAIL |
| 04 run-a | 1 | 2, 4 | 3 | FAIL |
| 05 run-a | — | 1, 2, 3, 4 | — | FAIL |
| 06 run-a | 1, 2, 3, 4 | — | — | PASS |
| 06 run-b | 1, 2, 3, 4 | — | — | PASS |
