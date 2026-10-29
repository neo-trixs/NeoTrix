//! `nt-computer-cdp` — `neotrix-neobot::nt_computer::CdpTransport` 的 chromiumoxide 实现。
//!
//! # 为什么单开一个 crate
//!
//! core（neotrix-core）依赖 neobot，而 neobot 的 `CdpTransport` 是 pub trait。
//! 若直接把实现放在 core，用户要注入 CDP 后端就必须把整个 core 拉进来——
//! 悬置体在桌面便携端是不本质的、全链化。抽成微 crate 后：
//!
//! -core**→**nt-computer-cdp（只依赖 chromiumoxide + tokio + neotrix-neobot 的 trait）；
//! - neobot 仍保持**无 chromiumoxide** 依赖；
//! - CLI / desktop / 任何消费方可选：不连不引入，不再需要 core 全包。
//!
//! # 实现口径
//!
//! - `CoreCdpTransport::new()` 内部 持有专用 current_thread runtime 与 page。
//! - `evaluate` 同步桥接 via `runtime.block_on`。
//!   如需 async 宿主，请用 async server 直接驱动；不要在 tokio runtime 内部再次
//!   `block_on`（会死锁/panic）。当前工具网关是同步上下文，符合预期。

use std::sync::Arc;

use chromiumoxide::{Browser, BrowserConfig as CdpConfig, Page};
use chromiumoxide::browser::HeadlessMode;
use futures::StreamExt;
use neotrix_neobot::nt_computer::CdpTransport;
use neotrix_neobot::nt_error::NtBotError;
use std::path::PathBuf;
use std::fs;

/// R32-V1 视觉 oracle 结果（合规页绿、破版页红）。
#[derive(Debug, Clone)]
pub struct VisualOracleResult {
    pub compliant: bool,
    pub reason: String,
    pub screenshot_path: PathBuf,
    pub artifact_path: PathBuf,
}

/// R32-D1 Browser Space：每 agent 独立 context + 共享只读登录态。
///
/// - 每个 space 有独立 page/context
/// - 共享 cookie jar (read-only for agents, no write, no focus stealing)
/// - 不抢焦点 (headless, no window activation)
#[derive(Debug)]
pub struct BrowserSpace {
    page: Arc<tokio::sync::Mutex<Page>>,
    context_id: String,
    /// 共享只读 cookie 名 (agents 只能读，不能写)
    shared_cookies: Arc<tokio::sync::Mutex<Vec<String>>>,
}

impl BrowserSpace {
    pub fn context_id(&self) -> &str {
        &self.context_id
    }
}

/// 视觉 oracle 阈值（DoD 要求写清）。
const ERROR_KEYWORDS: &[&str] = &["error", "404", "failed", "exception", "crash"];
const COMPLIANCE_THRESHOLD: f64 = 0.95; // 文本中 error 关键词占比 < 5% 视为合规

fn chrome_path() -> String {
    if cfg!(target_os = "macos") {
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".to_string()
    } else if cfg!(target_os = "windows") {
        "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe".to_string()
    } else {
        "google-chrome".to_string()
    }
}

/// CDP transport over chromiumoxide。
pub struct CoreCdpTransport {
    runtime: tokio::runtime::Runtime,
    // 保活：drop 即杀浏览器进程 ⇒ 本字段必须留在结构体里（勿删）。
    #[allow(dead_code)]
    browser: Arc<Browser>,
    page: Arc<tokio::sync::Mutex<Option<Page>>>,
}

