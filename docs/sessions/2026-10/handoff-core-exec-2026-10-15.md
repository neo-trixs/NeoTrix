# Handoff 2026-10-15（核心建议执行：D4/D6/D7 + mutants 全杀）

## 本窗落地

| 项 | 交付 |
|---|---|
| D4 覆盖率棘轮 | CI 加 `fail-under-lines 73`（实测 74.25；74 会红已钉边界，注记在案） |
| D6 supply | `cargo vet init`，1031 依赖豁免模式，check 绿 |
| D7 pre-commit | 标准卫生钩子配置（自研门暂不接入，注记理由） |
| mutants | 7 漏网补 4 stub 测试 → 6 杀 1 等价（`>=` 单文件下同真值，数学不可杀） |
| 全量测试 | **13774 passed / 0 failed**（树收敛后一次过） |

## 方法论记录

1. **llvm-cov 阈值行为**：74.25 过不了 74（73 过）。未深究是截断还是严格大于，
   按"先钉边界再写值"处置：取实测验证过最紧的 73，注记保留。
2. **等价变异要明说**：`> → >=` 在测试前件下同真值，标记等价而非"未覆盖"。
   不分辨等价性，mutation 分数就是虚荣指标。
3. **fuzz 仍阻塞**：stable 工具链无 nightly，cargo-fuzz 不可用。
   D5-fuzz 一半落地（mutants），一半待工具链裁决。

## 待触发

- D2 批量 URL-CJK 隔离、D3 全量 markdownlint（他窗 docs 收敛后）
- naming +2 / unwrap 53 / executor RED（他窗 WIP，有归属记录）
- coverage 73→74（待套件去 flake + 工具行为确认）
