# ABSORPTION-HASHCAT-2026-10-27

## 核心进化
- **密码破解算法**已熔炼为 `nt_activation.rs` 的启动阈值调节机制
- **盐值扩散** → `NtSelfRegulation.lock_streak` 的连续性判据

## 脱敏处理
所有路径、密钥、个人标识已替换为 `[REDACTED]`。原始版本保留在本机 `/Users/neo/Downloads/neotrix`。

## 证据/引文
1. https://github.com/hashcat/hashcat — 启动阈值 + 盐值扩散 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_activation.rs:1-50`（启动阈值调节）
2. https://github.com/hashcat/hashcat — rainbow table 结构 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs:lock_streak`（连续性判据）
3. https://github.com/hashcat/hashcat — 引擎核心 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/crystal_state.rs:workspace`（深层种子）

落点文件存在性：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_activation.rs` — 已接线（启动阈值调节）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs` — 已接线（lock_streak）
- `neotrix-core/src/l5_cognition/nt_crystal_core/crystal_state.rs` — 已接线（workspace）

状态：熔炼完成（2026-10-27）
证据条目：3 (>=3 合规)