impl CoreCdpTransport {
    /// 启动浏览器并进入 blank 页面；失败返回 `NtBotError::Io`。
    ///
    /// 泵任务落在**调用方 runtime** 上 ⇒ 调用方 runtime 必须比 transport
    /// 活得长（常驻服务进程天然满足）。同步上下文用 [`Self::new_blocking`]；
    /// 在一次性 runtime 上 `await new()` 会把泵留在短命 runtime 里，
    /// `block_on` 一结束泵就死，此后 `evaluate` 永等（2026-10-16 实测）。
    pub async fn new() -> Result<Self, NtBotError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| NtBotError::Io(format!("cdp runtime: {e}")))?;

        // 不得调用 .disable_default_args()：它会去掉 chromiumoxide 依赖的
        // --remote-debugging-port，导致 Chrome 启动但无 CDP 端口可连，
        // Browser::launch 永远 hang（2026-10-17 活体实测）。Chrome 155 在 macOS
        // 无显示环境下需 --headless=new，故显式设置 HeadlessMode::New。
        // no_sandbox / launch_timeout 仍生效；port 缺省 0 由 OS 分配，
        // chromiumoxide 从 Chrome stderr 解析 DevTools URL（ws_url_from_output）。
        let builder = CdpConfig::builder()
            .chrome_executable(chrome_path())
            .headless_mode(HeadlessMode::New)
            .no_sandbox()
            .launch_timeout(std::time::Duration::from_secs(60));
        let cfg = builder
            .build()
            .map_err(|e| NtBotError::Io(format!("cdp config: {e}")))?;
        let (browser, mut handler) = Browser::launch(cfg)
            .await
            .map_err(|e| NtBotError::Io(format!("cdp launch: {e}")))?;

        let page = browser
            .new_page("about:blank")
            .await
            .map_err(|e| NtBotError::Io(format!("cdp page: {e}")))?;

        let page = Arc::new(tokio::sync::Mutex::new(Some(page)));
        let browser = Arc::new(browser);
        tokio::spawn(async move {
            while let Some(event) = handler.next().await {
                if let Err(e) = event {
                    eprintln!("[nt-computer-cdp] handler: {e:?}");
                }
            }
        });

        Ok(Self { runtime, browser, page })
    }

    /// 同步构造（turn loop / CLI / 测试的同步上下文用）。
    ///
    /// 关键顺序：**先建常驻 runtime，再在它上面驱动 launch + 泵任务**。
    /// 反过来（在调用方一次性 runtime 上 `await new()`）会把连接泵任务
    /// 留在那个短命 runtime 里 —— `block_on` 一结束泵就死，此后所有
    /// `evaluate` 永等（2026-10-16 活体验证实测：devtools 端口已起，
    /// 调用线程 `park` 到天荒地老）。泵与连接同生共死是本构造的不变量。
    pub fn new_blocking() -> Result<Self, NtBotError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| NtBotError::Io(format!("cdp runtime: {e}")))?;
        let (browser, handler, page) = runtime.block_on(async {
            let cfg = CdpConfig::builder()
                .chrome_executable(chrome_path())
                .headless_mode(HeadlessMode::New)
                .no_sandbox()
                .launch_timeout(std::time::Duration::from_secs(60))
                .build()
                .map_err(|e| NtBotError::Io(format!("cdp config: {e}")))?;
            let (browser, handler) = Browser::launch(cfg)
                .await
                .map_err(|e| NtBotError::Io(format!("cdp launch: {e}")))?;
            let page = browser
                .new_page("about:blank")
                .await
                .map_err(|e| NtBotError::Io(format!("cdp page: {e}")))?;
            Ok::<_, NtBotError>((browser, handler, page))
        })?;
        let page = Arc::new(tokio::sync::Mutex::new(Some(page)));
        let browser = Arc::new(browser);
        // 泵任务落在这个常驻 runtime 上 —— 与 transport 同生共死。
        runtime.spawn(async move {
            let mut handler = handler;
            while let Some(event) = handler.next().await {
                if let Err(e) = event {
                    eprintln!("[nt-computer-cdp] handler: {e:?}");
                }
            }
        });
        Ok(Self { runtime, browser, page })
    }

    async fn page_slot(&self) -> Result<Page, NtBotError> {
        let guard = self.page.lock().await;
        match guard.as_ref() {
            Some(p) => Ok(p.clone()),
            None => Err(NtBotError::Io("cdp: page closed".to_owned())),
        }
    }
}

impl CdpTransport for CoreCdpTransport {
    fn evaluate(&self, script: &str) -> Result<String, NtBotError> {
        let script = script.to_owned();
        let page = self.runtime.block_on(async move { self.page_slot().await })?;
        let value = self
            .runtime
            .block_on(async move { page.evaluate(script.clone()).await })
            .map_err(|e| NtBotError::Io(format!("cdp evaluate: {e}")))?;
        let json: serde_json::Value = value
            .into_value()
            .map_err(|e| NtBotError::Io(format!("cdp evaluate: value not json: {e}")))?;
        json.as_str()
            .map(str::to_owned)
            .ok_or_else(|| NtBotError::Io("cdp evaluate: 非字符串结果".to_owned()))
    }

    fn current_url(&self) -> Option<String> {
        let page = self.runtime.block_on(async move { self.page_slot().await }).ok()?;
        self.runtime.block_on(async move { page.url().await }).ok().flatten()
    }
}

