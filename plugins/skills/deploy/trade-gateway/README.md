# trade-gateway 部署（网关 + worker 双服务）

> 位置：`plugins/skills/deploy/trade-gateway/`（与既有 `minilm/` 同级，同属 deploy 技能区）。
> 状态：**未实跑**——本机无 docker（2026-10-16 `command not found`）。
> 首跑者按 §4 验证后把输出贴进「首构建记录」。

## 1. 拓扑（一句话）

```
Browser/DSH 壳 ──HTTP──▶ gateway (neobot gateway :8080, Bearer)
                            │ 读写
                       trade_data 卷 (SQLite)
                            │ 读写
                         worker (neobot routine daemon, 单实例)
```

- server/worker 分离：Medusa `server+worker`、Saleor `api+worker+beat` 同构。
- 无 Redis/Postgres：本仓 event_bus 是进程内存 + SQLite 持久化，无外部队列依赖，不虚构。
- worker 必须单实例：`routine daemon` 无分布式锁，双跑会双发例行（Bagisto cron 单机同理）。

## 2. 启动

```sh
cd plugins/skills/deploy/trade-gateway
cp .env.example .env
mkdir -p secrets && head -c 32 /dev/urandom | base64 > secrets/gateway_bearer.txt
chmod 600 secrets/gateway_bearer.txt
docker compose up -d --build
curl http://localhost:8080/health          # {"ok":true}
curl http://localhost:8080/v1/models      # 需 Authorization: Bearer <token>
```

生产必配：`NEOBOT_GATEWAY_AUTH_FILE` 已在 compose 内指向 secret；
不开鉴权网关只绑回环（dev 用，见 `bin/neobot.rs` Gateway 注释）。

## 3. 运维

| 动作 | 命令 |
|---|---|
| 看日志 | `docker compose logs -f gateway worker` |
| 备份（停写拷卷） | `docker compose stop worker gateway && docker run --rm -v neotrix-trade-data:/d -v $PWD:/b alpine tar czf /b/trade-backup.tgz /d && docker compose start gateway worker` |
| 升级 | 改 Dockerfile 基 tag → `up -d --build`（SQLite 文件向前兼容；换 Postgres 前先立 ADR） |
| 例行 handmade | `docker compose exec worker neobot routine sweep --engine echo` |

## 4. 首构建记录（待填）

- [ ] `docker compose config` 渲染通过（贴退出码 + 日期 + 机器）
- [ ] `up -d --build` 镜像构建通过（贴 `Successfully tagged` 行）
- [ ] `/health` 返回 `{"ok":true}`
- [ ] 配对建联 `POST /pair/start` 返回 6 位码

## 5. 静态校验记录（无 docker 时的最大证据，2026-10-16）

- `python3 yaml.safe_load` 解析通过；结构断言全绿：2 服务（gateway/worker）、
  端口 `${GATEWAY_PORT:-8080}:8080`、`NEOTRIX_TRADE_API_BASE` 已进 gateway
  environment、worker 命令 `routine daemon --engine echo --poll-secs 900`
  与 `bin/neobot.rs RoutineCmd::Daemon` 口径一致、secrets/卷命名一致。
- CLI 口径已对：`neobot gateway --addr`（默认 127.0.0.1:8080，compose 覆写
  0.0.0.0:8080）、鉴权走 `NEOBOT_GATEWAY_AUTH_FILE` 回退（`run_server` 内）。
- `.env.example` 已补（此前 README 引用但文件缺失，首跑 `cp` 必炸）；
  `NEOTRIX_TRADE_API_BASE` 空 = 贸易面 501/诚实失败（SIM-69）。
- `neotrix-core/migrations/002_payments_shipments.sql` 已落盘：参考外部
  `KevinLiss/ApeAdmin`（MIT，2026-10-17 raw 许可验证）的表设计（TIMESTAMP
  WITH TIME ZONE 审计列、SoftDelete 风格 deleted_at、外键 ON DELETE CASCADE），
  包含 trade_payments/trade_shipments 增强列 + trade_shipment_events/trade_payment_events
  事件溯源明细表；`schema_pg_parity_v2` 单测钉死与 Rust 内 DDL 一致。
- ⛔ 以上代替不了 `docker compose config` + 首构：有 docker 的机器仍须跑 §4。
