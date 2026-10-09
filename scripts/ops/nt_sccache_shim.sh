#!/bin/sh
# sccache 存在性探测 shim —— 2026-10-09
#
# ## 为什么需要它
#
# 仓库的 `.cargo/config.toml` 设了 `rustc-wrapper = "sccache"`，而
# **sccache 不是 Rust 工具链自带件**。cargo 找不到该可执行文件会直接
# `error: no such file or directory` 并终止 —— 即**任何未装 sccache 的
# 环境都完全无法构建**。
#
# 实测本仓有 **12 个 workflow 会跑 cargo**（ci / lint / release /
# performance / deny / security-* / nt-audit），`grep -rn sccache
# .github/workflows/` **零命中** ⇒ 未装 sccache 的 runner（典型 ubuntu-latest）
# 会全线红。
#
# ## 判据：让「缓存」可缺席，让「构建」不可缺席
#
# 缓存是**优化**不是**依赖**。为一个优化项让 CI 全线失败是错误的失败方向。
# 故本 shim：`command -v sccache` 命中则转发（保留 2.1× 重建加速），
# 未命中则 `exec "$@"` 裸调 rustc（**行为与无 wrapper 完全一致**）。
#
# ## 与 lld 的区别（刻意未一并处理）
#
# 上面 `[target.aarch64-apple-darwin] rustflags = ["-C","link-arg=-fuse-ld=lld"]`
# 是**同类问题但未修**：CI 若跑 macOS 且无 lld 也会失败。
# ⛔ 本轮**不动它** —— 改 linker 涉及实际链接行为，需实测验证；
# 而本 shim 只影响「是否经由缓存」，不改变编译产物。二者风险等级不同。
#
# ## 判活
#
#     sccache --show-stats | grep -E 'Cache hits|Cache misses'
#
# ⛔ 若看到 `Non-cacheable reasons: incremental` ⇒ 某处开了
#   `CARGO_INCREMENTAL=1`（或某 crate 单独设了 profile），增量又回来了
#   —— 此时 sccache 一次也命中不了。`Cargo.toml [profile.dev] incremental=false`
#   必须与本 shim**成对存在**。
if command -v sccache >/dev/null 2>&1; then
    exec sccache "$@"
fi
exec "$@"