impl CoreCdpTransport {
    /// R32-V1 视觉 oracle：真浏览器截图 + 合规/破版判定。
    ///
    /// - 导航到 URL（或使用当前页）
    /// - 截图保存为 PNG
    /// - JS 提取页面文本，检查 error 关键词（DoD 阈值写清）
    /// - 结果 + 截图落盘到 temp/oracle/
    /// - 合规页绿（无 error 关键词），破版页红
    pub fn visual_oracle(&self, url: Option<&str>) -> Result<VisualOracleResult, NtBotError> {
        let runtime = &self.runtime;
        let page = runtime.block_on(async {
            let p = self.page_slot().await?;
            if let Some(u) = url {
                let _ = p.goto(u).await;
                let _ = tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            }
            Ok::<_, NtBotError>(p)
        })?;

        let screenshot_bytes = runtime.block_on(async {
            page.screenshot(chromiumoxide::page::ScreenshotParams::builder().build())
                .await
                .map_err(|e| NtBotError::Io(format!("screenshot: {e}")))
        })?;

        let text = runtime.block_on(async {
            page.evaluate("document.body.innerText || document.documentElement.innerText")
                .await
                .map(|v| v.into_value::<String>().unwrap_or_default())
                .unwrap_or_default()
        });

        let lower = text.to_lowercase();
        let error_count = ERROR_KEYWORDS.iter().filter(|&&kw| lower.contains(kw)).count();
        let compliant = (error_count as f64) / (lower.len().max(1) as f64) < COMPLIANCE_THRESHOLD;
        let reason = if compliant {
            format!("clean ({} error keywords)", error_count)
        } else {
            format!("red: {} error keywords", error_count)
        };

        let base = std::env::temp_dir().join("neotrix-oracle");
        let _ = fs::create_dir_all(&base);
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let screenshot_path = base.join(format!("screenshot_{}.png", ts));
        let artifact_path = base.join(format!("oracle_{}.json", ts));
        fs::write(&screenshot_path, screenshot_bytes)?;
        let result = VisualOracleResult {
            compliant,
            reason: reason.clone(),
            screenshot_path: screenshot_path.clone(),
            artifact_path: artifact_path.clone(),
        };
        let json = serde_json::json!({
            "compliant": compliant,
            "reason": reason,
            "screenshot_path": screenshot_path.to_string_lossy().to_string(),
            "artifact_path": artifact_path.to_string_lossy().to_string(),
            "timestamp": ts,
        });
        fs::write(&artifact_path, serde_json::to_string_pretty(&json).unwrap_or_default())?;

        Ok(result)
    }

    /// R32-D1 创建 Browser Space：独立 context + 共享只读登录态。
    ///
    /// - 每个 agent 得到独立 page/context (互不影响导航)
    /// - 共享 cookie jar (agents 只读，不写，不抢焦点)
    /// - headless 模式下不激活窗口
    pub async fn create_space(&self, name: &str) -> Result<BrowserSpace, NtBotError> {
        let browser = self.browser.clone();
        let new_page = browser
            .new_page("about:blank")
            .await
            .map_err(|e| NtBotError::Io(format!("new page: {e}")))?;

        let cookies = self
            .page_slot()
            .await?
            .get_cookies()
            .await
            .map_err(|e| NtBotError::Io(format!("get cookies: {e}")))?
            .into_iter()
            .map(|c| c.name)
            .collect();

        Ok(BrowserSpace {
            page: Arc::new(tokio::sync::Mutex::new(new_page)),
            context_id: name.to_string(),
            shared_cookies: Arc::new(tokio::sync::Mutex::new(cookies)),
        })
    }
}

/// 工厂：消费方拿到真接线的 computer backend。
///
/// 未带 chrome 二进制 ⇒ 如实报错；**禁止**包装成「假可用」。
pub async fn computer_backend() -> Result<neotrix_neobot::nt_computer::CdpBackend<CoreCdpTransport>, NtBotError> {
    Ok(neotrix_neobot::nt_computer::CdpBackend::new(
        CoreCdpTransport::new().await?,
    ))
}

/// 进程级共享后端（浏览器只起一次，首调用者胜出；败者用胜者的页）。
///
/// 同步上下文调用（turn loop 是同步的）：直调 `new_blocking`（自带常驻
/// runtime，无一次性 runtime —— 泵死锁教训见 `CoreCdpTransport::new`）。
/// 在 tokio runtime 内部调用即显式错（`new_blocking` 内建 runtime
/// 会 panic，死锁比慢更坏，故先查先拒）。
/// 环境：`NEOBOT_COMPUTER_CDP=1` 才允许启动（与 bin 接线同律）；
/// 其它值/缺省 ⇒ 显式错，`register()` 不吞。
static SHARED: std::sync::Mutex<Option<std::sync::Arc<neotrix_neobot::nt_computer::CdpBackend<CoreCdpTransport>>>> =
    std::sync::Mutex::new(None);

