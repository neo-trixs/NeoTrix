#!/bin/bash
# opencode 冷启动预热脚本
# 在启动 opencode 前运行，预热 DNS 缓存 + TUN 接口连接
# 防止 "Cannot connect to API" 错误

set -e

echo "=== opencode Cold-Start Warmup ==="

# 1. 预热 DNS 缓存（强制 Shadowrocket fake-IP DNS 提前解析所有目标域名）
DOMAINS=(
  "opencode.ai"
  "api.xiaohuxing.eu.org"
  "api.openai.com"
  "api.anthropic.com"
)

echo "[1/3] Warming DNS cache..."
for domain in "${DOMAINS[@]}"; do
  dig +short "$domain" @"$(echo "198.18.0.2")" > /dev/null 2>&1
  echo "  ✓ $domain"
done

# 2. 预热 TCP/SSL 连接（建立 Shadowrocket TUN 到目标服务器的连接）
# 2026-10-20 修正: 旧探针打 https://api.opencode.ai/v1/chat/completions ⇒ 服务端**软 404**
#   (实测 HTTP 200 + body "Not Found") ⇒ 永远打印 "✓ 成功"，结构上不可能失败
#   （违 LESSONS-2026-10-07 L8「绿色≠有效」：报 PASS 却不可能失败）。
#   改打真实发现端点 GET https://opencode.ai/zen/v1/models（实测 200 + 85 个模型清单），
#   并显式判 body 不是 "Not Found" ⇒ 软 404 也会判红。
#   注: 匿名**推理** POST /zen/v1/chat/completions 实测 403 FreeTierError
#   （"free tier can only be used from within OpenCode"）⇒ 不探推理路径；
#   403 只说明网络通，不说明能推理。
echo "[2/3] Warming TCP connections..."
# 重试 2 次: fake-IP TUN（198.18.x.x）首连常掉一次（2026-10-20 实测首次 curl 得 HTTP 000，
# 紧接着重试即 200）⇒ 单次失败不等于端点不可用，但也不该一律报 ✓。
ZEN_WARM_BODY="$(mktemp)"
ZEN_WARM_CODE="000"
for _attempt in 1 2; do
  ZEN_WARM_CODE="$(curl -s --connect-timeout 8 --max-time 25 \
    -H "x-opencode-client: opencode" \
    -H "x-opencode-project: default" \
    -o "$ZEN_WARM_BODY" -w "%{http_code}" \
    https://opencode.ai/zen/v1/models 2>/dev/null || true)"
  ZEN_WARM_CODE="${ZEN_WARM_CODE:-000}"
  if [ "$ZEN_WARM_CODE" = "200" ] && ! grep -q "Not Found" "$ZEN_WARM_BODY" 2>/dev/null; then
    break
  fi
done
if [ "$ZEN_WARM_CODE" = "200" ] && ! grep -q "Not Found" "$ZEN_WARM_BODY" 2>/dev/null; then
  echo "  ✓ opencode.ai: HTTP 200 (models endpoint alive)"
else
  echo "  ✗ opencode.ai: HTTP ${ZEN_WARM_CODE} (models endpoint unusable)"
fi
rm -f "$ZEN_WARM_BODY"

# 3. 验证 xiaohuxing 可用性（如果 503，记录到日志但不阻塞）
echo "[3/3] Checking xiaohuxing health..."
HEALTH=$(curl -s --connect-timeout 5 --max-time 15 \
  -H "Authorization: Bearer ${XIAOHUXING_API_KEY:?XIAOHUXING_API_KEY not set}" \
  -H "Content-Type: application/json" \
  -d '{"model":"mimo-v2.5","messages":[{"role":"user","content":"hi"}],"max_tokens":1}' \
  -o /dev/null -w "%{http_code}" \
  https://api.xiaohuxing.eu.org/v1/chat/completions 2>/dev/null || echo "unreachable")

if [ "$HEALTH" = "200" ]; then
  echo "  ✓ xiaohuxing: healthy"
else
  echo "  ⚠ xiaohuxing: HTTP $HEALTH (will use default opencode model)"
fi

echo "=== Warmup complete. Start opencode now. ==="
