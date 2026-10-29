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
# 本轮**不动它** —— 改 linker 涉及实际链接行为，需实测验证；
# 而本 shim 只影响「是否经由缓存」，不改变编译产物。二者风险等级不同。
#
# ## 判活
#
#     sccache --show-stats | grep -E 'Cache hits|Cache misses'
#
# 若看到 `Non-cacheable reasons: incremental` ⇒ 某处开了
#   `CARGO_INCREMENTAL=1`（或某 crate 单独设了 profile），增量又回来了
#   —— 此时 sccache 一次也命中不了。`Cargo.toml [profile.dev] incremental=false`
#   必须与本 shim**成对存在**。
#
# ## SCCACHE_CONF 自愈（2026-10-23）
#
# sccache 0.18.0 **默认上限 10 GiB**，而本仓缓存目录稳态 11 GiB ⇒ 顶满后
# 命中率塌陷（实测 0%）。仓内已写 `config/sccache/config`（`size = 21474836480`
# = 20 GiB），但 sccache **不自动读仓内路径**：SCCACHE_CONF 未设时它走默认
# 路径（`~/.config/sccache` 或平台默认）⇒ 实测 `Max cache size 10 GiB`，
# 配置文件形同不存在。
# 故本 shim 把 SCCACHE_CONF 指到仓内配置。**但仅 export 不够**：
# sccache 的配置只在 **server 启动时**读一次 ⇒ 若当时已有一个 server
# 在跑（且它启动时没拿到 SCCACHE_CONF，例如由别处的终端/他窗起过），
# 这个 export 就**静默失效** —— `--show-stats` 仍报 `Max cache size 10 GiB`，
# 而仓内配置写着 20 GiB。实测（2026-10-27）：`~/.config/sccache/config`
# 是**空文件**，server 读它 ⇒ 顶到 10 GiB 后开始驱逐 ⇒ 命中率从 100%
# 塌到 ~80%。这正是「配置存在却没生效」的失败方向。
#
# ⇒ 判据：**自愈必须在 server 侧发生**。本 shim 在确认仓内配置确实没
# 生效时，主动 `--stop-server` + 带 SCCACHE_CONF `--start-server`，
# 而不是只设 env 等下一个启动者。用 `--show-stats` 的 `Max cache size`
# 做判据（字节数，见下「格式坑」），不靠猜。
#
# 代价与边界：停 server 会让**当次**编译退化成直连磁盘缓存（不致死，
#   只是没有本地 server 的预取/去重）。故只在「确认配置未生效」时停，
#   且每台机有锁文件防并发重启。
_sccache_cfg_size() {
  # 只从仓内配置里取 [cache.disk] size 的字节数；取不到返回空。
  sed -n 's/^[[:space:]]*size[[:space:]]*=[[:space:]]*\([0-9][0-9]*\).*/\1/p' "$1" 2>/dev/null | head -1
}

_sccache_stats_size() {
  sccache --show-stats 2>/dev/null | sed -n 's/^Max cache size[[:space:]]*\([0-9][0-9]*\) GiB$/\1/p' | head -1
}

_sccache_heal() {
  _cfg="$1"
  [ -f "$_cfg" ] || return 0
  _want="$(_sccache_cfg_size "$_cfg")"
  [ -n "$_want" ] || return 0
  # --show-stats 对 server 不可用时会自己拉起一个；并发重建由调用方的锁保证。
  _have_gib="$(_sccache_stats_size)"
  # 判据失效（读不到 Max cache size 行）⇒ 不得当绿：宁可重启一次，也不留下
  # 「配置存在但没生效」的 10GiB server。这也是 2026-10-27 flap 的成因。
  [ -n "$_have_gib" ] || _have_gib=0
  _have=$((_have_gib * 1024 * 1024 * 1024))
  if [ "$_have" -lt "$_want" ]; then
    SCCACHE_CONF="$_cfg" sccache --stop-server >/dev/null 2>&1 || true
    SCCACHE_CONF="$_cfg" sccache --start-server >/dev/null 2>&1 || true
  fi
}

if command -v sccache >/dev/null 2>&1; then
    # 只在未显式设置时注入（尊重用户覆盖）。
    if [ -z "${SCCACHE_CONF:-}" ]; then
        SCCACHE_CONF="$(cd "$(dirname "$0")/../../.." 2>/dev/null && pwd)/config/sccache/config"
        export SCCACHE_CONF
    fi
    # server 侧自愈：确认 20 GiB 真的读到了，否则重启 server 带上它。
    # 用锁防止多个 rustc 并发重启 server（会互相把对方的 server 停掉）。
    _lock="${TMPDIR:-/tmp}/nt-sccache-heal.lock"
    if ( set -o noclobber; echo "$$" >"$_lock" ) 2>/dev/null; then
        _sccache_heal "$SCCACHE_CONF" || true
        rm -f "$_lock" >/dev/null 2>&1 || true
    fi
    exec sccache "$@"
fi
exec "$@"
