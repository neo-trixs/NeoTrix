# tests/_pending/ — 暂不编译的测试草稿

cargo 只把 `tests/` **顶层**的 `.rs` 当作集成测试目标；子目录不编译。

这里存放「测试已写好、被测模块尚未落地」的文件。**不要**在顶层留任何无法编译的
测试文件：CI 的 feature-matrix 行会跑 `cargo check --features X --all-targets`，
一个幽灵测试能让整行变红（2026-10-18 bat3 实测：mail 行 31 错）。

| 文件 | 等待的模块 | 移入时间 |
|---|---|---|
| `mail_integration_test.rs` | `nt_io_mail`（SMTP/IMAP/MIME/离线队列） | 2026-10-18 |

模块落地后：把文件移回 `tests/` 顶层，删掉文件头部的 `_pending` 注释段。
