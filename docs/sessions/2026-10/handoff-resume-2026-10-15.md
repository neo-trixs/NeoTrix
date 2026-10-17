# Session 2026-10-15（重启恢复 + 竞态修复 + 门全绿）

## 恢复确认

- 历史提交完好（shellcheck 对标系列 + shfmt 棘轮门均在）。
- 中断点：D4 覆盖率基线测量（llvm-cov 跑飞）。

## 本窗工作

1. **修自己测试的并行竞态**：`nt_re_jadx` 两测试共享同一 fake 目录，
   llvm-cov 下时序变化致一测试只扫到 1/3 文件。
   修法：目录名加原子计数器后缀（pid+SEQ），构造上消除干扰。
   fmt clean，已提交。完整验证被他窗 `nt_radial_layout.rs`（M+HOT）
   的未闭合 delimiter 挡住 —— 非我引入，不碰。
2. **codemap 重建**：47 个他窗新文件致覆盖漂移，`nt_mapgen.py` 重建后 PASS。
3. **可跑门全绿**：doc-drift / drift-count / naming / orphan / claims /
   path-safety / shfmt / codemap / hook-health / shellcheck-error。

## 待触发（非本窗可做）

- D4 覆盖率基线：等他窗测试目标可编译后跑 `cargo llvm-cov` 取数设 fail-under。
- D2 批量 URL-CJK 隔离 + D3 markdownlint：等他窗 docs 收敛（现 600+ 脏）。
- 7 条新死链：他窗 HOT 文件，修复行已留档。
