# 吸收记录：tursodatabase/turso（2026-10-26）

## 来源与许可
- 仓库：https://github.com/tursodatabase/turso
- 许可：**MIT**（`LICENSE.md` 首行 "MIT License / Copyright 2024 the Turso authors"，
  https://github.com/tursodatabase/turso/blob/main/LICENSE.md）
- 语言：Rust（与我们「Rust 做核」的裁决同向）

## 核心机制（只取机制，不抄码）
1. **`BEGIN CONCURRENT` + MVCC** —— 写路径用多版本并发控制提升吞吐
   （README "Features and Roadmap"：`BEGIN CONCURRENT` for improved write throughput
   using multi-version concurrency control (MVCC)）。
2. **CDC（Change Data Capture）** —— 实时跟踪数据库变更（README: Change data capture (CDC)
   for real-time tracking of database changes）。
3. **VDBE 字节码虚拟机 + 多前端** —— SQL 编译到一套字节码，SQLite 与 Postgres 各做前端
   （README "About"：compiles SQL into bytecode for that machine, the VDBE, and then runs
   the bytecode … one engine host more than one SQL dialect）。
4. **向量支持 + 异步 I/O（io_uring）** —— 精确检索与向量操作；Linux 上 io_uring 异步 I/O。

## 证据/引文
- 源：README.md L46 "`BEGIN CONCURRENT` for improved write throughput using
  multi-version concurrency control (MVCC)."
  （https://github.com/tursodatabase/turso/blob/main/README.md）
- 源：README.md L47 "Change data capture (CDC) for real-time tracking of database changes."
  （https://github.com/tursodatabase/turso/blob/main/README.md）
- 源：README.md L37-41 "About" 段 "compiles SQL into bytecode for that machine, the VDBE"
  （https://github.com/tursodatabase/turso/blob/main/README.md）
- 落点：`neotrix-core/src/l0_substrate/nt_core_kb_primitives.rs:759` —— `nodes_as_of()`
  已是 bitemporal/MVCC 式读（按 `as_of` 取历史版本），对标 MVCC 的「多版本读」
  （本仓仓内文件，存在）
- 落点：`neotrix-core/src/l0_substrate/nt_core_kb_primitives.rs:840` —— `nodes_bitemporal()`
  （valid-time × transaction-time 双时态查询），对标 MVCC 双时态版本可见性（仓内文件，存在）
- 落点：`neotrix-core/src/l0_substrate/nt_core_kb_primitives.rs:874` —— `edges_as_of()`
  （边集历史版本读），同上（仓内文件，存在）
- 落点：`neotrix-core/src/l0_substrate/nt_checkpoint.rs:255` —— `CheckpointStore::commit()`
  CAS 内容寻址 + branch head，对标「变更可追」的 CDC/commit-log 语义（仓内文件，存在）
- 落点：`neotrix-core/src/l0_substrate/nt_core_event_bus.rs:112` —— `seq_watermark()`
  事件序列水位，对标 CDC 的「变更流可续传」（仓内文件，存在）

## 熔炼为已有（B10.2）
- **不引入 turso/limbo 依赖**：本仓持久化面是 `rusqlite`（`neotrix-core/Cargo.toml:237`
  与 `crates/neotrix-neobot/Cargo.toml:40` 均已 bundled），换引擎属破坏性变更且与
  ADR-RUST-PYTHON-SEAM「Rust 做核」不冲突但收益不显。
- 取三条**判据**而非实现：
  ① 读路径按版本取（已有 bitemporal 读面，扩展为显式 MVCC 语义注释与测试）；
  ② 变更流须有可续传水位（`seq_watermark` 已有，缺消费方 ⇒ 记为接线候选，不硬接）；
  ③ 前端/内核分离的判据用于评估「多方言」需求（当前无第二方言 ⇒ 不做）。

## 落点（file:line）
- neotrix-core/src/l0_substrate/nt_core_kb_primitives.rs:759（nodes_as_of）
- neotrix-core/src/l0_substrate/nt_core_kb_primitives.rs:840（nodes_bitemporal）
- neotrix-core/src/l0_substrate/nt_core_kb_primitives.rs:874（edges_as_of）
- neotrix-core/src/l0_substrate/nt_checkpoint.rs:255（commit）
- neotrix-core/src/l0_substrate/nt_core_event_bus.rs:112（seq_watermark）

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 逐条可核（3 条外部 raw URL + 5 条仓内 file:line）。
- 许可 MIT，无 GPL/AGPL 传染风险；未复制任何源码。
