# NeoTrix 标准化统一长期进化路线（2026-10-15 立，只问最优解）

> 立场声明：本路线**忽略成本与收益**，只推导"终态应该是什么样"。
> 此前的成本门控结论（如 shfmt declined、lychee 不接 CI、fuzz 暂缓）
> 在本路线下**全部推翻重议** —— 成本是执行节奏问题，不是方向问题。
> 统一机制：凡新增检查，一律复用本仓已验证的**棘轮哲学**
> （baseline + 只拦新增 + 干净检出测量），不发明第二套。

## 一、终态总图

```
SHELL        shfmt统一样式 + shellcheck error+warning 全量 + bash3.2兼容门
LINKS        文档URL与CJK标点空格隔离约定 + lychee内链进CI + 外链定时巡检
MARKDOWN     markdownlint（仓调 config，非默认）进CI
COVERAGE     llvm-cov 覆盖率棘轮（只许升不许降）+ 未覆盖清单
FUZZ         每个解析器一个 cargo-fuzz target + CI 短跑冒烟
MUTATION     cargo-mutants 核心 crate 定时跑（非每提交）
SUPPLY       deny/audit（已有）+ cargo-vet 审计链 + SBOM 随 release
PRE-COMMIT   框架化：标准钩子（换行/尾空格/YAML）+ 自研门（保持 bespoke）
DOCS-ARCH    内链 lychee 化（替代部分自研正则）+ 外链约定化
```

## 二、分域终态与迁移路径

### D1 · Shell：从"能跑"到" provably clean"

- **终态**：`shfmt -i 2 -ci` 全库统一格式；`shellcheck --severity=warning`
  全量零告警（含理由豁免）；新增 `.sh` 必须双过才能提交。
- **迁移**（分三步，不搞大爆炸重写）：
  1. 冻结现状：`shfmt -l` 输出全部文件名记账（现状清单，非债）。
  2. 棘轮：pre-commit 对**本次改动涉及**的 `.sh` 跑 `shfmt -d`（只拦新增格式债，
     存量按触达渐进收敛 —— 与 naming 门同一哲学）。
  3. shellcheck 从 error 级收紧到 warning 级（当前 warning 已全净，
     收紧只是把现状锁死）。
- **判据**：`shfmt -l` 输出为空；`shellcheck --severity=warning` 全库零输出。

### D2 · Links：从"自研正则"到"标准工具 + 文档约定"

- **终态**：内链（仓库内路径）由 lychee 检查进 CI；
  外链由定时巡检（weekly，非每提交）+ `lychee.toml` 维护；
  自研 `check-doc-drift.sh` 退化为**语义层**（"已删"语境、探针豁免、
  截断判定 —— 标准工具做不到的部分），不再负责纯存在性检查。
- **关键统一动作**（不做则 lychee 永远接不进 CI）：
  **文档约定**：URL 与 CJK 标点之间必须空格隔离或用 `<>` 包裹。
  这是 lychee CJK 定界盲区的根治 —— 不是等上游修，是我方书写规范先对齐。
  存量用脚本批量隔（机械替换，可验证），新增由 markdownlint 自定义规则拦。
- **判据**：`lychee --config lychee.toml docs/` 内链部分零错误；
  自研门只保留语义判据，删除其存在性检查代码（删代码，不是加代码）。

### D3 · Markdown：从"无"到"仓调 config"

- **终态**：`markdownlint` + 本仓 `.markdownlint.jsonc`（关掉与中文文档冲突的
  默认项如行长度，按仓实际调），进 CI；URL-CJK 隔离约定做成自定义规则。
- **迁移**：先 `markdownlint docs/ | wc -l` 取现状数 → config 逐项裁决
  （关/修）→ 棘轮只拦新增。
- **判据**：CI 绿；config 每一项豁免都有理由注释。

### D4 · Coverage：从"有工具"到"有棘轮"

- **终态**：CI 已有 llvm-cov（现状）→ 加 `--fail-under-lines` 棘轮
  （初始值 = 现状实测，只许升）；未覆盖函数清单定期 review。
