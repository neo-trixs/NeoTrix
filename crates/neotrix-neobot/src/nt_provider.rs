//! `nt_provider` — 第三方模型端点注册表 + 模型池聚合.
//!
//! 对接 neotrix 模型池的方式：neotrix serve 即 OpenAI 兼容端点
//! （默认 `http://127.0.0.1:3000/v1`），在此注册为一个 provider 即可
//! （`neobot provider preset neotrix` 一键下沉）。
//!
//! 安全律（沿 nt_http_engine）：key 从环境变量或 macOS 钥匙串读，库里只存
//! **变量名**（`key_env`），永不落明文密钥；空 `key_env` = 免 key
//! （本地 Ollama/LM Studio 位）。GUI 用户可把值写进 macOS 钥匙串
//! （`nt_secrets`，按 provider 名存取）；读序 = 环境变量优先 → 钥匙串回退。
//! 运行期再加一层：读到的 key 以 [`SecretHandle`]（脱敏句柄）交回，
//! 明文只在显式消费的闭包内出现，不随句柄进日志/回执/错误消息。

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::nt_error::NtBotError;

/// 第三方端点（`providers` 表 1:1）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provider {
    pub name: String,
    pub base_url: String,
    pub key_env: String,
    pub model: String,
    pub enabled: bool,
}

/// 密钥句柄：持有明文 key，但对外一律以脱敏形态出现。
///
/// 动机（本轮 R7）：原先 `Provider::read_key` 把明文 key 以 `String` 交回调用方，
/// 而调用方在 agent 侧执行链上 ⇒ 明文可能进日志、进回执、进上下文。
/// 改为句柄后，句柄本身 `Debug`/`Display` 恒为固定脱敏串，
/// 明文只在 [`SecretHandle::with_secret`] / [`SecretHandle::expose_secret`]
/// 这两个「显式消费」出口出现。
///
/// 已知边界：本类型只保证「不被顺手带出去」，不保证「拿不到」。
/// 明文在本进程内存里仍是普通 `String`，主动调消费接口即可取到；
/// 内存不做覆写擦除（`String` 的 drop 不保证覆写字节），
/// 「agent 完全看不到明文」需要进程边界隔离，不在本类型能力范围内。
pub struct SecretHandle {
    secret: String,
}

impl SecretHandle {
    /// 构造句柄（构造受控：只有本 crate 内部能造）。
    pub(crate) fn new(secret: String) -> Self {
        Self { secret }
    }

    /// 显式消费：在闭包内拿到明文（首选出口）。
    ///
    /// 调用即视为把明文交给该闭包：闭包内禁止回传、打印、写日志，
    /// 禁止拼进错误消息；闭包返回后明文随闭包内的临时值一起丢弃。
    pub fn with_secret<T>(&self, f: impl FnOnce(&str) -> T) -> T {
        f(self.secret.as_str())
    }

    /// 显式取出明文引用（`with_secret` 的逃生口）。
    ///
    /// 调用即视为把明文交给调用方：禁止回传、打印、写日志，
    /// 禁止拼进错误消息。优先用 [`SecretHandle::with_secret`]，
    /// 让明文的作用域局限在闭包内。
    pub fn expose_secret(&self) -> &str {
        self.secret.as_str()
    }

    /// 是否为空（免 key 端点）。只暴露「有无」，不暴露内容。
    pub fn is_empty(&self) -> bool {
        self.secret.trim().is_empty()
    }
}

impl fmt::Debug for SecretHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretHandle(***)")
    }
}

impl fmt::Display for SecretHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretHandle(***)")
    }
}

/// neotrix 晶体核心默认模型名（桌面端默认选中；serve 端按其池子解析，
/// 若池子无此 id 则在模型面板里点选实际 id 即可）。
pub const NEOTRIX_CORE_MODEL: &str = "neotrix-crystal";

