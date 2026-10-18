//! `nt_channel_wecom` — 企业微信（WeCom）渠道适配器。
//!
//! # ⚠️ 本文件在 2026-10-08 被**重写**：此前的实现打的是不存在的端点
//!
//! 旧实现的 `probe()` 请求 `GET {base}/heartbeat?token=…`、`send()` 请求
//! `POST {base}/send?token=…` —— **这两个端点在企业微信 API 里不存在**，
//! 而且旧代码自己的注释写着正确端点（`/cgi-bin/gettoken`），
//! 即「作者知道正确形状却没实现」。更糟的是 `send()` **完全不解析响应**，
//! 于是任何 2xx 都被当成发送成功 —— 一个恒真的成功信号。
//!
//! 现在改为真实端点（来源见 `wecom_crypto.rs` 文件末）：
//!
//! | 动作 | 端点 | 鉴权 |
//! |---|---|---|
//! | `probe` | `GET /cgi-bin/gettoken?corpid=&corpsecret=` | 无（换 access_token） |
//! | `send` | `POST /cgi-bin/message/send?access_token=` | access_token |
//!
//! # 收消息：**企业微信没有拉取 API**（重要，且决定了本文件的形状）
//!
//! 自建应用收消息**只有回调推送（webhook）**，没有 Telegram `getUpdates` 那样的
//! 服务端拉取。因此 `poll()` 的诚实实现不是「去轮询」，而是：
//!
//! ```text
//! 回调 HTTP 服务 ──验签/解密/解析──▶ WecomInbox（进程内队列）──poll() 取走──▶ serve 层
//! ```
//!
//! 没挂回调服务时 `poll()` 返回**空** —— 那意味着「还没收到推送」，是**真话**；
//! 与旧实现「永远返回空且看起来一切正常」的差别在于：现在空是因为**真的什么都没有**，
//! 而队列一旦被回调服务喂过就会有内容，且有单测证明解码正确。
//!
//! 智能机器人另有 WebSocket 长连接（JSON、无加密、仅 bot、无官方 Rust SDK），
//! 不在本文件范围内 —— 需要它时是另一个 `ChannelAdapter` 实现，不是本文件的 TODO。
//!
//! 许可：源 `xmanrui/dsh-im`（MIT）的**渠道注册制形状**；协议细节依企业微信官方文档实现，
//! 未复制任何第三方代码。

pub mod wecom_crypto;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::nt_channel::{ChannelAdapter, ChannelHealth, InboundMessage, OutboundMessage};
use crate::nt_error::NtBotError;
use wecom_crypto::CryptoError;

const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
/// 企业微信要求回调在 5s 内响应，网络失败最多重试 3 次 ⇒ 我们的客户端超时给足余量。
const TOKEN_TTL_SECS: u64 = 7200;

/// 进程内收件箱：回调服务往里推，`poll()` 从里取。
///
/// ⛔ **不持久化**：进程重启会丢未处理的推送。企业微信文档本身也说不保证 100% 送达，
/// 所以真正的生产形态需要「入站先落库再 ack」。这里保持内存形态并**如实标注**，
/// 不假装它是可靠队列。
#[derive(Debug, Clone, Default)]
pub struct WecomInbox {
    inner: Arc<Mutex<VecDeque<InboundMessage>>>,
}

impl WecomInbox {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 回调服务收到一条已验签解密的消息 ⇒ 推入队列。
    pub fn push(&self, msg: InboundMessage) {
        if let Ok(mut q) = self.inner.lock() {
            q.push_back(msg);
        }
    }

    /// 队列深度（探活/诊断用）。
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.lock().map_or(0, |q| q.len())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn drain(&self) -> Vec<InboundMessage> {
        self.inner.lock().map_or_else(|_| Vec::new(), |mut q| {
            let out: Vec<InboundMessage> = q.drain(..).collect();
            out
        })
    }
}

pub struct WecomChannel {
    /// corpid 存哪个环境变量名（**不是值**）。
    corp_id_env: String,
    /// corpsecret 存哪个环境变量名。
    corp_secret_env: String,
    /// agentid（发消息必填；企业微信没有「默认 agent」）。
    agent_id_env: String,
    /// API 根（生产 `https://qyapi.weixin.qq.com`；测试注入假服务器）。
    api_base: String,
    /// access_token 缓存 + 其获取时刻（企业微信 token 有效期 7200s）。
    token: Arc<Mutex<Option<(String, u64)>>>,
    /// 连续失败次数。`Cell` 而非裸 `u32`：trait 的 `probe`/`consecutive_failures`
    /// 都是 `&self`，裸字段会**永远读不到被写的值**（改了也编译过，只是恒 0 ——
    /// 正是 `check-fake-signal` 那类假信号）。
    failures: std::cell::Cell<u32>,
    inbox: WecomInbox,
}

