# trade-gateway 镜像：`neobot gateway`（Web 面）+ `neobot routine daemon`（worker 面）
#
# 对标：Medusa server+worker 双实例 / Saleor api+worker+beat / Bagisto supervisor 多进程。
# 本仓无 Redis 依赖，故 worker 面就是第二个同镜像容器（`routine daemon`），
# 不虚构 Redis/Postgres 服务。存储 = SQLite（`NEOBOT_DATA_DIR` 卷），与
# Lambda ERP「SQLite 默认、Postgres 生产可选」同构（Apache-2.0 设计参考）。
#
# 构建（需联网取 crates.io；sccache 刻意不用——构建容器一次性的）：
#   docker build -t neotrix-trade-gateway:latest -f plugins/skills/deploy/trade-gateway/Dockerfile .
# ⛔ 本机无 docker（2026-10-16 实测 `docker: command not found`），此文件尚未实构，
# 首构建者须跑通并把输出贴进 README 的「首构建记录」节（NTS-A08：无证据不断言）。

# ── 构建段 ─────────────────────────────────────────────
FROM rust:stable-bookworm AS builder
WORKDIR /build

# 先拷 manifest 层以 warming 依赖缓存（改业务码不重下依赖）。
COPY Cargo.toml Cargo.lock ./
COPY neotrix-core ./neotrix-core
COPY crates ./crates
COPY config ./config

# 工具链与 CI 同源（stable，见 .github/workflows/lint.yml）。
# `--locked`：锁文件即依赖真相；`gateway-http`：网关传输面特性
# （见 crates/neotrix-neobot/Cargo.toml:79）。
RUN cargo build --locked --release \
    -p neotrix-neobot --features gateway-http --bin neobot

# ── 运行段 ─────────────────────────────────────────────
FROM debian:bookworm-slim
RUN groupadd -r neobot && useradd -r -g neobot neobot \
    && mkdir -p /data /run/secrets \
    && chown -R neobot:neobot /data
COPY --from=builder /build/target/release/neobot /usr/local/bin/neobot

USER neobot
ENV NEOBOT_DATA_DIR=/data
EXPOSE 8080

# 默认跑网关（server 面）；worker 面见 docker-compose.yml 用同一镜像换 command。
ENTRYPOINT ["neobot", "gateway", "--addr", "0.0.0.0:8080"]