/// 知名端点预设：(name, base_url, key_env, model)。
/// key_env 是环境变量名（密钥永不落库）；model 空=跑时指定。
pub const PRESETS: &[(&str, &str, &str, &str)] = &[
    ("neotrix", "http://127.0.0.1:3000/v1", "NEOBOT_API_KEY", NEOTRIX_CORE_MODEL),
    ("ollama", "http://127.0.0.1:11434/v1", "", ""),
    ("lmstudio", "http://127.0.0.1:1234/v1", "", ""),
    // osaurus：macOS 本机 MLX 推理服务器（OpenAI 兼容，默认 127.0.0.1:1337）。
    // 吸收记录：docs/architecture/absorption/ABSORPTION-OSAURUS-2026-10-19.md。
    ("osaurus", "http://127.0.0.1:1337/v1", "", ""),
    ("deepseek", "https://api.deepseek.com/v1", "DEEPSEEK_API_KEY", "deepseek-chat"),
    ("openai", "https://api.openai.com/v1", "OPENAI_API_KEY", "gpt-4o-mini"),
    // 注：anthropic 原生接口非 OpenAI 兼容（x-api-key + /messages），本引擎只说
    // OpenAI 协议，故不收录 anthropic 预设（可用其兼容网关自建端点接入）。
    ("gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "GEMINI_API_KEY", ""),
    ("qwen", "https://dashscope.aliyuncs.com/compatible-mode/v1", "QWEN_API_KEY", "qwen-plus"),
    ("moonshot", "https://api.moonshot.cn/v1", "MOONSHOT_API_KEY", "moonshot-v1-8k"),
    ("zhipu", "https://open.bigmodel.cn/api/paas/v4", "ZHIPU_API_KEY", "glm-4-flash"),
];

/// 聚合后的池子行（带来源）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolModel {
    pub provider: String,
    pub id: String,
    pub owner: String,
}