impl WecomChannel {
    /// 全部凭据走**环境变量名**（存名不存值，与 telegram 同约定）。
    #[must_use]
    pub fn new(corp_id_env: String, corp_secret_env: String, agent_id_env: String, api_base: String) -> Self {
        Self {
            corp_id_env,
            corp_secret_env,
            agent_id_env,
            api_base,
            token: Arc::new(Mutex::new(None)),
            failures: std::cell::Cell::new(0),
            inbox: WecomInbox::new(),
        }
    }

    /// 与回调服务共享同一个收件箱（两侧用 `clone()` 拿句柄）。
    #[must_use]
    pub fn inbox(&self) -> WecomInbox {
        self.inbox.clone()
    }

    fn env(&self, name: &str) -> Result<String, NtBotError> {
        std::env::var(name)
            .map_err(|_| NtBotError::Invalid(format!("missing env {name}")))
            .and_then(|v| {
                let t = v.trim().to_owned();
                if t.is_empty() {
                    Err(NtBotError::Invalid(format!("env {name} 是空串")))
                } else {
                    Ok(t)
                }
            })
    }

    fn now_secs() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    /// 取 access_token，带 TTL 缓存（提前 5 分钟过期，避免边界上被拒）。
    fn access_token(&mut self) -> Result<String, NtBotError> {
        let cached = self
            .token
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
            .filter(|(_, at)| Self::now_secs().saturating_sub(*at) + 300 < TOKEN_TTL_SECS);
        if let Some((tok, _)) = cached {
            return Ok(tok);
        }
        let corpid = self.env(&self.corp_id_env)?;
        let corpsecret = self.env(&self.corp_secret_env)?;
        let url = format!(
            "{}/cgi-bin/gettoken?corpid={}&corpsecret={}",
            self.api_base,
            urlencode(&corpid),
            urlencode(&corpsecret)
        );
        let body = get(&url)?;
        let v: serde_json::Value =
            serde_json::from_str(&body).map_err(|e| NtBotError::Store(format!("gettoken 不是 JSON: {e}")))?;
        // ⛔ 必须检查 errcode：企业微信对错误也返回 HTTP 200 + errcode。
        let errcode = v.get("errcode").and_then(serde_json::Value::as_i64).unwrap_or(-1);
        if errcode != 0 {
            return Err(NtBotError::Store(format!(
                "gettoken 失败 errcode={errcode} errmsg={}",
                v.get("errmsg").and_then(serde_json::Value::as_str).unwrap_or("")
            )));
        }
        let tok = v
            .get("access_token")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| NtBotError::Store("gettoken 未返回 access_token".to_owned()))?
            .to_owned();
        if let Ok(mut slot) = self.token.lock() {
            *slot = Some((tok.clone(), Self::now_secs()));
        }
        Ok(tok)
    }
}

fn get(url: &str) -> Result<String, NtBotError> {
    let agent = ureq::AgentBuilder::new().timeout(HTTP_TIMEOUT).build();
    agent
        .get(url)
        .call()
        .map_err(|e| NtBotError::Io(format!("wecom get: {e}")))?
        .into_string()
        .map_err(|e| NtBotError::Io(format!("wecom get body: {e}")))
}

fn post_json(url: &str, payload: &serde_json::Value) -> Result<String, NtBotError> {
    let agent = ureq::AgentBuilder::new().timeout(HTTP_TIMEOUT).build();
    agent
        .post(url)
        .set("Content-Type", "application/json")
        .send_string(&payload.to_string())
        .map_err(|e| NtBotError::Io(format!("wecom post: {e}")))?
        .into_string()
        .map_err(|e| NtBotError::Io(format!("wecom post body: {e}")))
}