- **迁移**：先跑出各 crate 基线 → 设 fail-under → 每季度上调。
- **判据**：覆盖率数字单调不减；每次大重构后重测基线。

### D5 · Fuzz + Mutation：从"手工自证"到"机器常驻"

- **终态**：每个解析器（doc-drift 抽取、fake-signal 掩码、frontmatter、
  nt_hot 除外它无解析）一个 `cargo-fuzz` target；CI 每次跑短冒烟
  （60s/target），nightly 跑长 fuzz。
- **Mutation**：`cargo-mutants` 对核心判定 crate（门判据、JEV、
  熔断逻辑）定时跑 —— 把本仓"变异自证"的手工纪律变成机器执行。
- **迁移**：先 fuzz（找崩溃），后 mutation（找弱断言）。
- **判据**：fuzz 零崩溃；mutation 存活率低于阈值即补断言。

### D6 · Supply chain：从"有"到"完整证据链"

- **终态**：deny/audit（已有）+ `cargo-vet`（第三方审计链，替代" blind trust"）
  + release 附 SBOM（`cargo-sbom`）。
- **迁移**：vet 先 `cargo vet init` 进 exemption 模式 → 逐项审计转正。
- **判据**：`cargo vet check` 绿；release 有 SBOM 附件。

### D7 · Pre-commit：从"散装钩子"到"两层框架"

- **终态**：标准层（换行符/尾空格/YAML语法/大文件拦截）用 pre-commit
  框架的现成钩子；领域层（命名/漂移/插件门）保持 bespoke 脚本，
  由框架统一调度（不用各写各的安装方式）。
- **迁移**：先加 `.pre-commit-config.yaml` 只含标准钩子 → 逐步把自研门
  接入 `repo: local`。
- **判据**：新 clone 后一条命令完成钩子安装；`--strict` 与 CI 同语义。

## 三、统一原则（四条，跨域）

1. **棘轮统一**：任何新检查 = baseline + 只拦新增 + 干净检出测量。
   不再发明第二套"恒红/恒绿"语义。
2. **标准优先，自研退守语义层**：存在性/格式/风格交给标准工具；
   自研门只做标准工具做不到的语义判定（"已删"语境、探针豁免、截断判定）。
   每退守一次，删一次自研代码。
3. **书写规范先行**：工具接不进 CI 时，先问"是不是我方书写不规范"
   （URL-CJK 隔离），而不是"工具不行"或"永远手动"。
4. **变异自证保留**：机器门（fuzz/mutants/shellcheck）上线前仍须死/活
   两态实证 —— 这条是本仓的，不是世界的，保留。

## 四、与现状的差距清单（按终态倒排）

| # | 差距 | 落点域 | 状态 |
|---|---|---|---|
| 1 | shfmt 未统一（风格分叉） | D1 | 本路线启动项 |
| 2 | shellcheck 仅 error 级 | D1 | 收紧到 warning（现已全净，只需改 CI 一行） |
| 3 | URL-CJK 无书写约定 | D2 | 本路线关键项 |
| 4 | lychee 未进 CI（内链部分） | D2 | 待约定落地后 |
| 5 | markdownlint 无 | D3 | 待建 |
| 6 | 覆盖率无棘轮 | D4 | 待基线测量 |
| 7 | fuzz/mutants 无 | D5 | 待建 |
| 8 | vet/SBOM 无 | D6 | 待建 |
| 9 | pre-commit 未框架化 | D7 | 待建 |
| 10 | 自研门存在性检查未退守 | D2 | 待 D2 落地后删代码 |

## 五、执行顺序（依赖序，非成本序）

```
D1-shfmt冻结清单 → D1-棘轮 → D1-warning收紧
D2-书写约定 → D2-存量批量隔 → D2-lychee内链进CI → D2-自研门删存在性检查
D3-config → D3-进CI（含URL-CJK自定义规则，接D2约定）
D4-基线测量 → D4-fail-under
D5-fuzz targets → D5-CI冒烟 → D5-mutants定时
D6-vet init → 逐项转正 → SBOM
D7-框架文件 → 标准钩子 → 自研门接入
```