impl Provider {
    /// `key_env` 必须是合法环境变量名（`[A-Za-z_][A-Za-z0-9_]*`），否则极可能是
    /// 把明文 key 粘进了该字段（2026-09-26 nvapi 事故：key 落库 + `provider list` 明文回显，
    /// 而库文件是 644）。命中即视为密钥泄露形态。
    pub fn looks_like_secret(s: &str) -> bool {
        let t = s.trim();
        if t.is_empty() || t.len() > 128 {
            return !t.is_empty();
        }
        let mut chars = t.chars();
        let first_ok = chars
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false);
        // 合法变量名才不是 secret；其余一律按泄露形态处理。
        !(first_ok && chars.all(|c| c.is_ascii_alphanumeric() || c == '_'))
    }

    pub fn validate(&self) -> Result<(), NtBotError> {
        self.validate_with_allowlist(&crate::nt_base_url_guard::allowlist_from_env())
    }

    /// 显式白名单版的入库校验（可测，不读环境变量）。
    ///
    /// 2026-10-21 吸收：`DIRECTION-RECOMMENDATIONS-2026-10-21` §1 的 SSRF 最小闭环
    /// —— 端点地址不得指向私有/链路本地/组播/CGNAT 段（云元数据接口在内），
    /// http 只允许本机回环；自建内网模型经**显式白名单**放行。
    /// 依据：`MalganisWu/red-bean-qing-tuan`（MIT）内置工具的默认安全面
    /// 「默认拒绝私网、回环、链路本地、组播、CGNAT 和未指定地址」。
    ///
    /// 判据实现见 [`crate::nt_base_url_guard`]（纯函数，无 IO）。
    /// 注意：该守卫**不解析 DNS** ⇒ 域名指向元数据地址仍能过（诚实边界见该模块文档）。
    pub fn validate_with_allowlist(&self, allowlist: &[String]) -> Result<(), NtBotError> {
        if self.name.trim().is_empty() {
            return Err(NtBotError::Invalid("provider name is empty".to_owned()));
        }
        if self.name.trim().len() > 64 {
            return Err(NtBotError::Invalid("provider name exceeds 64 chars".to_owned()));
        }
        let base = self.base_url.trim().trim_end_matches('/');
        if !(base.starts_with("http://") || base.starts_with("https://")) {
            return Err(NtBotError::Invalid(format!(
                "base_url must start with http(s)://, got '{}'",
                self.base_url
            )));
        }
        // 出网白名单门（SSRF 最小闭环）：私有/链路本地段默认拒，显式白名单放行。
        if let crate::nt_base_url_guard::BaseUrlVerdict::Deny { reason } =
            crate::nt_base_url_guard::classify_base_url(base, allowlist)
        {
            return Err(NtBotError::Invalid(format!(
                "base_url rejected by egress guard: {reason}"
            )));
        }
        // 入库门禁：key_env 存明文 key 直接拒绝（nvapi 事故复发门）。
        // 修法：export 名字=<key> 后重填变量名。
        if Self::looks_like_secret(&self.key_env) {
            return Err(NtBotError::Invalid(
                "key_env looks like a plaintext key, not a variable name (refused: key 永不落盘)；export <NAME>=<key> 后填变量名".to_owned(),
            ));
        }
        Ok(())
    }

    /// 读 key：环境变量优先（非空），缺失时回退 macOS 钥匙串（按 provider 名）。
    ///
    /// 空 key_env 不再直接返回空串 —— 用户可能只把值写进钥匙串。两条都空
    /// 才返回空串（免 key 的本地端点仍按空 key 工作）。
    ///
    /// 返回 [`SecretHandle`] 而非明文：调用方拿到的句柄 `Debug`/`Display`
    /// 恒为脱敏串，明文只在 [`SecretHandle::with_secret`] 闭包内出现。
    pub fn read_key(&self) -> SecretHandle {
        if !self.key_env.trim().is_empty() {
            if let Ok(v) = std::env::var(self.key_env.trim()) {
                if !v.trim().is_empty() {
                    return SecretHandle::new(v);
                }
            }
        }
        SecretHandle::new(crate::nt_secrets::provider_key_get(&self.name).unwrap_or_default())
    }

    fn models_url(&self) -> String {
        format!("{}/models", self.base_url.trim().trim_end_matches('/'))
    }

    /// 模型 id 入池校验（P0 审计 F3）：id 来自远端 `/models`，
    /// 非法字符（引号/尖括号/空白等）直接丢弃，不让脏串流进前端属性与请求路径。
    /// fallback 行（已配置 model 但 /models 不可达）复用同一门。
    pub fn valid_model_id(id: &str) -> bool {
        const MAX_LEN: usize = 128;
        !id.is_empty()
            && id.len() <= MAX_LEN
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/'))
    }

    /// 拉该端点模型列表（`GET /v1/models`，owner 缺失回落 id 前缀）。
    pub fn list_models(&self, timeout_secs: u64) -> Result<Vec<PoolModel>, NtBotError> {
        let timeout = Duration::from_secs(timeout_secs.clamp(1, 15));
        let mut request = ureq::get(&self.models_url()).timeout(timeout);
        let key = self.read_key();
        // 明文只在闭包内出现：拼好 Authorization 头即随请求发出，不落本地变量。
        request = key.with_secret(|secret| {
            if secret.trim().is_empty() {
                request
            } else {
                request.set("Authorization", &format!("Bearer {}", secret.trim()))
            }
        });
        let value = request
            .call()
            .map_err(|err| NtBotError::Engine {
                engine: format!("pool:{}", self.name),
                reason: format!("{err}"),
            })?
            .into_json::<serde_json::Value>()
            .map_err(|err| NtBotError::Engine {
                engine: format!("pool:{}", self.name),
                reason: format!("bad /models json: {err}"),
            })?;
        let mut out = Vec::new();
        if let Some(data) = value.get("data").and_then(|d| d.as_array()) {
            for entry in data {
                let Some(id) = entry.get("id").and_then(|v| v.as_str()) else {
                    continue;
                };
                if !Self::valid_model_id(id) {
                    continue;
                }
                let owner = entry
                    .get("owned_by")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        id.split_once('/')
                            .map(|(prefix, _)| prefix.to_owned())
                            .unwrap_or_else(|| self.name.clone())
                    });
                out.push(PoolModel {
                    provider: self.name.clone(),
                    id: id.to_owned(),
                    owner,
                });
            }
        }
        Ok(out)
    }

    /// 已配置 model 的 fallback 行（`/models` 不可达但配了 model 时不断档）。
    /// CLI `models` + 桌面 `neobot_models` 同律共用；`valid_model_id` 同门防脏串。
    pub fn fallback_row(&self) -> Option<PoolModel> {
        let id = self.model.trim().to_owned();
        if id.is_empty() || !Self::valid_model_id(&id) {
            return None;
        }
        Some(PoolModel {
            provider: self.name.clone(),
            id,
            owner: self.name.clone(),
        })
    }
}