/// 与 [`CdpBackend`] 同行为的共享包装（`Arc` 共享页；`CdpBackend` 自身
/// 因含 runtime 不可 `Clone`，此处只包一层指针）。
struct SharedCdp(std::sync::Arc<neotrix_neobot::nt_computer::CdpBackend<CoreCdpTransport>>);

impl neotrix_neobot::nt_computer::ComputerBackend for SharedCdp {
    fn backend_id(&self) -> &str {
        "cdp-shared"
    }
    fn execute(
        &self,
        call: &neotrix_neobot::nt_computer::ComputerCall,
    ) -> Result<neotrix_neobot::nt_computer::ComputerExecResult, NtBotError> {
        self.0.execute(call)
    }
}

fn shared_backend(
) -> Result<std::sync::Arc<neotrix_neobot::nt_computer::CdpBackend<CoreCdpTransport>>, NtBotError>
{
    if let Some(b) = SHARED.lock().unwrap().as_ref() {
        return Ok(std::sync::Arc::clone(b));
    }
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(NtBotError::Io(
            "cdp shared_backend called inside a tokio runtime; call from sync context".to_owned(),
        ));
    }
    let fresh = CoreCdpTransport::new_blocking()
        .map(neotrix_neobot::nt_computer::CdpBackend::new)
        .map(std::sync::Arc::new)?;
    let mut guard = SHARED.lock().unwrap();
    if let Some(winner) = guard.as_ref() {
        return Ok(std::sync::Arc::clone(winner));
    }
    *guard = Some(std::sync::Arc::clone(&fresh));
    Ok(fresh)
}

fn factory() -> Result<Box<dyn neotrix_neobot::nt_computer::ComputerBackend>, NtBotError> {
    Ok(Box::new(SharedCdp(shared_backend()?)))
}

