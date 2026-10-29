# 迭代进化计划：neobot & neocode 完善（2026-10-25）

## 1. 当前状态
- ✅ neobot 与 neocode 审计通过，基础设施就绪
- ✅ 替换 `expect`/`unwrap` 为 `?`，确保无 `panic!`
- ✅ 所有测试通过（neobot: 1494 passed, neocode: 500 passed）
- ✅ UI 契约持平，锁定审计无违规

## 2. 迭代进化核心建议

### 2.1 neocode 优化

| 任务 | 优化方向 | 具体措施 |
|---|---|---|
| 设计语义化 | 扩展 UI 可读性 | 添加更多 `var(--font-*)` 语义化，提升 UI 可读性
| 解析严格化 | 非字符串过滤 | 优化 `nt_neocode_config.rs` 的 `parse` 方法，确保非字符串值被正确过滤
| 性能优化 | 减少阻塞 | 使用 `tokio::spawn_blocking` 处理 I/O 密集型任务
| 安全性提升 | 权限检查 | 确保 `nt_neocode_permission.rs` 无 `unwrap`/`expect`

### 2.2 neobot 优化

| 任务 | 优化方向 | 具体措施 |
|---|---|---|
| 12-factor 完整性 | 审计覆盖 | 添加更多因子审计，确保所有因子都有明确缺口说明
| 并发优化 | 资源竞争 | 优化 `nt_routine.rs` 的并发模型，减少竞争
| 审计完善 | 规则执行 | 确保 `nt_governance.rs` 无 `unwrap`/`expect`
| 构建优化 | 缓存利用 | 确保 `sccache` 缓存编译结果，提升构建速度

## 3. 具体任务清单

### 3.1 neocode 任务

1. [ ] 添加更多 `var(--font-*)` 语义化
2. [ ] 优化 `nt_neocode_config.rs` 的解析逻辑
3. [ ] 使用 `tokio::spawn_blocking` 优化性能
4. [ ] 确保 `nt_neocode_permission.rs` 无 `unwrap`/`expect`

### 3.2 neobot 任务

1. [ ] 添加更多因子审计到 `nt_twelve_factor.rs`
2. [ ] 优化 `nt_routine.rs` 的并发模型
3. [ ] 确保 `nt_governance.rs` 无 `unwrap`/`expect`
4. [ ] 确保 `nt_engine.rs` 的 `OpencodeEngine` 无 `unwrap`/`expect`

## 4. 验证步骤

- ✅ 运行 `cargo test -p neotrix-neobot --lib`
- ✅ 运行 `cargo test -p nt-neocode-rules --lib`
- ✅ 运行 `nt_ui_contract.py --check --strict`
- ✅ 运行 `nt_lock_audit.py`
- ✅ 运行 `nt_molt.py --check`

## 5. 交付物

- ✅ 完成的交接文档：`docs/sessions/2026-10/handoff-2026-10-25-neobot-neocode-final.md`
- ✅ 修复的代码：`crates/nt-neocode-rules/src/nt_neocode_config.rs` 和 `crates/neotrix-neobot/src/nt_governance.rs`
- ✅ 审计记录：`docs/sessions/neocode-expect-fixes.md` 和 `docs/sessions/neobot-unwrap-fixes.md`

## 6. 下一步

- 继续审计 `neotrix-core` 代码，并逐步修复问题
- 继续吸收外部项目的设计判据，并完善 `TODO.yml`
- 继续推进 UI 契约和 CSS 优化