// ===========================================================================
// 降级链（our-free-model `combo:` 熔炼，2026-10-13）
// 命名的一组车道 + 降级策略，以 `combo:<name>` 虚拟模型出现在选择器。
// 许可：Ebony-Vinyl/dsh-our-free-model 为 MIT，本处只取链语义，未取逐字代码。
// 调度接线（请求循环按 order 逐 lane 试错）不在本项：请求路径文件他窗脏，
// 记 P1-CHAIN2。本项只落顺序数学 + 校验 + 单测。
// ===========================================================================

/// 降级策略：`fallback` 固定链首起跳过坏 lane；`round-robin` 轮换起点 + 粘滞。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChainPolicy {
    Fallback,
    RoundRobin,
}

/// 命名降级链（一组 provider 名 + 策略）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallbackChain {
    /// `combo:<name>` 的 name 部分：走 `valid_model_id` 同门（进选择器防脏串）。
    pub name: String,
    /// 车道（provider 名序，按偏好）。lane 校验只要求"非空 + ≤64 字符"——
    /// 与 `Provider::validate` 对 name 的要求同口径（provider 名允许空格，
    /// 用 valid_model_id 会误伤合法端点名，故意放宽，原因记在此）。
    pub lanes: Vec<String>,
    pub policy: ChainPolicy,
    /// round-robin 粘滞轮数（同一起点连续用 N 轮；fallback 下忽略）。
    pub sticky_rounds: u32,
}

impl FallbackChain {
    /// 校验：名合法 + 至少 1 条 lane + lane 非空且 ≤64 字符。
    pub fn validate(&self) -> Result<(), NtBotError> {
        if !Provider::valid_model_id(&self.name) {
            return Err(NtBotError::Invalid(format!(
                "chain name illegal: '{}'",
                self.name
            )));
        }
        if self.lanes.is_empty() {
            return Err(NtBotError::Invalid("chain has no lanes".to_owned()));
        }
        for lane in &self.lanes {
            let t = lane.trim();
            if t.is_empty() || t.len() > 64 {
                return Err(NtBotError::Invalid(format!("chain lane illegal: '{lane}'")));
            }
        }
        Ok(())
    }

    /// 本次应试顺序（lane 名列表）。
    /// - Fallback：固定链首起，跳过 `healthy==false` 的 lane。
    /// - RoundRobin：`start_idx % len` 为起点轮转，同样跳过坏 lane；
    ///   粘滞（同一起点连用 N 轮）由调用方按轮次给 `start_idx`（`round / sticky`），
    ///   本函数只做纯顺序数学。
    ///
    /// 全坏 ⇒ 空表（调用方按"链路全灭"报错，不猜）。
    pub fn order(&self, healthy: &dyn Fn(&str) -> bool, start_idx: usize) -> Vec<String> {
        if self.lanes.is_empty() {
            return Vec::new();
        }
        let n = self.lanes.len();
        let start = match self.policy {
            ChainPolicy::Fallback => 0,
            ChainPolicy::RoundRobin => start_idx % n,
        };
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let lane = &self.lanes[(start + i) % n];
            if healthy(lane) && !out.iter().any(|x| x == lane) {
                out.push(lane.clone());
            }
        }
        out
    }

    /// 某 lane 在输出正文前失败 ⇒ 剩余顺序（跳过刚失败的该 lane；
    /// "想了很久才撞墙"正是最有价值的切换点，故**正文前**失败才整段丢弃，
    /// 已有正文的失败走调用方重试律，不归本函数）。
    pub fn next_after(&self, failed_lane: &str, healthy: &dyn Fn(&str) -> bool) -> Vec<String> {
        self.order(&|l| l != failed_lane && healthy(l), 0)
    }
}