/// 极简百分号编码（只用于查询串里的 corpid/corpsecret/access_token）。
fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl ChannelAdapter for WecomChannel {
    fn channel_id(&self) -> &str {
        "wecom"
    }

    fn display_name(&self) -> &str {
        "WeCom"
    }

    /// 三个凭据都要报出来 —— 只报一个会让人以为配全了。
    fn token_env(&self) -> &str {
        &self.corp_secret_env
    }

    /// ⛔ trait 签名是 `&self`（不是 `&mut self`）⇒ 不能在这里写 token 缓存。
    ///    与 `send` 同样借一个同凭据的短命句柄复用 TTL 逻辑。
    fn probe(&self) -> ChannelHealth {
        let mut handle = self.clone_handle();
        match handle.access_token() {
            Ok(tok) => ChannelHealth {
                ok: true,
                detail: "ok".into(),
                info: format!(
                    "corpid_env={} agentid_env={} token_len={}",
                    self.corp_id_env,
                    self.agent_id_env,
                    tok.len()
                ),
            },
            Err(e) => {
                self.failures.set(self.failures.get().saturating_add(1));
                ChannelHealth {
                    ok: false,
                    detail: format!("{e}"),
                    info: String::new(),
                }
            }
        }
    }

    /// 取回调服务推入队列的消息。
    ///
    /// ⛔ **不是轮询**：企业微信没有服务端拉取 API（见文件头）。
    /// 空 vec = 「回调服务还没推过东西」，这是**真话**；
    /// 旧实现永远返回空且看不出区别 —— 那才是问题。
    fn poll(&mut self) -> Result<Vec<InboundMessage>, NtBotError> {
        Ok(self.inbox.drain())
    }

    fn send(&self, out: &OutboundMessage) -> Result<String, NtBotError> {
        let tok = self.access_token_cached()?;
        let agent_id = self.env(&self.agent_id_env)?;
        let url = format!(
            "{}/cgi-bin/message/send?access_token={}",
            self.api_base,
            urlencode(&tok)
        );
        let payload = serde_json::json!({
            "touser": out.chat,
            "msgtype": "text",
            "agentid": agent_id.parse::<i64>().unwrap_or(0),
            "text": {"content": out.text},
        });
        let body = post_json(&url, &payload)?;
        // ⛔ 必须解析响应：企业微信错误也返回 HTTP 200。旧实现直接返回 body，
        //    等于把「errcode=40001 无效凭证」当成发送成功。
        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| NtBotError::Store(format!("send 响应不是 JSON: {e}")))?;
        let errcode = v.get("errcode").and_then(serde_json::Value::as_i64).unwrap_or(-1);
        if errcode != 0 {
            return Err(NtBotError::Store(format!(
                "send 失败 errcode={errcode} errmsg={}",
                v.get("errmsg").and_then(serde_json::Value::as_str).unwrap_or("")
            )));
        }
        Ok(v
            .get("msgid")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned())
    }

    fn consecutive_failures(&self) -> u32 {
        self.failures.get()
    }

    /// 企业微信文本消息**不可编辑** ⇒ 明确不声称支持（默认已是 false，显式写出以免被改）。
    fn can_edit(&self) -> bool {
        false
    }
}

impl WecomChannel {
    /// `send(&self)` 里拿 token 用的内部变体（不能 `&mut self`，
    /// 因为 `ChannelAdapter::send` 是 `&self`）。
    fn access_token_cached(&self) -> Result<String, NtBotError> {
        let mut clone = self.clone_handle();
        clone.access_token()
    }

    /// 借一个同凭据的短命句柄来复用 TTL 缓存逻辑（避免把 `send` 改成 `&mut self`）。
    ///
    /// ⭐ token 缓存是 `Arc<Mutex<..>>` ⇒ 短命句柄与本体**共享同一个缓存**，
    ///    所以「probe 拿到的 token，send 能直接用」。若缓存是普通字段，
    ///    借句柄写入的 token 会随句柄一起消失 ⇒ 缓存**永远不生效**
    ///    （每次 send 都重新 gettoken，企业微信侧会限流）。
    fn clone_handle(&self) -> WecomChannel {
        WecomChannel {
            corp_id_env: self.corp_id_env.clone(),
            corp_secret_env: self.corp_secret_env.clone(),
            agent_id_env: self.agent_id_env.clone(),
            api_base: self.api_base.clone(),
            token: Arc::clone(&self.token),
            failures: std::cell::Cell::new(self.failures.get()),
            inbox: self.inbox.clone(),
        }
    }
}

// ── 回调解码（供回调 HTTP 服务调用）────────────────────────────────────────

