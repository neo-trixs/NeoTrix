# Handoff 2026-10-16（后续任务依次执行完毕）

## 门态：十二门全 PASS（ drift 0 / naming 1533 / 测试 13776 前值）

## 本窗执行

| # | 任务 | 结果 |
|---|---|---|
| 1 | 死链归零复检 | 占位符显式化后归零并保持；新增 1 条（他窗 LESSONS 占位符）同手法消除 |
| 2 | D2 URL-CJK | 15 处/4 文件隔离；lychee 误报消失 |
| 3 | D3 markdownlint | 仓调 config + 6 根文档修复 + CI 接入 + **计数棘轮门**（自证通过） |
| 4 | fuzz | 最终裁决不可行（无 rustup/nightly）；mutation 已是 stable 最优解 |
| 5 | 他窗债 | naming +1 自愈（瞬态文件被删）；unwrap 53/executor/fake-signal 3 NEW 零属我 |
| 6 | 终检 | 十二门全绿；codemap 按需重建 |

## 方法论记录（新增两条）

1. **`| grep -q` 接自证输出会 SIGPIPE**：grep 提前关管道，被测程序输出刷不出
   ⇒ 自证永远 FAIL。修法：先落变量再判（check-markdownlint.sh 注记）。
2. **棘轮门目录參數要双测**：`--selftest` 与主流程的 baseline 路径解析必须一致，
   否则自证绿、主流程红（或反之）。
