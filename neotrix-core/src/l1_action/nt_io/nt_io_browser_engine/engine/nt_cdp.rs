//! nt_cdp — Chrome headless 与 CDP 协议后端：渲染 / 真操控 / 页面管理.
//! 从 `nt_io_browser_engine/engine.rs` 纯搬移, 行为零变更.

use std::sync::Arc;
use std::time::Duration;

#[cfg(feature = "stealth-net")]
use chromiumoxide::{Browser, BrowserConfig as CdpConfig, Page};
#[cfg(feature = "stealth-net")]
use chromiumoxide::cdp::browser_protocol::network::{
    EnableParams as NetEnableParams, EventLoadingFailed,
};
#[cfg(feature = "stealth-net")]
use chromiumoxide::cdp::js_protocol::runtime::{ConsoleApiCalledType, EventConsoleApiCalled};
#[cfg(feature = "stealth-net")]
use futures::StreamExt;

use super::BrowserEngine;
use super::super::error::BrowserError;
use super::super::fetch::{parse_page, render_snapshot_text};
use super::super::js::{js_select_option, js_set_checked, pick_form};
use super::super::types::{
    BrowserAction, BrowserResult, PageSnapshot, ScrollDirection, VerifyBlock, verify_for,
};

/// P3：选择器未命中的迷惑错误映射 —— chromiumoxide 的 `find_element` 在
/// `DOM.querySelector` 未命中时拿到 nodeId=0，随后 `Element::new` 发
/// `DOM.describeNode` ⇒ Chrome 原样报 `Error -32000: Could not find node with
/// given id`。该文案对调用方毫无指向性 ⇒ 统一映射为明确的「selector not found」。
#[cfg(feature = "stealth-net")]
fn map_find_element_err(op: &str, selector: &str, e: impl std::fmt::Display) -> BrowserError {
    let msg = e.to_string();
    if msg.contains("Could not find node") {
        return BrowserError::ActionFailed(format!(
            "cdp {op} '{selector}': selector not found（DOM.querySelector 未命中；若节点由 js/异步渲染生成，先等待或改用 text body 确认页面）"
        ));
    }
    BrowserError::ActionFailed(format!("cdp {op} '{selector}': {msg}"))
}

/// CDP 启动基础参数（单测 `web_rtc_leak_guards_present` 钉住关键项，防静默移除）。
#[cfg(feature = "stealth-net")]
const CDP_LAUNCH_ARGS: &[&str] = &[
    "--disable-dev-shm-usage",
    "--disable-blink-features=AutomationControlled",
    "--no-first-run",
    "--disable-background-networking",
    "--disable-sync",
    "--mute-audio",
    "--disable-component-update",
    "--disable-client-side-phishing-detection",
    // 2026-09-22：mock 钥匙串，CDP 浏览器永不弹系统密码框
    "--use-mock-keychain",
    // 2026-10-19（审计 §4 候选落地）：WebRTC 泄露防护 —— 代理下防真实 IP 经
    // WebRTC 泄露。⛔ 不取 `--disable-webrtc`：整体杀 WebRTC 会让
    // 「RTCPeerConnection 缺席」本身成为可检测面。只移植 `_StealthBrowser`
    // 清单中的泄露防护项；其结构体不复活（判定与依据见 stealth_browser.rs 头注）。
    "--enforce-webrtc-ip-permission-check",
    "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
];

// ============================================================================
// P1：CDP 事件计数（console 错误 / 失败请求）
// ============================================================================

/// CDP 会话事件计数（事件泵异步写；原子递增，读取无需锁）
#[cfg(feature = "stealth-net")]
#[derive(Debug, Default)]
pub(crate) struct CdpCounters {
    pub(crate) console_errors: std::sync::atomic::AtomicU64,
    pub(crate) failed_requests: std::sync::atomic::AtomicU64,
}

/// console API 调用是否计为「错误」（P1 判据纯函数，单测锚点）
#[cfg(feature = "stealth-net")]
pub(crate) fn is_console_error(kind: &ConsoleApiCalledType) -> bool {
    matches!(kind, ConsoleApiCalledType::Error)
}

/// 网络加载失败是否计为「失败请求」（取消不算：导航切换会连带取消在途请求）
#[cfg(feature = "stealth-net")]
pub(crate) fn is_net_failure(canceled: Option<bool>) -> bool {
    !matches!(canceled, Some(true))
}

#[cfg(all(test, feature = "stealth-net"))]
mod p3_error_mapping {
    use super::*;

    #[test]
    fn selector_not_found_is_actionable() {
        let err = map_find_element_err(
            "click",
            "#missing",
            "Error -32000: Could not find node with given id",
        );
        let msg = err.to_string();
        assert!(msg.contains("selector not found"), "msg={msg}");
        assert!(msg.contains("#missing"), "msg={msg}");
    }