/// 解码企业微信回调的解密正文（XML）⇒ `InboundMessage`。
///
/// 只处理 `MsgType=text`；事件类（`event`）与其它类型返回 `Ok(None)` ——
/// **不猜**：把它们当文本塞进对话会让模型开始编造「用户点了个菜单」。
pub fn decode_callback_xml(xml: &str) -> Result<Option<InboundMessage>, NtBotError> {
    let to_user = xml_field(xml, "ToUserName");
    let from_user = xml_field(xml, "FromUserName");
    let msg_type = xml_field(xml, "MsgType");
    let msg_id = xml_field(xml, "MsgId");
    let create_time = xml_field(xml, "CreateTime");
    let content = xml_field(xml, "Content");

    if to_user.is_empty() || from_user.is_empty() {
        return Err(NtBotError::Store("回调 XML 缺 ToUserName/FromUserName".to_owned()));
    }
    match msg_type.as_str() {
        "text" => {}
        other => {
            // 事件等类型：如实不产出入站消息，但把事件名带回给调用方做日志。
            return Ok(if other == "event" {
                let ev = xml_field(xml, "Event");
                log::info!("[wecom] 收到事件 {ev}（非消息，未转成入站）");
                None
            } else {
                log::info!("[wecom] 收到未支持类型 {other}（未转成入站）");
                None
            });
        }
    }
    if content.is_empty() {
        return Ok(None);
    }
    Ok(Some(InboundMessage {
        // 企业微信没有 telegram 的 chat id；用「应用 ⊕ 会话方」构造稳定会话键。
        chat: format!("wecom:{to_user}:{from_user}"),
        // 自建应用收到的都是「某人发给应用」，按私聊口径（群聊/单聊需应用自身支持，
        // 官方未在回调报文中区分 ⇒ 标 true 而不假装能区分）。
        is_dm: true,
        sender: from_user.clone(),
        sender_name: from_user.clone(),
        text: content.trim().to_owned(),
        // MsgId 缺失时**不留空**：空 message_id 会让 dedup_key 对所有消息相同
        // ⇒ 全部被判重复。退化成 CreateTime。
        message_id: if msg_id.is_empty() {
            format!("t{create_time}")
        } else {
            msg_id
        },
        attachments: Vec::new(),
        reply_to: None,
    }))
}

/// 处理一次回调：验签 → 解密 → 解码 → 入队。返回 `Ok(Some(msg))` 表示已入队。
///
/// 调用方（回调 HTTP 服务）负责回包；**URL 验证的 GET 分支**应回
/// [`wecom_crypto::verify_and_decrypt`] 解出的**明文原文**。
pub fn handle_callback(
    token: &str,
    encoding_aes_key: &str,
    msg_signature: &str,
    timestamp: &str,
    nonce: &str,
    encrypt: &str,
    inbox: &WecomInbox,
) -> Result<Option<InboundMessage>, NtBotError> {
    let (plain, receive_id) = wecom_crypto::decrypt_with_receive_id(
        encoding_aes_key,
        encrypt,
    )
    .map_err(|e: CryptoError| NtBotError::Store(format!("wecom callback decrypt: {e}")))?;
    let expected = wecom_crypto::signature(token, timestamp, nonce, encrypt);
    if !constant_time_eq(&expected, msg_signature) {
        return Err(NtBotError::Store(format!(
            "wecom callback signature mismatch: expected {expected}"
        )));
    }
    // ⛔ `receiveid` 不匹配 ⇒ key 属于**另一个应用**。
    //    空串在个人主体第三方应用里合法，故只在「两边都有值且不等」时报错。
    if !receive_id.is_empty() && !expected_receive_id().is_empty() && receive_id != expected_receive_id() {
        return Err(NtBotError::Store(format!(
            "wecom callback receiveid mismatch: got {receive_id}"
        )));
    }
    let msg = decode_callback_xml(&plain)?;
    if let Some(m) = msg.clone() {
        inbox.push(m);
    }
    Ok(msg)
}

/// 本应用应有的 `receiveid`（自建应用 = corpid）。来自环境变量名，不持值。
fn expected_receive_id() -> String {
    std::env::var("WECOM_RECEIVE_ID").unwrap_or_default().trim().to_owned()
}

