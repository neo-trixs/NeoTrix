//! nt_web_tools — 浏览器工具的 blocking 外壳（crystal serve 与 MCP server 共用单一源）。
//!
//! 背景（批 XII）：crystal serve（`bin/nt_crystal_serve.rs`）与 `neotrix` 主 bin 的
//! MCP server（`entry/nt_mcp_server.rs`）是两个独立 bin crate，无法互调函数 ⇒ 工具
//! 语义若各写一份必然漂移（§19 `consciousness_view`「同源」模式的浏览器版）。本模块
//! 收纳两处共用的 blocking 外壳：
//! - `WebActHost` + `web_act_blocking`：CDP 真机操控；引擎+会话常驻（**会话续存**——
//!   连续 op 共享同一页面；`action:"reset"` 丢弃重建；连接死亡/会话失效自动重建）。
//! - `web_fetch_text_blocking`：Http 后端正文抓取（匿名、不携带身份 —— 凭据边界与
//!   `entry/browse.rs` 头注释一致：browse 可带身份，fetch 只发匿名请求）。
//!
//! runtime 纪律（2026-10-19 实证，勿动）：CDP 连接任务必须挂在**进程级常驻 runtime**
//! 上。逐 op 新建 runtime 会在 block_on 结束时被 drop、连带杀死连接任务，表现为每 op
//! 静默重拉 Chrome + 全新空白页（「会话续存」名存实亡）——见 `browser_runtime`。

use std::sync::{Arc, Mutex};

use super::nt_io_browser_engine::{BackendKind, BrowserAction, BrowserConfig, BrowserEngine};

/// 浏览器 op 专用 runtime（进程级单例；多线程：block_on 可被并发 blocking
/// 线程安全调用，CDP 任务挂 worker 线程活到进程退出）。
fn browser_runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RT: std::sync::OnceLock<Result<tokio::runtime::Runtime, String>> =
        std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("nt-web-act")
            .enable_all()
            .build()
            .map_err(|e| format!("browser runtime: {e}"))
    })
    .as_ref()
    .map_err(|e| e.clone())
}

/// CDP 引擎构造（Cdp 后端，配置默认）。
fn new_cdp_engine() -> BrowserEngine {
    BrowserEngine::new(BrowserConfig {
        backend: BackendKind::Cdp,
        ..Default::default()
    })
}

/// CDP 持有槽：引擎 + 常驻会话 id（会话续存的最小状态）。
struct CdpHold {
    engine: BrowserEngine,
    session_id: String,
}

/// web_act 宿主：CDP 引擎+常驻会话槽（Clone 廉价；跨请求/跨工具共享同一单例）。
#[derive(Clone, Default)]
pub struct WebActHost {
    hold: Arc<Mutex<Option<CdpHold>>>,
}