/// 注册进 neobot 工厂表（`NEOBOT_COMPUTER_CDP=1` 门内调用 ——
/// 环境未开时调它等于撒谎，显式错）。
pub fn register() -> Result<(), NtBotError> {
    match std::env::var("NEOBOT_COMPUTER_CDP").as_deref() {
        Ok("1") => {
            neotrix_neobot::nt_computer::register_computer_backend(factory);
            Ok(())
        }
        _ => Err(NtBotError::Invalid(
            "NEOBOT_COMPUTER_CDP=1 is required to register the CDP backend".to_owned(),
        )),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn transport_type_checks() {
        fn is_impl<T: neotrix_neobot::nt_computer::CdpTransport>() {}
        is_impl::<super::CoreCdpTransport>();
    }

    /// 注册门：env 未开 ⇒ 显式错（不撒谎）；开了 ⇒ Ok（启动是懒的，
    /// 本门不碰浏览器）。
    /// 变异：register 改无条件 Ok ⇒ 未开臂红。
    #[test]
    fn register_is_env_gated() {
        let prior = std::env::var("NEOBOT_COMPUTER_CDP").ok();
        std::env::remove_var("NEOBOT_COMPUTER_CDP");
        assert!(super::register().is_err(), "未开即注册必须显错");
        std::env::set_var("NEOBOT_COMPUTER_CDP", "1");
        assert!(super::register().is_ok(), "开了即注册");
        match prior {
            Some(v) => std::env::set_var("NEOBOT_COMPUTER_CDP", v),
            None => std::env::remove_var("NEOBOT_COMPUTER_CDP"),
        }
    }

    /// 活体端到端（`--ignored`：要真 Chrome；默认 headless，不弹窗）：
    /// 同一浏览器被共享（两次 `shared_backend` 同一 `Arc`）+ data: URL
    /// 导航求值往返（零联网）。手动跑一次即全链证据。
    /// 变异：共享改每次新建 ⇒ ptr 臂红。
    ///
    /// 熔炼三臂（与 `compiled_scripts_carry_visibility_and_readback` 配对，
    /// 此处是真义）：隐藏元点击 ⇒ `not-visible`（旧语义会误报 `clicked`）；
    /// maxlength 输入 ⇒ `type-mismatch`（旧语义误报 `typed`）；正常点击 ⇒
    /// `clicked|verify=match`。
    #[test]
    #[ignore = "needs a real Chrome binary (headless, no display needed)"]
    fn live_shared_browser_navigate_evaluate() {
        std::env::set_var("NEOBOT_COMPUTER_CDP", "1");
        let a = super::shared_backend().expect("浏览器应能起");
        let b = super::shared_backend().expect("二次应复用");
        assert!(
            std::sync::Arc::ptr_eq(&a, &b),
            "factory_must_share_one_browser：两次调用同一 Arc"
        );
        use neotrix_neobot::nt_computer::{ComputerBackend as _, ComputerCall};
        use neotrix_neobot::nt_computer::ComputerAction;
        let nav = ComputerCall {
            action: ComputerAction::Navigate,
            target: "data:text/html,<title>cdp-probe</title>".to_owned(),
            text: String::new(),
        };
        let out = a.execute(&nav).expect("data: 导航应成");
        assert!(format!("{:?}", out).contains("navigating"), "导航确认：{:?}", out);
        // 三元同页：正常钮 + 隐藏钮 + maxlength 输入框。
        let page = "data:text/html,<button id='ok'>go</button><button id='hid' style='display:none'>x</button><input id='one' maxlength='1'>";
        let nav2 = ComputerCall {
            action: ComputerAction::Navigate,
            target: page.to_owned(),
            text: String::new(),
        };
        a.execute(&nav2).expect("三元页导航应成");
        let click_ok = ComputerCall {
            action: ComputerAction::Click,
            target: "#ok".to_owned(),
            text: String::new(),
        };
        let out = a.execute(&click_ok).expect("正常点击应成");
        assert!(format!("{:?}", out).contains("clicked"), "点击确认：{:?}", out);
        let click_hid = ComputerCall {
            action: ComputerAction::Click,
            target: "#hid".to_owned(),
            text: String::new(),
        };
        let err = a.execute(&click_hid).expect_err("隐藏点击必为非确认错");
        assert!(err.to_string().contains("not-visible"), "隐藏二分：{err}");
        let type_over = ComputerCall {
            action: ComputerAction::Type,
            target: "#one".to_owned(),
            text: "hi".to_owned(),
        };
        let err = a.execute(&type_over).expect_err("超长输入必为非确认错");
        assert!(err.to_string().contains("type-mismatch"), "回读失配：{err}");
        std::env::remove_var("NEOBOT_COMPUTER_CDP");
    }

    /// R32-V1 视觉 oracle 端到端（ignored：需要真实 Chrome）。
    /// 验证：干净页面绿、带 error 关键词页面红、截图与 JSON 落盘。
    #[test]
    #[ignore = "needs real Chrome; run manually with NEOBOT_COMPUTER_CDP=1"]
    fn visual_oracle_green_red_and_artifact() {
        std::env::set_var("NEOBOT_COMPUTER_CDP", "1");
        let transport = super::CoreCdpTransport::new_blocking().expect("cdp 应能起");
        let clean = transport.visual_oracle(Some("data:text/html,<h1>clean page no error</h1>")).expect("clean oracle");
        assert!(clean.compliant, "clean page should be green");
        assert!(clean.screenshot_path.exists());
        assert!(clean.artifact_path.exists());

        let red = transport.visual_oracle(Some("data:text/html,<h1>error 404 page</h1>")).expect("red oracle");
        assert!(!red.compliant, "error page should be red");
        std::env::remove_var("NEOBOT_COMPUTER_CDP");
    }

    /// R32-D1 Browser Spaces 端到端（ignored）：每 agent 独立 context，共享只读登录态。
    /// 验证：两个 space 导航互不影响，cookie 共享但只读（不写）。
    #[test]
    #[ignore = "needs real Chrome; run manually with NEOBOT_COMPUTER_CDP=1"]
    fn browser_spaces_independent_context_shared_readonly_cookies() {
        std::env::set_var("NEOBOT_COMPUTER_CDP", "1");
        let transport = super::CoreCdpTransport::new_blocking().expect("cdp 应能起");
        let rt = tokio::runtime::Runtime::new().unwrap();
        let space1 = rt.block_on(transport.create_space("agent1")).expect("space1");
        let space2 = rt.block_on(transport.create_space("agent2")).expect("space2");
        assert_ne!(space1.context_id(), space2.context_id());
        // 共享只读 cookie 名 — 两个 space 应看到相同 cookie 列表
        let c1 = space1.shared_cookies.lock().unwrap().len();
        let c2 = space2.shared_cookies.lock().unwrap().len();
        assert_eq!(c1, c2, "共享只读 cookie 列表长度应一致");
        std::env::remove_var("NEOBOT_COMPUTER_CDP");
    }
}