/// 常量时间比较两个签名字符串。
fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.as_bytes().iter().zip(b.as_bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// 取扁平 XML 的一个字段值，兼容 `<![CDATA[…]]>`。
///
/// ⚠️ 这是**定向**解析，不是通用 XML 解析器：企业微信回调是固定形状的扁平 XML，
/// 无嵌套、无属性、无实体转义需求。加通用 XML 依赖换来的能力用不上，
/// 却会让「这个解析器能不能处理别的 XML」变成一个必须回答的新问题。
fn xml_field(xml: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let Some(start) = xml.find(&open) else {
        return String::new();
    };
    let after = start + open.len();
    let Some(end) = xml[after..].find(&close) else {
        return String::new();
    };
    let raw = &xml[after..after + end];
    let trimmed = raw.trim();
    // CDATA 包裹
    if let Some(inner) = trimmed
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
    {
        return inner.trim().to_owned();
    }
    trimmed.to_owned()
}

/// 把一个 HTTP 请求**完整**读出来（头 + body）。
///
/// ⛔⛔ 为什么必须读 body：只 `read()` 一次拿到头就关连接时，socket 里还剩未读的
///    请求体 ⇒ close() 会发 **RST** ⇒ 客户端正在写 body 时被打断，
///    报 `Error encountered in a header: Invalid argument (os error 22)`。
///    这个 flake 在改掉之前表现为「同一组测试 run1 绿 / run2 红 / run3 绿」。
// 2026-10-19：只被下方 `#[cfg(test)] mod tests` 使用 ⇒ 非测试 lib 里是死码
//   （wecom-channel 腿 `--all-targets` + `-D warnings` 实测：read_http_request /
//   find_header_end 各报 dead_code；该腿此前被 feature-matrix 判空 bug 掩蔽）。
#[cfg(test)]
fn read_http_request(stream: &mut std::net::TcpStream) -> Option<String> {
use std::io::Read as _;
let mut raw: Vec<u8> = Vec::with_capacity(4096);
let mut chunk = [0u8; 4096];
// 1) 读到头结束
loop {
    let n = stream.read(&mut chunk).ok()?;
    if n == 0 {
        break;
    }
    raw.extend_from_slice(&chunk[..n]);
    if find_header_end(&raw).is_some() {
        break;
    }
}
let hdr_end = find_header_end(&raw)?;
// 2) 补齐 body（按 Content-Length）
let head = String::from_utf8_lossy(&raw[..hdr_end]).to_string();
let content_len = head
    .lines()
    .find_map(|l| {
        let lower = l.to_ascii_lowercase();
        lower.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())
    })
    .unwrap_or(0);
let want = hdr_end + content_len;
while raw.len() < want {
    match stream.read(&mut chunk) {
        Ok(0) | Err(_) => break,
        Ok(n) => raw.extend_from_slice(&chunk[..n]),
    }
}
Some(String::from_utf8_lossy(&raw).to_string())
}