/// 真机操控（blocking 外壳）：headless Chrome CDP，**会话续存**语义
/// （引擎+会话常驻：首个 op 懒建，后续 op 复用同一页面 ⇒ navigate → js →
/// click → type → text 的 op 序列可编排）。
/// action: navigate（需 url）| click | type | text | shot | js（脚本放 text）
/// | newtab（可选 url：真开新标签页并落 URL）| switchtab（下标放 text）
/// | closetab（真关当前标签页）
/// + reset（丢弃引擎+会话，下一 op 重新拉起）；缺省 text。
pub fn web_act_blocking(
    host: &WebActHost,
    url: &str,
    action: &str,
    selector: &str,
    text: &str,
) -> Result<String, String> {
    let target = url.trim().to_owned();
    if !(target.is_empty() || target.starts_with("http://") || target.starts_with("https://")) {
        return Err(format!("web_act refused (scheme): {target}"));
    }
    let action_name = action.trim().to_lowercase();
    let selector = selector.to_owned();
    let text = text.to_owned();
    let hold_slot = host.hold.clone();
    // 浏览器 op 专用 runtime（进程级常驻）：CDP 连接任务必须活在长命 runtime 上；
    // 逐 op 新建 runtime 会随 block_on 结束被 drop、连带杀死连接任务
    //（2026-10-19 实测：表现为每 op 静默重拉 Chrome + 新页，"续存"名存实亡）。
    let runtime = browser_runtime()?;
    // ⛔ `clippy::await_holding_lock`（**单点**豁免，附理由，非整片遮盖）：
    // 这里的 `hold_slot` 锁**故意**跨 await 持有 —— 目的是把「引擎+会话」的取出与
    // CDP 调用**串成一次 op**（2026-10-19 实测：跨 op 断锁会让会话续存失效、
    // 每 op 静默重拉 Chrome）。风险面已逐条核过：
    //   ① 锁是 **op 级**的：每个 op 在自己的调用线程上 `block_on`，持锁者必是另一个
    //      调用线程 ⇒ 不存在「同一线程持锁又重入」的自死锁；
    //   ② 被 await 的路径（CDP 会话/引擎）不重入本锁；
    //   ③ future 非 Send（MutexGuard !Send）⇒ 不会被 spawn 到 runtime worker 上
    //      跨线程迁移，运行时不会在 worker 间搬它。
    // ⇒ 保留 std::sync::Mutex 语义（换成 tokio Mutex 会改「一次 op 一把锁」的边界）。
    #[allow(clippy::await_holding_lock)]
    runtime.block_on(async move {
        // 最多两轮：首轮失败若像连接断了（receiver gone/send failed/closed），
        // 重置引擎（下轮重拉 Chrome）再试一次；仍失败如实返回。
        let mut last_error: String;
        for _ in 0..2 {
            // 借用引擎执行（单次加锁，全程同一 blocking 线程；
            // guard 不跨 runtime 边界，不包闭包避免借用逃逸）。
            let attempt: Result<String, String> = async {
                let mut guard = hold_slot.lock().map_err(|e| format!("cdp lock: {e}"))?;
                // 显式重置：丢弃引擎+会话（下一 op 重新拉起）。与其它 op 同一加锁路径。
                if action_name == "reset" {
                    *guard = None;
                    return Ok("reset: engine+session dropped (next op relaunches)".to_owned());
                }
                // 会话续存：引擎+会话常驻（首个 op 懒建，后续 op 复用同一页面）。
                if guard.is_none() {
                    let engine = new_cdp_engine();
                    let session_id = engine
                        .create_session()
                        .await
                        .map_err(|e| format!("session: {e:?}"))?;
                    *guard = Some(CdpHold { engine, session_id });
                }
                let Some(hold) = guard.as_ref() else {
                    return Err("cdp engine missing".to_owned());
                };
                let engine = &hold.engine;
                let session = hold.session_id.clone();
                // tab 动作在新页上生效：url 属于新标签页（newtab），不做「当前页导航」预步
                let is_tab_action = matches!(
                    action_name.as_str(),
                    "newtab" | "switchtab" | "closetab"
                );
                if !is_tab_action && !target.is_empty() {
                    let nav = engine
                        .execute(&session, BrowserAction::Navigate { url: target.clone() })
                        .await
                        .map_err(|e| format!("navigate: {e:?}"))?;
                    if !nav.success {
                        return Err(nav.error.unwrap_or_else(|| "navigate failed".to_owned()));
                    }
                }
                let act = match action_name.as_str() {
                    "navigate" => {
                        if target.is_empty() {
                            return Err("navigate needs url".to_owned());
                        }
                        // 已在上面执行，直接取正文。
                        BrowserAction::GetContent
                    }
                    "newtab" => BrowserAction::NewTab {
                        url: if target.is_empty() {
                            None
                        } else {
                            Some(target.clone())
                        },
                    },
                    "switchtab" => {
                        let index: usize = text.trim().parse().map_err(|_| {
                            "switchtab needs tab index (put it in text)".to_owned()
                        })?;
                        BrowserAction::SwitchTab { index }
                    }
                    "closetab" => BrowserAction::CloseTab,
                    "click" => {
                        if selector.trim().is_empty() {
                            return Err("click needs selector".to_owned());
                        }
                        BrowserAction::Click { selector: selector.clone() }
                    }
                    "type" => {
                        if selector.trim().is_empty() {
                            return Err("type needs selector".to_owned());
                        }
                        BrowserAction::Type { selector: selector.clone(), text: text.clone() }
                    }
                    "shot" => BrowserAction::Screenshot,
                    "js" => {
                        if text.trim().is_empty() {
                            return Err("js needs script (put it in text)".to_owned());
                        }
                        BrowserAction::ExecuteJs { script: text.clone() }
                    }
                    _ => {
                        if !selector.trim().is_empty() {
                            BrowserAction::GetText { selector: selector.clone() }
                        } else {
                            BrowserAction::GetContent
                        }
                    }
                };
                let result = match engine.execute(&session, act).await {
                    Ok(r) => r,
                    // click 的特殊竞态：neotrix 的 Click 内置 post-click GetContent，
                    // 页面正在跳转时会报 Cannot find context——此时点击本身已生效，
                    // 转部分成功（指引用 text op 重读新页），不算失败。
                    Err(e)
                        if action_name.as_str() == "click"
                            && e.to_string().contains("Cannot find context") =>
                    {
                        return Ok(
                            "clicked (page navigating; re-read with a text op)".to_owned(),
                        );
                    }
                    Err(e) => return Err(format!("act: {e:?}")),
                };
                if !result.success {
                    return Err(result.error.unwrap_or_else(|| "act failed".to_owned()));
                }
                // P1 计数回执：CDP 会话有真实计数才追加（Http 会话为 None，不虚报）
                let mut out = result.output;
                if let Some(v) = result.verify.as_ref() {
                    if v.console_errors.is_some() || v.failed_requests.is_some() {
                        out.push_str(&format!(
                            "\n[verify] console_errors={} failed_requests={}",
                            v.console_errors
                                .map_or_else(|| "-".to_owned(), |n| n.to_string()),
                            v.failed_requests
                                .map_or_else(|| "-".to_owned(), |n| n.to_string()),
                        ));
                    }
                }
                Ok(out)
            }
            .await;
            match attempt {
                Ok(out) => return Ok(out),
                Err(e) => {
                    let dead = e.contains("receiver is gone")
                        || e.contains("send failed")
                        || e.contains("closed")
                        || e.contains("channel closed")
                        // 常驻会话失效（引擎重建/过期）：重置槽，下轮连带重建
                        || e.contains("SessionNotFound");
                    last_error = e;
                    if dead {
                        // 连接断了：先清掉占着 profile 锁的僵尸 Chrome（chromiumoxide-runner
                        // 专属 profile，不碰用户正常 Chrome），再重置引擎，下轮重拉。
                        // best-effort：杀不掉也不挡，下轮照样试。
                        let _killed: Result<std::process::Output, std::io::Error> =
                            std::process::Command::new("pkill")
                                .args(["-f", "chromiumoxide-runner"])
                                .output();
                        if let Ok(mut guard) = hold_slot.lock() {
                            *guard = None;
                        }
                        continue;
                    }
                    return Err(last_error);
                }
            }
        }
        Err("web_act: no attempt ran".to_owned())
    })
}

