# 评估：离线 Mermaid 渲染（pele 候选）—— 「Node 载体 or ADR 改判」方案 + 真实消费（2026-10-19）

> **钩子**：TODO `offline-mermaid-render-eval`（离线 Mermaid 渲染评估：文档图→SVG 无浏览器管线，受阻 ADR 语言缝）的验收交付（「给出方案 + 一处真实消费」）；本件随其提交退场该票。
> **候选载体**：`obsidianmd/pele` @ `44da152bbb79b91f03e68016f42499bb25bf6e82`（MIT；1.6.0 实测）——**零运行时依赖、同步 API、免浏览器**。
> **环境**：node v25.9.0（本机实测）；对照渲染器 = `mermaid` 本体 11.17.2 / 12.1.0 / 12.2.0（jsdom 驱动，/tmp/mermaid-check）。
> **口径**：本仓 docs 全树 884 md / 26 个 mermaid 块（MASTER-BLUEPRINT 占 17）。

## 1 结论（先行）

1. **pele 无缺口**：此前两处「渲染失败」不是 pele 问题——源文档块本身非法（**方括号标签内含未引号圆括号**）；mermaid 本体三版一致拒绝 ⇒ 双渲染器判定一致性成立。
2. **修复即消费**：3 行引号化已落 `5bb6c72ad`（`git diff` 恰 3 行）；修复后 **26/26 全绿**（pele）。
3. **载体判定**：pele 合格（零依赖 / 免浏览器 / 与 mermaid 本体 5/5 同判）；evaluate-方案 A（Node 构建期车道，推荐）或 B（ADR §4 补行，保守）。

## 2 证据链（全部本机实测，脚本可复跑）

| # | 实验 | 结果 |
|---|---|---|
| 1 | pele 装载 | 1.6.0（/tmp/pele-eval，npm 零依赖安装）；`render()` 同步出 SVG |
| 2 | 全仓对拍（修复前） | 884 md / 26 块 / OK 24 / ERR 2（ERR = MASTER-BLUEPRINT #6 / #16） |
| 3 | bisect | 触发串 = 方括号标签内含未引号圆括号 `(x)`；`>`、`<br/>`、空格无辜 |
| 4 | pele × mermaid 对照 | 5 样本逐例同判（未引号 = 两渲染器全红；引号化 / 全角 / `<br/>` 变体 = 全绿） |
| 5 | mermaid 本体三版 | 11.17.2 / 12.1.0 / 12.2.0 对 2 个坏块**一致拒绝**（⇒ 非 pele 缺陷） |
| 6 | 修复后复测 | 26/26 全绿（跟踪面 24 块 + 他窗未跟踪文件内 2 块，口径注明） |

## 3 真实消费（已落）

- **消费点**：提交 `5bb6c72ad` —— `fix(docs): MASTER-BLUEPRINT 2 处 mermaid 标签圆括号引号化`。坏块由本评估发现，修复由 pele + mermaid 双渲染器复核。
- **消费样例**：离线全仓对拍（无浏览器、毫秒级）：逐 md 抽 ```mermaid 块 → `pele.render()` → 计 OK/ERR；单块渲染样例 SVGs 在 `/tmp/pele-eval/out/`（15 个）。
- **复现命令**：`cd /tmp/pele-eval && node coverage2.mjs`（应得 `blocks=26 OK=26 ERR=0`）；对照 mermaid：`cd /tmp/mermaid-check && node verify2_mmd.mjs`。

## 4 方案（Node 载体 or ADR 改判）

### 方案 A（推荐）：Node 构建期工具车道（pele）
- **边界**：构建期文档图渲染器，不进运行时、不进交付物；pele 零依赖 vs mermaid+jsdom 方案依赖面更小，适合 CI。
- **与 CI 现行纪律对齐**（`.github/workflows/ci.yml`：不引第三方 setup-node action / runner 自带 node / 依赖锁文件入库——provenance pin 纪律）。
- **接线步骤（采纳后执行）**：
  1. `plugins/scripts/` 新增渲染对拍脚本（以 coverage2.mjs 为体裁）+ `package.json` + 锁文件入库（pele@1.6.0 pin）；
  2. CI 追加步骤：docs 变更时跑全仓对拍（26 块基线，`ERR>0` 即红）；
  3. mermaid 本体对照留在本地评估脚本（重依赖），不进 CI。
- **采纳实录（2026-10-19，本批提交）**：①= `plugins/scripts/docs-render/`（package.json 精确钉版 `pele@1.6.0` + package-lock.json 入库 + `mermaid-render-check.mjs`，含 `--selftest` 死/活/真空三态）；②= ci.yml `check` job 双步（探针 + 门；Linux 单腿；`blocks==0` 亦判红拒真空）；③= ADR §4 补行已落（行文案按 §4 表语义加「2026-10-19 采纳」标记，其余逐字）；runner node 版区间 ⇒ 每步先打 `node/npm` 实际版本进 CI 日志（本机验证 node v25.9.0）。
- **A2 变体**：vendored dist（离线固化、零 npm 访问）。

### 方案 B（保守备胎）：ADR 改判 —— ADR-RUST-PYTHON-SEAM §4 补行
```
| node（仅构建期） | 文档图离线渲染（pele） | 不参与运行时/交付物；锁文件入库 |
```
（上行为可直接粘贴的定稿文案；采纳 B 时同步更新本件引用。）

### 方案 C：不采纳（永久手工审图）——否决：26 块中已有 2 块坏块**实际发生**。

## 5 退场与台账

- TODO `offline-mermaid-render-eval`：**本件即验收交付，随本批提交退场**（方案 A/B 二选一待点名；采纳动作在票外）。
- 台账：pele 已有行（batch-10 census/user-list）；本评估为 follow-up，不新增行。
- **未核**：pele 对 mermaid 12.2+ 新特性逐项覆盖（以本仓 26 块实样为口径）；runner node 版区间 ⇒ 已定：CI 步先打 `node/npm` 实际版本进日志（run 日志即口径；本机验证 v25.9.0）。