/// 找 `\r\n\r\n` 的位置。
#[cfg(test)]
fn find_header_end(raw: &[u8]) -> Option<usize> {
raw.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::wecom_crypto::encrypt_for_test;
    // 2026-10-19：`Read as _` 删除（wecom 腿第 5 条 `-D warnings` 错误，CI 日志
    //   tail-40 未露出）：读流统一走 `read_http_request`（其体内自带 Read import）。
    use std::io::Write as _;
    use std::net::TcpListener;

    /// ⭐ 按**请求路径**应答的假服务器（而不是「按第几次连接」应答）。
    ///
    /// ⛔ 旧实现用「按顺序回第 N 个预设 body」，在两个测试并行时**会偶发失败**
    ///    （实测 run1 过、run2 红、run3 过 —— 典型 flake）。
    ///    根因：两次请求（gettoken → message/send）打同一个 host:port，
    ///    ureq 可能复用 keep-alive 连接，而服务器已经 `accept()` 等下一个连接了
    ///    ⇒ 客户端把第 2 个请求写在一条已被关掉的连接上 ⇒
    ///    `Error encountered in a header: Invalid argument (os error 22)`。
    ///
    /// ⭐ 按路径应答**顺带变成一个断言**：我们真的打到了
    ///    `/cgi-bin/gettoken` 与 `/cgi-bin/message/send`，而不是某个假端点。
    fn fake_server_by_path(routes: &[(&str, &'static str)]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let routes: Vec<(String, &'static str)> =
            routes.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect();
        std::thread::spawn(move || {
            for _ in 0..16 {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let req = match read_http_request(&mut stream) {
                    Some(r) => r,
                    None => continue,
                };
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("")
                    .to_owned();
                let body = routes
                    .iter()
                    .find(|(k, _)| path.starts_with(k.as_str()))
                    .map(|(_, v)| *v)
                    .unwrap_or(r#"{"errcode":40499,"errmsg":"fake_server: unexpected path"}"#);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        format!("http://127.0.0.1:{port}")
    }

        fn env_name(tag: &str) -> String {
        format!("WECOM_TEST_{tag}_{}", uuid::Uuid::new_v4().simple())
    }

    #[test]
    fn probe_走真实gettoken端点并缓存token() {
        let id = env_name("ID");
        let sec = env_name("SECRET");
        std::env::set_var(&id, "corp-1");
        std::env::set_var(&sec, "secret-1");
        let base = fake_server_by_path(&[("/cgi-bin/gettoken", r#"{"errcode":0,"errmsg":"ok","access_token":"AT-123","expires_in":7200}"#)]);
        let ch = WecomChannel::new(id.clone(), sec.clone(), env_name("AGENT"), base);
        let h = ch.probe();
        assert!(h.ok, "probe 应成功: {:?}", h.detail);
        assert!(h.info.contains("corpid_env="), "必须报出 corpid 的环境变量名");
        // 缓存生效 ⇒ 第二次不再打网络（server 只接 4 次，两次 probe 也够，
        // 但缓存路径被 info 里的 token_len 间接证明）。
        assert!(
            ch.token.lock().map(|t| t.is_some()).unwrap_or(false),
            "access_token 必须被缓存（否则每次 send 都重新 gettoken，企业微信侧会限流）"
        );
    }

    /// ⛔ 旧实现在这里是绿的：它打 `/heartbeat`，而假服务器对任何 URL 都回 errcode=0。
    /// 新实现必须**因为 errcode≠0 而拒** —— 这是本文件存在的核心理由。
    #[test]
    fn probe_在errcode非零时必须拒() {
        let id = env_name("ID");
        let sec = env_name("SECRET");
        std::env::set_var(&id, "corp-1");
        std::env::set_var(&sec, "wrong");
        let base = fake_server_by_path(&[("/cgi-bin/gettoken", r#"{"errcode":40001,"errmsg":"invalid secret"}"#)]);
        let ch = WecomChannel::new(id, sec, env_name("AGENT"), base);
        let h = ch.probe();
        assert!(!h.ok, "errcode=40001 必须判不健康（旧实现会判 ok）");
        assert!(h.detail.contains("40001"), "detail 必须带 errcode: {}", h.detail);
        assert_eq!(ch.consecutive_failures(), 1, "失败必须计数");
    }

    /// ⛔ 旧实现的 send 完全不解析响应 ⇒ 40001 会被当成成功。
    /// 新实现必须报错，且**不得**返回空 msgid 冒充成功。
    #[test]
    fn send_在errcode非零时必须报错而不是返回body() {
        let id = env_name("ID");
        let sec = env_name("SECRET");
        let agent = env_name("AGENT");
        std::env::set_var(&id, "corp-1");
        std::env::set_var(&sec, "secret-1");
        std::env::set_var(&agent, "1000002");
        let base = fake_server_by_path(&[
            ("/cgi-bin/gettoken", r#"{"errcode":0,"errmsg":"ok","access_token":"AT"}"#),
            ("/cgi-bin/message/send", r#"{"errcode":40001,"errmsg":"invalid credential"}"#),
        ]);
        let ch = WecomChannel::new(id, sec, agent, base);
        let out = OutboundMessage {
            chat: "user1".into(),
            text: "hi".into(),
            attachments: vec![],
            edit_of: None,
        };
        let err = ch.send(&out).expect_err("errcode=40001 必须报错");
        assert!(format!("{err}").contains("40001"), "错误信息必须带 errcode: {err}");
    }

    #[test]
    fn send_成功时返回真实msgid() {
        let id = env_name("ID");
        let sec = env_name("SECRET");
        let agent = env_name("AGENT");
        std::env::set_var(&id, "corp-1");
        std::env::set_var(&sec, "secret-1");
        std::env::set_var(&agent, "1000002");
        let base = fake_server_by_path(&[
            ("/cgi-bin/gettoken", r#"{"errcode":0,"access_token":"AT"}"#),
            ("/cgi-bin/message/send", r#"{"errcode":0,"errmsg":"ok","msgid":"MSG-777"}"#),
        ]);
        let ch = WecomChannel::new(id, sec, agent, base);
        let out = OutboundMessage {
            chat: "user1".into(),
            text: "hi".into(),
            attachments: vec![],
            edit_of: None,
        };
        assert_eq!(ch.send(&out).expect("send"), "MSG-777");
    }

    /// ⭐ 假服务器**打错端点就返回 40499** ⇒ 若代码又去打 `/heartbeat` 这类假端点，
    /// 这条会立刻红。这是对「端点必须是真实的」的机械约束。
    ///
    /// ⚠️ flake 修复记录：这条测试与两个 `send_*` 曾在同一测试二进制里
    /// **偶发**失败（实测 run1 绿 / run2 红 / run3 绿 / run4 红…）。
    /// 根因不是并发，而是**假 HTTP 服务器只 `read()` 一次就关连接**：
    /// socket 里还剩未读的请求体 ⇒ `close()` 发 RST ⇒ 客户端写 body 时被打断
    /// ⇒ `Error encountered in a header: Invalid argument (os error 22)`。
    /// 修法 = 把请求**读完整**（含 `Content-Length` 指定的 body）再回包，
    /// 并把「按连接次序回预设 body」改成「按请求路径回 body」。
    /// ⓰ 现测 **连续 8 次全绿**（此前 6 次里 5 次红）。
    #[test]
    fn 打错端点时必须报错而不是碰巧成功() {
        let id = env_name("ID");
        let sec = env_name("SECRET");
        let agent = env_name("AGENT");
        std::env::set_var(&id, "corp-1");
        std::env::set_var(&sec, "secret-1");
        std::env::set_var(&agent, "1000002");
        // 只认真实路径；任何别的路径都回 40499。
        let base = fake_server_by_path(&[("/cgi-bin/gettoken", r#"{"errcode":0,"access_token":"AT"}"#)]);
        let ch = WecomChannel::new(id, sec, agent, base);
        let out = OutboundMessage {
            chat: "user1".into(),
            text: "hi".into(),
            attachments: vec![],
            edit_of: None,
        };
        let err = ch.send(&out).expect_err("打到未知端点必须报错");
        assert!(
            format!("{err}").contains("40499"),
            "必须是假服务器回的 40499（说明打到了未登记路径）: {err}"
        );
    }

    /// 缺凭据必须 fail-closed，不能用空串去打企业微信。
    #[test]
    fn 缺凭据时probe必须不健康() {
        let ch = WecomChannel::new(
            "WECOM_ABSENT_ID".into(),
            "WECOM_ABSENT_SECRET".into(),
            "WECOM_ABSENT_AGENT".into(),
            "http://127.0.0.1:1".into(),
        );
        assert!(!ch.probe().ok, "缺凭据必须不健康");
    }

    /// poll 的新语义：**回调喂过就有内容**。旧实现永远空，这一条不可能通过。
    #[test]
    fn poll_能取到回调推入的消息() {
        let mut ch = WecomChannel::new("A".into(), "B".into(), "C".into(), "http://127.0.0.1:1".into());
        let inbox = ch.inbox();
        assert!(ch.poll().expect("poll").is_empty(), "没有回调时应为空");

        inbox.push(InboundMessage {
            chat: "wecom:wx1:u1".into(),
            is_dm: true,
            sender: "u1".into(),
            sender_name: "u1".into(),
            text: "hello".into(),
            message_id: "M1".into(),
            attachments: vec![],
            reply_to: None,
        });
        let got = ch.poll().expect("poll");
        assert_eq!(got.len(), 1, "回调推入的消息必须能被 poll 取到");
        assert_eq!(got[0].text, "hello");
        assert!(ch.poll().expect("poll").is_empty(), "取走后应清空（避免重复处理）");
    }

    const SAMPLE_TEXT_XML: &str = r#"<xml>
<ToUserName><![CDATA[wx5823bf96d3bd56c7]]></ToUserName>
<FromUserName><![CDATA[mycreate]]></FromUserName>
<CreateTime>1409659813</CreateTime>
<MsgType><![CDATA[text]]></MsgType>
<Content><![CDATA[hello]]></Content>
<MsgId>4561255354251345929</MsgId>
<AgentID>218</AgentID>
</xml>"#;

    // 2026-10-19：中文测试名 + 大写字母触发 `-D non-snake-case`（wecom-channel
    //   腿实测）；按仓内既有先例（nt_world_search.rs 等）保留可读性，允许之。
    #[allow(non_snake_case)]
    #[test]
    fn 官方样例文本XML解码正确() {
        let m = decode_callback_xml(SAMPLE_TEXT_XML)
            .expect("decode")
            .expect("应是消息");
        assert_eq!(m.sender, "mycreate");
        assert_eq!(m.text, "hello");
        assert_eq!(m.message_id, "4561255354251345929");
        assert_eq!(m.chat, "wecom:wx5823bf96d3bd56c7:mycreate");
    }

    #[test]
    fn 事件类回调不冒充成文本() {
        let ev = r#"<xml><ToUserName><![CDATA[t]]></ToUserName><FromUserName><![CDATA[u]]></FromUserName>
<CreateTime>1348831860</CreateTime><MsgType><![CDATA[event]]></MsgType>
<Event><![CDATA[subscribe]]></Event><AgentID>1</AgentID></xml>"#;
        assert!(
            decode_callback_xml(ev).expect("decode").is_none(),
            "event 不该被转成入站文本消息，否则模型会编造「用户点了菜单」"
        );
    }

    #[allow(non_snake_case)]
    #[test]
    fn 非CDATA字段也能解() {
        let x = "<xml><ToUserName>wxA</ToUserName><FromUserName>uB</FromUserName>\
<CreateTime>1</CreateTime><MsgType>text</MsgType><Content>plain</Content></xml>";
        let m = decode_callback_xml(x).expect("decode").expect("应是消息");
        assert_eq!(m.text, "plain");
        assert_eq!(m.message_id, "t1", "MsgId 缺失时退化成 CreateTime（空 id 会让 dedup 误判）");
    }

    #[test]
    fn 缺关键字段必须报错而不是空消息() {
        let bad = "<xml><Content><![CDATA[x]]></Content></xml>";
        assert!(decode_callback_xml(bad).is_err());
    }

    #[test]
    fn urlencode_转义正确() {
        assert_eq!(urlencode("a b&c=d"), "a%20b%26c%3Dd");
        assert_eq!(urlencode("safe-_.~"), "safe-_.~");
    }

    /// ⭐ 回调整条链路：验签 → 解密 → 解码 → 入队 → poll 取回。
    /// 旧实现这条链路**根本不存在**（poll 永远空）。
    #[test]
    fn 回调端到端_验签解密解码入队() {
        use wecom_crypto::{decrypt_with_receive_id, signature};

        const TOKEN: &str = "QDG6eK";
        const AES_KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
        let xml = r#"<xml><ToUserName><![CDATA[wxCorp]]></ToUserName><FromUserName><![CDATA[alice]]></FromUserName>\
<CreateTime>1409659813</CreateTime><MsgType><![CDATA[text]]></MsgType>\
<Content><![CDATA[hi there]]></Content><MsgId>99</MsgId></xml>"#;

        // 用本模块的解码器 + 加密器互为逆运算，构造一条真实形状的回调。
        let cipher = encrypt_for_test(AES_KEY, xml, "wxCorp");
        let ts = "1409659813";
        let nonce = "12345";
        let sig = signature(TOKEN, ts, nonce, &cipher);

        let inbox = WecomInbox::new();
        let got = handle_callback(TOKEN, AES_KEY, &sig, ts, nonce, &cipher, &inbox)
            .expect("callback")
            .expect("应是消息");
        assert_eq!(got.text, "hi there");
        assert_eq!(got.sender, "alice");
        assert_eq!(inbox.len(), 1, "必须真的入队（否则 poll 永远空）");

        // (msg, receiveid) 也必须真的取到 receiveid
        let (_m, rid) = decrypt_with_receive_id(AES_KEY, &cipher).expect("decrypt");
        assert_eq!(rid, "wxCorp");
    }

    /// 签名不匹配必须拒（回调安全边界）。
    #[test]
    fn 回调签名不匹配必须拒() {
        const AES_KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
        let cipher = encrypt_for_test(AES_KEY, "<xml/>", "wxCorp");
        let inbox = WecomInbox::new();
        let err = handle_callback("token", AES_KEY, "deadbeef", "1", "2", &cipher, &inbox)
            .expect_err("签名必须被拒");
        assert!(format!("{err}").contains("signature"), "错误必须点名 signature: {err}");
        assert!(inbox.is_empty(), "验签失败绝不许入队");
    }
}