/// 网页正文抓取（同步外壳，供 spawn_blocking / stdio 循环调用；Http 后端，匿名）。
/// BrowserEngine 同上，非 Sync，走 blocking + 独立 runtime（Http 无持久 CDP 任务，
/// 不必挂常驻 runtime —— 与 web_act 的纪律差异是有意为之）。
/// scheme fail-closed：只允许 http/https（MCP 面与晶体面共用此守卫）。
pub fn web_fetch_text_blocking(url: &str) -> Result<String, String> {
    let target = url.trim().to_owned();
    if !(target.starts_with("http://") || target.starts_with("https://")) {
        return Err(format!("web_fetch refused (scheme): {target}"));
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("runtime: {e}"))?;
    runtime.block_on(async move {
        let engine = BrowserEngine::new(BrowserConfig {
            backend: BackendKind::Http,
            ..Default::default()
        });
        let session = engine
            .create_session()
            .await
            .map_err(|e| format!("session: {e:?}"))?;
        let navigate = tokio::time::timeout(
            std::time::Duration::from_secs(60),
            engine.execute(&session, BrowserAction::Navigate { url: target }),
        )
        .await
        .map_err(|_| "navigate timeout 60s".to_owned())?
        .map_err(|e| format!("navigate: {e:?}"))?;
        if !navigate.success {
            return Err(navigate
                .error
                .unwrap_or_else(|| "navigate failed".to_owned()));
        }
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(60),
            engine.execute(&session, BrowserAction::GetContent),
        )
        .await
        .map_err(|_| "content timeout 60s".to_owned())?
        .map_err(|e| format!("content: {e:?}"))?;
        if !result.success {
            return Err(result.error.unwrap_or_else(|| "fetch failed".to_owned()));
        }
        Ok(result.output)
    })
}

/// P2 抽取守卫单测：全部**离线确定性**（不碰网络、不拉 Chrome）。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_act_refuses_non_http_scheme() {
        let host = WebActHost::default();
        let err = web_act_blocking(&host, "ftp://example.com/x", "navigate", "", "")
            .expect_err("scheme 守卫必须拒绝");
        assert!(err.contains("refused (scheme)"), "err={err}");
    }

    #[test]
    fn web_act_reset_needs_no_chrome_and_is_idempotent() {
        let host = WebActHost::default();
        let out = web_act_blocking(&host, "", "reset", "", "").expect("reset 必成功");
        assert!(out.contains("reset: engine+session dropped"), "out={out}");
        let out2 = web_act_blocking(&host, "", "reset", "", "").expect("reset 幂等");
        assert!(out2.contains("reset: engine+session dropped"), "out2={out2}");
    }

    #[test]
    fn web_act_navigate_requires_url() {
        let host = WebActHost::default();
        let err = web_act_blocking(&host, "", "navigate", "", "").expect_err("缺 url 必拒");
        assert!(err.contains("navigate needs url"), "err={err}");
    }

    #[test]
    fn web_fetch_refuses_non_http_scheme() {
        let err = web_fetch_text_blocking("ftp://example.com/x").expect_err("scheme 守卫必须拒绝");
        assert!(err.contains("refused (scheme)"), "err={err}");
    }

    #[test]
    fn web_act_switchtab_needs_numeric_index() {
        let host = WebActHost::default();
        let err = web_act_blocking(&host, "", "switchtab", "", "").expect_err("缺下标必拒");
        assert!(err.contains("switchtab needs tab index"), "err={err}");
        let err2 = web_act_blocking(&host, "", "switchtab", "", "abc").expect_err("非数字必拒");
        assert!(err2.contains("switchtab needs tab index"), "err2={err2}");
    }

    #[test]
    fn web_act_closetab_last_tab_refused_offline() {
        // 新会话单 tab：引擎层拒绝（发生在真页钩子之前 ⇒ 不拉 Chrome、零网络）
        let host = WebActHost::default();
        let err = web_act_blocking(&host, "", "closetab", "", "").expect_err("最后 tab 禁关");
        assert!(err.contains("cannot close the last tab"), "err={err}");
    }
}