    #[test]
    fn other_errors_pass_through() {
        let err = map_find_element_err("text", "#x", "some other failure");
        assert!(err.to_string().contains("some other failure"));
    }
}

#[cfg(all(test, feature = "stealth-net"))]
mod p1_event_predicates {
    use super::*;

    #[test]
    fn console_error_only_counts_error_kind() {
        assert!(is_console_error(&ConsoleApiCalledType::Error));
        assert!(!is_console_error(&ConsoleApiCalledType::Log));
        assert!(!is_console_error(&ConsoleApiCalledType::Warning));
        assert!(!is_console_error(&ConsoleApiCalledType::Info));
    }

    #[test]
    fn net_failure_ignores_canceled_loads() {
        assert!(is_net_failure(None));
        assert!(is_net_failure(Some(false)));
        assert!(!is_net_failure(Some(true)));
    }
}

// ============================================================================
// 后端：Chrome headless（真渲染，无 profile）
// ============================================================================

pub(crate) fn chrome_path() -> String {
    if cfg!(target_os = "macos") {
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".to_string()
    } else if cfg!(target_os = "windows") {
        "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe".to_string()
    } else {
        "google-chrome".to_string()
    }
}

/// headless 渲染（禁用 --user-data-dir：见模块头 R-P38 注释）
pub(crate) fn chrome_render(
    url: &str,
    budget_ms: u64,
    screenshot_path: Option<&std::path::Path>,
    width: u32,
    height: u32,
) -> Result<String, BrowserError> {
    let mut cmd = std::process::Command::new(chrome_path());
    cmd.arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--no-sandbox")
        .arg("--disable-dev-shm-usage")
        .arg("--disable-blink-features=AutomationControlled")
        .arg("--no-first-run")
        .arg("--disable-background-networking")
        .arg("--disable-sync")
        .arg("--mute-audio")
        .arg("--disable-features=ChromeWhatsNewUI")
        .arg("--disable-component-update")
        .arg("--disable-client-side-phishing-detection")
        // 2026-09-22：mock 钥匙串，headless 永不弹系统密码框（见模块头）
        .arg("--use-mock-keychain")
        .arg("--timeout=30000")
        .arg(format!("--virtual-time-budget={budget_ms}"))
        .arg("--dump-dom");
    if let Some(path) = screenshot_path {
        cmd.arg(format!("--screenshot={}", path.display()));
        cmd.arg(format!("--window-size={width},{height}"));
    }
    cmd.arg(url)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| BrowserError::BackendUnavailable(format!("chrome spawn: {e}")))?;
    let deadline =
        std::time::Instant::now() + Duration::from_millis(budget_ms + 3000);
    loop {
        match child
            .try_wait()
            .map_err(|e| BrowserError::ActionFailed(format!("chrome wait: {e}")))?
        {
            Some(status) => {
                let mut stdout = String::new();
                use std::io::Read;
                let _ = child
                    .stdout
                    .take()
                    .and_then(|mut o| o.read_to_string(&mut stdout).ok());
                if !status.success() {
                    return Err(BrowserError::ActionFailed(format!(
                        "chrome exit {}",
                        status.code().unwrap_or(-1)
                    )));
                }
                if stdout.len() < 80 {
                    return Err(BrowserError::ActionFailed("empty page".to_string()));
                }
                return Ok(stdout);
            }
            None => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(BrowserError::Timeout);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

/// headless 打印 PDF（禁用 --user-data-dir：同 R-P38 注释）
pub(crate) fn chrome_render_pdf(url: &str, dest: &std::path::Path, budget_ms: u64) -> Result<(), BrowserError> {
    let mut child = std::process::Command::new(chrome_path())
        .arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--no-sandbox")
        .arg("--disable-dev-shm-usage")
        .arg("--no-first-run")
        .arg("--mute-audio")
        // 2026-09-22：mock 钥匙串，headless 永不弹系统密码框（见模块头）
        .arg("--use-mock-keychain")
        .arg("--no-pdf-header-footer")
        .arg(format!("--print-to-pdf={}", dest.display()))
        .arg(format!("--virtual-time-budget={budget_ms}"))
        .arg("--timeout=30000")
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| BrowserError::BackendUnavailable(format!("chrome spawn: {e}")))?;
    let deadline =
        std::time::Instant::now() + Duration::from_millis(budget_ms + 3000);
    loop {
        match child
            .try_wait()
            .map_err(|e| BrowserError::ActionFailed(format!("chrome wait: {e}")))?
        {
            Some(status) => {
                if !status.success() {
                    return Err(BrowserError::ActionFailed(format!(
                        "chrome exit {}",
                        status.code().unwrap_or(-1)
                    )));
                }
                if !dest.exists() {
                    return Err(BrowserError::ActionFailed(
                        "pdf not produced".to_string(),
                    ));
                }
                return Ok(());
            }
            None => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(BrowserError::Timeout);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

impl BrowserEngine {
    // -- Chrome 后端 ------------------------------------------------------------

    pub(crate) async fn dispatch_chrome(
        &self,
        session_id: &str,
        action: &BrowserAction,
    ) -> Result<BrowserResult, BrowserError> {
        match action {
            BrowserAction::Navigate { url } => {
                self.polite_wait(url).await?;
                let budget = self.config.timeout_ms.min(20_000);
                let url_owned = url.clone();
                let joined = tokio::task::spawn_blocking(move || {
                    chrome_render(&url_owned, budget, None, 1280, 720)
                })
                .await
                .map_err(|e| BrowserError::ActionFailed(format!("render task: {e}")))?;
                let html = joined?;
                let (title, text, links, forms, raw_html) = parse_page(url, &html)?;
                let snap = PageSnapshot {
                    url: url.clone(),
                    title: title.clone(),
                    text,
                    links,
                    forms,
                    raw_html,
                    http_status: None,
                };
                let out = render_snapshot_text(&snap);
                self.commit_snapshot(session_id, snap, true).await?;
                self.record_fetch(url).await;
                Ok(BrowserResult::ok(out, url.clone(), title, 0))
            }
            BrowserAction::Screenshot => {
                let (url, title) = self.session_url_title(session_id).await?;
                let path = std::env::temp_dir().join(format!(
                    "nt_browser_{}.png",
                    uuid::Uuid::new_v4()
                ));
                let target = if url == "about:blank" {
                    "about:blank".to_string()
                } else {
                    url.clone()
                };
                let budget = self.config.timeout_ms.min(20_000);
                let (w, h) = (self.config.viewport_width, self.config.viewport_height);
                let dest = path.clone();
                let joined = tokio::task::spawn_blocking(move || {
                    chrome_render(&target, budget, Some(&dest), w, h)
                })
                .await
                .map_err(|e| BrowserError::ActionFailed(format!("screenshot task: {e}")))?;
                joined?;
                Ok(BrowserResult::ok(
                    format!("screenshot: {}", path.display()),
                    url,
                    title,
                    0,
                ))
            }
            // 渲染页的链接/表单沿用 HTTP 语义回放（Cookie 不互通，见模块头）
            BrowserAction::Click { .. } => {
                self.dispatch_http(session_id, action).await.map(|mut r| {
                    r.output = format!("[chrome-rendered] {}", r.output);
                    r
                })
            }
            BrowserAction::GetContent => {
                self.dispatch_http(session_id, action).await
            }
            BrowserAction::Type { selector, text } => {
                self.record_fill(session_id, selector.clone(), text.clone())
                    .await
            }
            BrowserAction::FillField { selector, value } => {
                self.record_fill(session_id, selector.clone(), value.clone())
                    .await
            }
            BrowserAction::SelectOption { .. }
            | BrowserAction::Check { .. }
            | BrowserAction::Uncheck { .. }
            | BrowserAction::Press { .. }
            | BrowserAction::GetText { .. } => {
                self.dispatch_http(session_id, action).await.map(|mut r| {
                    r.output = format!("[chrome-rendered] {}", r.output);
                    r
                })
            }
            BrowserAction::PrintPdf => {
                let (url, title) = self.session_url_title(session_id).await?;
                if url == "about:blank" {
                    return Err(BrowserError::ActionFailed(
                        "no page loaded; Navigate first".to_string(),
                    ));
                }
                let path = std::env::temp_dir().join(format!(
                    "nt_browser_{}.pdf",
                    uuid::Uuid::new_v4()
                ));
                let url_owned = url.clone();
                let dest = path.clone();
                let budget = self.config.timeout_ms.min(20_000);
                tokio::task::spawn_blocking(move || {
                    chrome_render_pdf(&url_owned, &dest, budget)
                })
                .await
                .map_err(|e| BrowserError::ActionFailed(format!("pdf task: {e}")))?
                ?;
                Ok(BrowserResult::ok(
                    format!("pdf: {}", path.display()),
                    url,
                    title,
                    0,
                ))
            }
            BrowserAction::SubmitForm { selector } => {
                self.http_submit_form(session_id, selector.clone()).await
            }
            BrowserAction::ExecuteJs { .. } => Err(BrowserError::ActionFailed(
                "ExecuteJs 需要 CDP 通道（在途）；dump-dom 管道不支持".to_string(),
            )),
            other => self.dispatch_http(session_id, other).await,
        }
    }

    // -- CDP 后端（真操控，需 stealth-net 特性） -------------------------------

    /// CDP 分发（包装层）：执行后把会话事件计数注入 verify（P1）
    #[cfg(feature = "stealth-net")]
    pub(crate) async fn dispatch_cdp(
        &self,
        session_id: &str,
        action: &BrowserAction,
    ) -> Result<BrowserResult, BrowserError> {
        let result = self.dispatch_cdp_inner(session_id, action).await?;
        Ok(self.attach_cdp_counts(session_id, action, result).await)
    }

    /// 把会话级事件计数注入 verify；快照度量有则保留，无则回读会话最近快照
    #[cfg(feature = "stealth-net")]
    async fn attach_cdp_counts(
        &self,
        session_id: &str,
        action: &BrowserAction,
        mut result: BrowserResult,
    ) -> BrowserResult {
        let Some(c) = self.cdp_counters.read().await.get(session_id).cloned() else {
            return result;
        };
        let console_errors = Some(c.console_errors.load(std::sync::atomic::Ordering::Relaxed));
        let failed_requests = Some(c.failed_requests.load(std::sync::atomic::Ordering::Relaxed));
        if let Some(v) = result.verify.as_mut() {
            v.console_errors = console_errors;
            v.failed_requests = failed_requests;
            return result;
        }
        // 无快照臂（click/type/js/…）：度量回读会话最近一次已提交快照（同页时有效）
        let metrics = {
            let sessions = self.sessions.read().await;
            sessions
                .get(session_id)
                .and_then(|s| s.snapshot.as_ref())
                .map(|s| (s.text.chars().count(), s.links.len(), s.forms.len()))
        };
        let (text_len, links, forms) = metrics.unwrap_or((0, 0, 0));
        result.verify = Some(VerifyBlock {
            url_changed: match action {
                BrowserAction::Navigate { url } => result.current_url != *url,
                _ => false,
            },
            final_url: result.current_url.clone(),
            http_status: None,
            text_len,
            links,
            forms,
            console_errors,
            failed_requests,
        });
        result
    }

    /// CDP 分发实体
    #[cfg(feature = "stealth-net")]
    async fn dispatch_cdp_inner(
        &self,
        session_id: &str,
        action: &BrowserAction,
    ) -> Result<BrowserResult, BrowserError> {
        match action {
            BrowserAction::Navigate { url } => self.cdp_navigate(session_id, url).await,
            BrowserAction::GetContent => {
                let page = self.cdp_page(session_id).await?;
                let html = page
                    .content()
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp content: {e}")))?;
                let url = page.url().await.ok().flatten().unwrap_or_default();
                let base = if url.is_empty() {
                    self.session_url(session_id).await?
                } else {
                    url
                };
                let (title, text, links, forms, raw_html) = parse_page(&base, &html)?;
                let snap = PageSnapshot {
                    url: base.clone(),
                    title: title.clone(),
                    text,
                    links,
                    forms,
                    raw_html,
            http_status: None,
                };
                let out = render_snapshot_text(&snap);
                let verify = verify_for(&base, &snap);
                self.commit_snapshot(session_id, snap, true).await?;
                self.record_fetch(&base).await;
                Ok(BrowserResult::ok_verified(out, base, title, 0, verify))
            }
            BrowserAction::Click { selector } => {
                let page = self.cdp_page(session_id).await?;
                let el = page
                    .find_element(selector.clone())
                    .await
                    .map_err(|e| map_find_element_err("click", selector, e))?;
                el.click()
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp click: {e}")))?;
                tokio::time::sleep(Duration::from_millis(800)).await;
                return Box::pin(self.dispatch_cdp(session_id, &BrowserAction::GetContent)).await;
            }
            BrowserAction::Type { selector, text } => {
                let page = self.cdp_page(session_id).await?;
                let el = page
                    .find_element(selector.clone())
                    .await
                    .map_err(|e| map_find_element_err("type", selector, e))?;
                el.click()
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp focus: {e}")))?;
                el.type_str(text.clone())
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp type: {e}")))?;
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(
                    format!("typed into '{selector}'"),
                    url,
                    title,
                    0,
                ))
            }
            BrowserAction::FillField { selector, value } => {
                return Box::pin(self
                    .dispatch_cdp(
                        session_id,
                        &BrowserAction::Type {
                            selector: selector.clone(),
                            text: value.clone(),
                        },
                    ))
                    .await;
            }
            BrowserAction::SubmitForm { selector } => {
                let (_, snap_opt) = self.session_snapshot(session_id).await?;
                let snap = snap_opt.ok_or_else(|| {
                    BrowserError::ActionFailed(
                        "no page loaded; Navigate first".to_string(),
                    )
                })?;
                // 用快照表单序号定位 document.forms[idx] 真提交
                let idx = match selector.as_deref() {
                    None => 0,
                    Some(s) if s.starts_with('#') => {
                        s.strip_prefix('#').unwrap_or("").parse().map_err(|_| {
                            BrowserError::ActionFailed(format!("bad form selector '{s}'"))
                        })?
                    }
                    Some(_) => 0,
                };
                if pick_form(&snap, Some(&format!("#{idx}"))).is_err() {
                    return Err(BrowserError::ActionFailed(format!("no form #{idx}")));
                }
                let page = self.cdp_page(session_id).await?;
                page.evaluate(format!(
                    "(()=>{{const f=document.forms[{idx}];if(!f)return 'no-form';f.submit();return 'ok';}})()"
                ))
                .await
                .map_err(|e| BrowserError::ActionFailed(format!("cdp submit: {e}")))?;
                tokio::time::sleep(Duration::from_millis(800)).await;
                return Box::pin(self.dispatch_cdp(session_id, &BrowserAction::GetContent)).await;
            }
            BrowserAction::SelectOption { selector, values } => {
                let page = self.cdp_page(session_id).await?;
                let out = page
                    .evaluate(js_select_option(selector, values))
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp select: {e}")))?;
                let text = out
                    .value()
                    .and_then(|v| serde_json::to_string(v).ok())
                    .unwrap_or_else(|| "undefined".to_string());
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(text, url, title, 0))
            }
            BrowserAction::Check { selector } => {
                let page = self.cdp_page(session_id).await?;
                page.evaluate(js_set_checked(selector, true))
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp check: {e}")))?;
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(
                    format!("checked '{selector}'"),
                    url,
                    title,
                    0,
                ))
            }
            BrowserAction::Uncheck { selector } => {
                let page = self.cdp_page(session_id).await?;
                page.evaluate(js_set_checked(selector, false))
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp uncheck: {e}")))?;
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(
                    format!("unchecked '{selector}'"),
                    url,
                    title,
                    0,
                ))
            }
            BrowserAction::Press { selector, key } => {
                let page = self.cdp_page(session_id).await?;
                let el = page
                    .find_element(selector.clone())
                    .await
                    .map_err(|e| map_find_element_err("press", selector, e))?;
                el.press_key(key.clone())
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp press: {e}")))?;
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(
                    format!("pressed '{key}' on '{selector}'"),
                    url,
                    title,
                    0,
                ))
            }
            BrowserAction::GetText { selector } => {
                let page = self.cdp_page(session_id).await?;
                let el = page
                    .find_element(selector.clone())
                    .await
                    .map_err(|e| map_find_element_err("text", selector, e))?;
                let text = el
                    .inner_text()
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp text: {e}")))?
                    .unwrap_or_default();
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(text, url, title, 0))
            }
            BrowserAction::PrintPdf => {
                let page = self.cdp_page(session_id).await?;
                let path = std::env::temp_dir().join(format!(
                    "nt_browser_{}.pdf",
                    uuid::Uuid::new_v4()
                ));
                page.save_pdf(Default::default(), &path)
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp pdf: {e}")))?;
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(
                    format!("pdf: {}", path.display()),
                    url,
                    title,
                    0,
                ))
            }
            BrowserAction::ExecuteJs { script } => {
                let page = self.cdp_page(session_id).await?;
                let result = page
                    .evaluate(script.clone())
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp eval: {e}")))?;
                let out = result
                    .value()
                    .and_then(|v| serde_json::to_string(v).ok())
                    .unwrap_or_else(|| "undefined".to_string());
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(out, url, title, 0))
            }
            BrowserAction::Screenshot => {
                let page = self.cdp_page(session_id).await?;
                let path = std::env::temp_dir().join(format!(
                    "nt_browser_{}.png",
                    uuid::Uuid::new_v4()
                ));
                page.save_screenshot(
                    chromiumoxide::page::ScreenshotParams::builder()
                        .full_page(true)
                        .build(),
                    &path,
                )
                .await
                .map_err(|e| BrowserError::ActionFailed(format!("cdp shot: {e}")))?;
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(
                    format!("screenshot: {}", path.display()),
                    url,
                    title,
                    0,
                ))
            }
            BrowserAction::Scroll { direction, amount } => {
                let (dx, dy) = match direction {
                    ScrollDirection::Up => (0, -(amount.unwrap_or(300.0) as i64)),
                    ScrollDirection::Down => (0, amount.unwrap_or(300.0) as i64),
                    ScrollDirection::Left => (-(amount.unwrap_or(300.0) as i64), 0),
                    ScrollDirection::Right => (amount.unwrap_or(300.0) as i64, 0),
                };
                let page = self.cdp_page(session_id).await?;
                page.evaluate(format!("window.scrollBy({dx},{dy})"))
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp scroll: {e}")))?;
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(
                    format!("scrolled {direction:?}"),
                    url,
                    title,
                    0,
                ))
            }
            BrowserAction::Sleep { ms } => {
                // 同 http 臂：单动作上限约 65s，钳 60s，超长请链多个 Sleep。
                let wait = (*ms).min(60_000);
                tokio::time::sleep(Duration::from_millis(wait)).await;
                let (url, title) = self.session_url_title(session_id).await?;
                Ok(BrowserResult::ok(format!("slept {wait}ms"), url, title, 0))
            }
            BrowserAction::WaitForElement {
                selector,
                timeout_ms,
            } => {
                let page = self.cdp_page(session_id).await?;
                let deadline = std::time::Instant::now()
                    + Duration::from_millis((*timeout_ms).min(120_000));
                loop {
                    if page
                        .find_element(selector.clone())
                        .await
                        .is_ok()
                    {
                        let (url, title) = self.session_url_title(session_id).await?;
                        return Ok(BrowserResult::ok(
                            format!("element '{selector}' present"),
                            url,
                            title,
                            0,
                        ));
                    }
                    if std::time::Instant::now() >= deadline {
                        let (url, title) = self.session_url_title(session_id).await?;
                        return Ok(BrowserResult::fail(
                            format!("wait timed out: '{selector}'"),
                            url,
                            title,
                            *timeout_ms,
                        ));
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
            BrowserAction::Reload => {
                let page = self.cdp_page(session_id).await?;
                page.reload()
                    .await
                    .map_err(|e| BrowserError::ActionFailed(format!("cdp reload: {e}")))?;
                return Box::pin(self.dispatch_cdp(session_id, &BrowserAction::GetContent)).await;
            }
            BrowserAction::GoBack => {
                return self.cdp_history(session_id, "back").await;
            }
            BrowserAction::GoForward => {
                return self.cdp_history(session_id, "forward").await;
            }
            BrowserAction::NewTab { .. }
            | BrowserAction::SwitchTab { .. }
            | BrowserAction::CloseTab => {
                Err(BrowserError::ActionFailed(
                    "tab ops 由引擎层预拦截，不应到达 CDP 分发".to_string(),
                ))
            }
            // 状态与传输由引擎层预拦截，不应到达后端分发
            BrowserAction::SaveState { .. }
            | BrowserAction::LoadState { .. }
            | BrowserAction::Download { .. }
            | BrowserAction::Upload { .. } => Err(BrowserError::ActionFailed(
                "unreachable: handled by engine dispatch".to_string(),
            )),
        }
    }

    #[cfg(not(feature = "stealth-net"))]
    pub(crate) async fn dispatch_cdp(
        &self,
        _session_id: &str,
        _action: &BrowserAction,
    ) -> Result<BrowserResult, BrowserError> {
        Err(BrowserError::BackendUnavailable(
            "Cdp 后端需要 stealth-net 特性".to_string(),
        ))
    }

    /// CDP 导航（含 Cookie 回灌到自研 jar）
    #[cfg(feature = "stealth-net")]
    pub(crate) async fn cdp_navigate(
        &self,
        session_id: &str,
        url: &str,
    ) -> Result<BrowserResult, BrowserError> {
        self.polite_wait(url).await?;
        let page = self.cdp_page(session_id).await?;
        page.goto(url.to_string())
            .await
            .map_err(|e| BrowserError::NavigationFailed(format!("cdp goto {url}: {e}")))?;
        let html = page
            .content()
            .await
            .map_err(|e| BrowserError::ActionFailed(format!("cdp content: {e}")))?;
        let current = page.url().await.ok().flatten().unwrap_or_default();
        let base = if current.is_empty() {
            url.to_string()
        } else {
            current
        };
        // Cookie 双向同步：CDP → 自研 jar
        if let Ok(cookies) = page.get_cookies().await {
            let packed: Vec<String> = cookies
                .iter()
                .map(|c| {
                    format!(
                        "{}\u{1f}{}={}",
                        c.domain.trim_start_matches('.'),
                        c.name,
                        c.value
                    )
                })
                .collect();
            self.apply_cookies(session_id, packed).await;
        }
        let (title, text, links, forms, raw_html) = parse_page(&base, &html)?;
        let snap = PageSnapshot {
            url: base.clone(),
            title: title.clone(),
            text,
            links,
            forms,
            raw_html,
            http_status: None,
        };
        let out = render_snapshot_text(&snap);
        let verify = verify_for(url, &snap);
        self.commit_snapshot(session_id, snap, true).await?;
        self.record_fetch(&base).await;
        Ok(BrowserResult::ok_verified(out, base, title, 0, verify))
    }

    #[cfg(feature = "stealth-net")]
    pub(crate) async fn cdp_history(
        &self,
        session_id: &str,
        dir: &str,
    ) -> Result<BrowserResult, BrowserError> {
        let page = self.cdp_page(session_id).await?;
        page.evaluate(format!("history.{dir}()"))
            .await
            .map_err(|e| BrowserError::ActionFailed(format!("cdp history: {e}")))?;
        tokio::time::sleep(Duration::from_millis(800)).await;
        return Box::pin(self.dispatch_cdp(session_id, &BrowserAction::GetContent)).await;
    }

    /// CDP 浏览器单例（懒启动 + handler 泵 + 会话 UA 注入 stealth）
    #[cfg(feature = "stealth-net")]
    pub(crate) async fn cdp_browser(&self) -> Result<Arc<Browser>, BrowserError> {
        {
            let guard = self.cdp_browser.lock().await;
            if let Some(browser) = guard.as_ref() {
                return Ok(browser.clone());
            }
        }
        // B 方案：附着用户活体 Chrome（对方以 --remote-debugging-port 启动，登录态完整保持）。
        // NT_BROWSE_CDP_URL=http://127.0.0.1:9333（http 形自动取 /json/version 换 ws）。
        // profile 副本带不过钥匙串登录态，launch 路线只做未登录页；要登录态必须走本分支。
        if let Some(endpoint) = std::env::var("NT_BROWSE_CDP_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
        {
            let endpoint = endpoint.trim().to_string();
            let (browser, mut handler) = Browser::connect(endpoint.clone()).await.map_err(|e| {
                BrowserError::BackendUnavailable(format!("cdp connect {endpoint}: {e}"))
            })?;
            tokio::spawn(async move {
                while let Some(event) = handler.next().await {
                    if let Err(e) = event {
                        log::warn!("[nt_browser] cdp handler: {e:?}");
                    }
                }
            });
            let browser = Arc::new(browser);
            *self.cdp_browser.lock().await = Some(browser.clone());
            log::info!("[nt_browser] cdp attached to {endpoint}");
            return Ok(browser);
        }
        let mut builder = CdpConfig::builder()
            .chrome_executable(chrome_path())
            .no_sandbox()
            .window_size(self.config.viewport_width, self.config.viewport_height)
            .request_timeout(self.op_timeout())
            .launch_timeout(Duration::from_secs(60))
            .disable_default_args();
        for arg in CDP_LAUNCH_ARGS {
            builder = builder.arg(*arg);
        }
        if let Some(proxy) = self.config.proxy.as_deref() {
            let proxy = proxy.trim();
            if !proxy.is_empty() {
                builder = builder.arg(format!("--proxy-server={proxy}"));
            }
        }
        // profile 复用：继承已登录会话（须先退出占用的 Chrome，见字段注释）
        if let Some(profile) = self.config.profile_dir.as_deref() {
            let profile = profile.trim();
            if !profile.is_empty() {
                builder = builder.user_data_dir(profile);
            }
        }
        let cfg = builder
            .build()
            .map_err(|e| BrowserError::BackendUnavailable(format!("cdp config: {e}")))?;
        let (browser, mut handler) = Browser::launch(cfg)
            .await
            .map_err(|e| BrowserError::BackendUnavailable(format!("cdp launch: {e}")))?;
        tokio::spawn(async move {
            while let Some(event) = handler.next().await {
                if let Err(e) = event {
                    log::warn!("[nt_browser] cdp handler: {e:?}");
                }
            }
        });
        let browser = Arc::new(browser);
        *self.cdp_browser.lock().await = Some(browser.clone());
        Ok(browser)
    }

    /// 会话当前 tab 的真实页（懒创建：按 tab index 建页 + stealth + 会话 UA）。
    /// 多标签（P4）：每 tab 一真页，下标与 `BrowserSession.tabs` / `current_tab` 对齐。
    #[cfg(feature = "stealth-net")]
    pub(crate) async fn cdp_page(&self, session_id: &str) -> Result<Page, BrowserError> {
        let active = {
            let sessions = self.sessions.read().await;
            sessions
                .get(session_id)
                .ok_or_else(|| BrowserError::SessionNotFound(session_id.to_string()))?
                .current_tab
        };
        self.cdp_ensure_page(session_id, active).await?;
        let pages = self.cdp_pages.read().await;
        pages
            .get(session_id)
            .and_then(|v| v.get(active))
            .cloned()
            .ok_or_else(|| BrowserError::ActionFailed(format!("cdp page missing: tab {active}")))
    }

    /// 保证会话页表长到 `index`（缺哪个 tab 的真页就补哪个；不变量 len == tabs.len()）。
    /// 同会话多页共享同一份事件计数（`cdp_counters` 按会话号聚合 ⇒ [verify] 回执跨 tab）。
    #[cfg(feature = "stealth-net")]
    pub(crate) async fn cdp_ensure_page(
        &self,
        session_id: &str,
        index: usize,
    ) -> Result<(), BrowserError> {
        {
            let pages = self.cdp_pages.read().await;
            if pages.get(session_id).is_some_and(|v| v.len() > index) {
                return Ok(());
            }
        }
        let ua = self
            .sessions
            .read()
            .await
            .get(session_id)
            .map(|s| s.user_agent.clone())
            .unwrap_or_default();
        let browser = self.cdp_browser().await?;
        let mut pages = self.cdp_pages.write().await;
        let v = pages.entry(session_id.to_string()).or_default();
        while v.len() <= index {
            let page = browser
                .new_page("about:blank")
                .await
                .map_err(|e| BrowserError::ActionFailed(format!("cdp new_page: {e}")))?;
            page.enable_stealth_mode_with_agent(&ua)
                .await
                .map_err(|e| BrowserError::ActionFailed(format!("cdp stealth: {e}")))?;
            // P1：开 Runtime/Network 域并挂事件泵（console 错误 / 失败请求 → 会话计数）。
            // 泵随页面存活；承载其任务的 runtime 必须长命（见 crystal serve browser_runtime）。
            self.attach_cdp_events(session_id, &page).await?;
            v.push(page);
        }
        Ok(())
    }

    /// 真关会话某 tab 的页（多标签 CloseTab 调用；best-effort，关不掉不挡流程）。
    #[cfg(feature = "stealth-net")]
    pub(crate) async fn cdp_drop_page(&self, session_id: &str, index: usize) {
        let removed = {
            let mut pages = self.cdp_pages.write().await;
            match pages.get_mut(session_id) {
                Some(v) if v.len() > index => Some(v.remove(index)),
                _ => None,
            }
        };
        if let Some(page) = removed {
            let _ = page.close().await;
        }
    }

    /// 取/建会话的 CDP 事件计数（Arc 共享给事件泵与回执读取）
    #[cfg(feature = "stealth-net")]
    async fn cdp_counters_for(&self, session_id: &str) -> Arc<CdpCounters> {
        let mut map = self.cdp_counters.write().await;
        map.entry(session_id.to_string())
            .or_insert_with(|| Arc::new(CdpCounters::default()))
            .clone()
    }

    /// P1：开 Runtime/Network 域并挂事件泵（console 错误 / 失败请求 → 会话计数）
    #[cfg(feature = "stealth-net")]
    async fn attach_cdp_events(&self, session_id: &str, page: &Page) -> Result<(), BrowserError> {
        page.enable_runtime()
            .await
            .map_err(|e| BrowserError::ActionFailed(format!("cdp runtime enable: {e}")))?;
        page.execute(NetEnableParams::default())
            .await
            .map_err(|e| BrowserError::ActionFailed(format!("cdp network enable: {e}")))?;
        let counters = self.cdp_counters_for(session_id).await;
        let mut console = page
            .event_listener::<EventConsoleApiCalled>()
            .await
            .map_err(|e| BrowserError::ActionFailed(format!("cdp console listener: {e}")))?;
        let mut failed = page
            .event_listener::<EventLoadingFailed>()
            .await
            .map_err(|e| BrowserError::ActionFailed(format!("cdp net listener: {e}")))?;
        let c1 = counters.clone();
        tokio::spawn(async move {
            while let Some(ev) = console.next().await {
                if is_console_error(&ev.r#type) {
                    c1.console_errors
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        });
        tokio::spawn(async move {
            while let Some(ev) = failed.next().await {
                if is_net_failure(ev.canceled) {
                    counters
                        .failed_requests
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        });
        Ok(())
    }

    /// 关闭 CDP 浏览器单例（会话级页面一并丢弃）
    #[cfg(feature = "stealth-net")]
    pub async fn shutdown_cdp(&self) {
        self.cdp_pages.write().await.clear();
        *self.cdp_browser.lock().await = None;
    }
}

#[cfg(all(test, feature = "stealth-net"))]
mod launch_args_tests {
    use super::CDP_LAUNCH_ARGS;

    /// WebRTC 泄露防护（移植判据项）必须在列：移除任一 ⇒ 红。
    /// 依据：BROWSER-CHAIN-AUDIT-2026-10-19 §4 候选 —— 不复活 `_StealthBrowser`
    /// 结构体（原样复活零收益，见其头注），只移植泄露防护增量到活 Cdp 后端。
    #[test]
    fn web_rtc_leak_guards_present() {
        let has = |flag: &str| CDP_LAUNCH_ARGS.contains(&flag);
        assert!(
            has("--force-webrtc-ip-handling-policy=disable_non_proxied_udp"),
            "缺 force-webrtc-ip-handling-policy ⇒ WebRTC 可绕过代理泄露真实 IP"
        );
        assert!(
            has("--enforce-webrtc-ip-permission-check"),
            "缺 enforce-webrtc-ip-permission-check ⇒ WebRTC 权限检查不强制"
        );
    }
}