/// 池子聚合（对话三端同律：`neobot models` CLI + 桌面 `neobot_models` +
/// `neotrix dialog models`）：启用中端点逐个 `/models` 拉取，失败则 fallback 行；
/// 按 (provider, id) 排序。禁用的端点不出池。
/// 返回（模型行，不可达端点名）：调用方按需提示（CLI 打印，桌面静默）。
pub fn pool_models(store: &crate::NeobotStore) -> (Vec<PoolModel>, Vec<String>) {
    let mut out = Vec::new();
    let mut unreachable = Vec::new();
    let Ok(providers) = store.list_providers() else {
        return (out, unreachable);
    };
    for provider in providers {
        if !provider.enabled {
            continue;
        }
        match provider.list_models(10) {
            Ok(models) => out.extend(models),
            Err(_) => {
                unreachable.push(provider.name.clone());
                if let Some(row) = provider.fallback_row() {
                    if !out.iter().any(|m| m.provider == row.provider && m.id == row.id) {
                        out.push(row);
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| (&a.provider, &a.id).cmp(&(&b.provider, &b.id)));
    (out, unreachable)
}

impl Provider {
    /// 按此端点组装 HTTP 引擎（`run --provider` 用；model 优先级：
    /// 显式覆盖 > provider.model > NEOBOT_MODEL）。
    /// 缺省三层全空时按缺省拒绝律直接报错，不猜模型。
    pub fn http_engine(
        &self,
        model_override: Option<&str>,
    ) -> Result<crate::nt_http_engine::HttpEngine, NtBotError> {
        let model = model_override
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                if self.model.trim().is_empty() {
                    None
                } else {
                    Some(self.model.trim().to_owned())
                }
            })
            .or_else(|| {
                let env = std::env::var("NEOBOT_MODEL").unwrap_or_default();
                let trimmed = env.trim().to_owned();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            })
            .ok_or_else(|| {
                NtBotError::Invalid(format!(
                    "provider '{}' has no model (set one, --model, or NEOBOT_MODEL)",
                    self.name
                ))
            })?;
        let config = crate::nt_http_engine::HttpEngineConfig {
            base_url: self.base_url.trim().trim_end_matches('/').to_owned(),
            model,
            // T11：与直连 env 路径同口径（`NEOBOT_TIMEOUT_SECS`，上 clamp 600，
            // 非法回默认 120）—— 此前写死默认，env 旋钮对 provider 路径静默失效。
            timeout_secs: crate::nt_http_engine::timeout_secs_from_env(),
        };
        config.validate()?;
        // 明文在此处离开句柄：`HttpEngine` 的构造函数签名要 `String`
        // （该类型不在本轮改动范围内），故这是本进程内明文再生的已知点。
        let api_key = self.read_key().with_secret(|secret| secret.to_owned());
        Ok(crate::nt_http_engine::HttpEngine::new(config, api_key)?
            .with_key_env_name(self.key_env.trim().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::{ChainPolicy, FallbackChain, Provider, SecretHandle, PRESETS};

    /// 测试用明文样本（形似真实 key，用于「明文不得出现在任何展示面」断言）。
    const SECRET_SAMPLE: &str = "sk-neobot-secret-sample-0123456789";

    fn provider(name: &str, base: &str) -> Provider {
        Provider {
            name: name.to_owned(),
            base_url: base.to_owned(),
            key_env: String::new(),
            model: String::new(),
            enabled: true,
        }
    }

    #[test]
    fn validation_rejects_bad_input() {
        assert!(provider("", "http://x/v1").validate().is_err());
        assert!(provider("a", "ftp://x").validate().is_err());
        assert!(provider("ok", "https://x/v1/").validate().is_ok());
    }

    /// 环境变量优先：已有 export 的 CLI/CI 不因钥匙串接入而改变行为。
    #[test]
    fn read_key_prefers_env_over_keychain() {
        let env_name = format!("NT_PROVIDER_KEY_TEST_{}", std::process::id());
        std::env::set_var(&env_name, "sk-from-env");
        let mut p = provider("nt-keychain-fallback-test", "https://x/v1");
        p.key_env = env_name.clone();
        assert_eq!(p.read_key().expose_secret(), "sk-from-env");
        std::env::remove_var(&env_name);
    }

    #[test]
    fn model_id_filter_blocks_xss_shapes() {
        // 审计 F3：远端 id 含引号/尖括号/空白即脏串。
        for bad in [
            "",
            "m\" onmouseover=\"x",
            "m'id",
            "<script>",
            "a b",
            "a\nb",
            "m;rm -rf /",
            &"x".repeat(129),
        ] {
            assert!(!Provider::valid_model_id(bad), "must reject: {bad:?}");
        }
        for good in ["gpt-4o", "org/model:v1", "neotrix-crystal", "a.b_c:d/e"] {
            assert!(Provider::valid_model_id(good), "must accept: {good}");
        }
    }

    #[test]
    fn presets_are_valid() {
        for (name, base, _, _) in PRESETS {
            assert!(provider(name, base).validate().is_ok(), "{name}");
        }
    }

    #[test]
    fn osaurus_preset_present() {
        // 吸收 2026-10-19：osaurus 本机服务器预设（预设消失或端口漂移即红）。
        let url = PRESETS.iter().find(|(n, _, _, _)| *n == "osaurus").map(|(_, b, _, _)| *b);
        assert_eq!(url, Some("http://127.0.0.1:1337/v1"));
    }

    #[test]
    fn empty_key_env_means_keyless() {
        assert_eq!(provider("o", "http://x/v1").read_key().expose_secret(), "");
    }

    #[test]
    fn fallback_row_needs_configured_valid_model() {
        // 空 model → 无行；脏串 → 无行；正常 → 行（provider 作 source/owner）。
        assert!(provider("p", "https://x/v1").fallback_row().is_none());
        let mut dirty = provider("p", "https://x/v1");
        dirty.model = "a b".to_owned();
        assert!(dirty.fallback_row().is_none());
        let mut ok = provider("p", "https://x/v1");
        ok.model = "m-1".to_owned();
        let row = ok.fallback_row().unwrap();
        assert_eq!(row.id, "m-1");
        assert_eq!(row.provider, "p");
    }

    #[test]
    fn secret_shaped_key_env_is_rejected() {
        // 2026-09-26 nvapi 事故：明文 key 进 key_env 必须入库即拒。
        assert!(!Provider::looks_like_secret(""));
        assert!(!Provider::looks_like_secret("NVAPI_KEY"));
        assert!(!Provider::looks_like_secret("_k1"));
        assert!(Provider::looks_like_secret("nvapi-abc123XYZ"));
        assert!(Provider::looks_like_secret("sk-foo"));
        assert!(Provider::looks_like_secret("has space"));
        assert!(Provider::looks_like_secret(&"x".repeat(129)));
        let mut p = provider("n", "https://x/v1");
        p.key_env = "nvapi-abc123".to_owned();
        assert!(p.validate().is_err());
        p.key_env = "NVAPI_KEY".to_owned();
        assert!(p.validate().is_ok());
    }

    // ========================================================================
    // 降级链（our-free-model `combo:` 熔炼，2026-10-13）回归
    // ========================================================================

    fn chain(name: &str, lanes: &[&str], policy: ChainPolicy) -> FallbackChain {
        FallbackChain {
            name: name.to_owned(),
            lanes: lanes.iter().map(|s| s.to_string()).collect(),
            policy,
            sticky_rounds: 2,
        }
    }

    fn all_healthy(_: &str) -> bool {
        true
    }

    #[test]
    fn chain_validate_rejects_bad_shapes() {
        assert!(chain("", &["a"], ChainPolicy::Fallback).validate().is_err());
        assert!(chain("a b", &["a"], ChainPolicy::Fallback).validate().is_err());
        assert!(chain("ok", &[], ChainPolicy::Fallback).validate().is_err());
        assert!(chain("ok", &[""], ChainPolicy::Fallback).validate().is_err());
        assert!(chain("ok", &["a"], ChainPolicy::Fallback).validate().is_ok());
        // lane 允许空格（与 Provider::validate 对 name 同口径，不误伤合法端点名）
        assert!(chain("ok", &["my provider"], ChainPolicy::Fallback).validate().is_ok());
    }

    #[test]
    fn fallback_order_skips_unhealthy() {
        let c = chain("f", &["a", "b", "c"], ChainPolicy::Fallback);
        assert_eq!(c.order(&all_healthy, 99), vec!["a", "b", "c"]);
        assert_eq!(c.order(&|l| l != "a", 0), vec!["b", "c"]);
        assert!(c.order(&|_| false, 0).is_empty(), "全坏 ⇒ 空表，不猜");
    }

    #[test]
    fn round_robin_rotates_start() {
        let c = chain("r", &["a", "b", "c"], ChainPolicy::RoundRobin);
        assert_eq!(c.order(&all_healthy, 0), vec!["a", "b", "c"]);
        assert_eq!(c.order(&all_healthy, 1), vec!["b", "c", "a"]);
        assert_eq!(c.order(&all_healthy, 4), vec!["b", "c", "a"], "4 % 3 == 1");
        // 粘滞由调用方折叠轮次：round/2 相同的轮给同一起点
        assert_eq!(c.order(&all_healthy, 2 / 2), c.order(&all_healthy, 3 / 2));
    }

    #[test]
    fn next_after_drops_failed_lane() {
        let c = chain("f", &["a", "b", "c"], ChainPolicy::Fallback);
        assert_eq!(c.next_after("a", &all_healthy), vec!["b", "c"]);
        assert_eq!(c.next_after("zzz", &all_healthy), vec!["a", "b", "c"]);
    }

    // ========================================================================
    // 密钥句柄（R7：运行期明文不被顺手带出）
    // ========================================================================

    #[test]
    fn secret_handle_debug_and_display_are_redacted() {
        let handle = SecretHandle::new(SECRET_SAMPLE.to_owned());
        let debug = format!("{handle:?}");
        let display = format!("{handle}");
        assert!(!debug.contains(SECRET_SAMPLE), "Debug 泄露明文: {debug}");
        assert!(
            !display.contains(SECRET_SAMPLE),
            "Display 泄露明文: {display}"
        );
        assert!(!debug.contains("0123456789"), "Debug 泄露明文片段: {debug}");
        // 脱敏形态是固定串：不随明文内容或长度变化（免得长度本身成为侧信道）。
        assert_eq!(debug, "SecretHandle(***)");
        assert_eq!(display, "SecretHandle(***)");
    }

    #[test]
    fn secret_handle_expose_returns_plaintext() {
        let handle = SecretHandle::new(SECRET_SAMPLE.to_owned());
        assert_eq!(handle.expose_secret(), SECRET_SAMPLE);
        assert_eq!(handle.with_secret(|s| s.to_owned()), SECRET_SAMPLE);
        assert!(!handle.is_empty());
        assert!(SecretHandle::new("   ".to_owned()).is_empty());
        assert!(SecretHandle::new(String::new()).is_empty());
    }

    #[test]
    fn secret_handle_in_error_message_stays_redacted() {
        // 错误消息里带句柄是常态（provider 上下文、回执拼装），
        // 脱敏 Display 保证明文不进错误串。
        let handle = SecretHandle::new(SECRET_SAMPLE.to_owned());
        let message =
            super::NtBotError::Invalid(format!("provider key rejected: {handle}")).to_string();
        assert!(
            !message.contains(SECRET_SAMPLE),
            "错误消息泄露明文: {message}"
        );
        // 明文误写进 key_env 时，入库校验的错误消息也不得回显该值。
        let mut p = provider("n", "https://x/v1");
        p.key_env = SECRET_SAMPLE.to_owned();
        let error = p.validate().unwrap_err().to_string();
        assert!(!error.contains(SECRET_SAMPLE), "校验错误泄露明文: {error}");
    }

    #[test]
    fn read_key_returns_redacted_handle() {
        let env_name = format!("NT_PROVIDER_HANDLE_TEST_{}", std::process::id());
        std::env::set_var(&env_name, SECRET_SAMPLE);
        let mut p = provider("nt-handle-redaction-test", "https://x/v1");
        p.key_env = env_name.clone();
        let handle = p.read_key();
        std::env::remove_var(&env_name);
        assert!(
            !format!("{handle:?}").contains(SECRET_SAMPLE),
            "读出的句柄 Debug 泄露明文"
        );
        assert!(
            !format!("{handle}").contains(SECRET_SAMPLE),
            "读出的句柄 Display 泄露明文"
        );
        assert_eq!(handle.expose_secret(), SECRET_SAMPLE);
    }
}
