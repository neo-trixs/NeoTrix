//! 持续伪装运行时 — 后台任务持续旋转「网络身份 + 系统终端身份」.
//!
//! 目标: 让 neotrix 对外（出站网络 + 出站终端命令）时刻处于随机身份,
//! 保证运行环境不确定性, 防止指纹追踪.
//!
//! 设计:
//! - `CamouflageRuntime` 持有 `StealthHttpClient` (网络) 和
//!   `TerminalCamouflage` (终端), 在后台 Tokio 任务中按各自
//!   Gaussian 间隔持续旋转.
//! - 网络旋转: HTTP 头/指纹/TLS/代理/时序 (经 StealthHttpClient +
//!   RotationCoordinator 六个域独立相位).
//! - 终端旋转: 环境变量/argv[0]/工作目录 (经 TerminalCamouflage).
//! - 两个身份池独立旋转、互不相位, 进一步增大不确定性.
//! - 纯 Rust, 无 unsafe, 无对外依赖.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rand::Rng;
use tokio::sync::RwLock;

use super::rotation_coordinator::{RotationCoordinator, RotationDomain};
use super::StealthHttpClient;
use super::nt_terminal::TerminalCamouflage;
use super::nt_anonymity_pool::{FusedIdentity, FusionPool};

// 网络身份参与轮转的域 (与 RotationCoordinator 一一对应)
const NETWORK_DOMAINS: &[RotationDomain] = &[
    RotationDomain::HttpHeaders,
    RotationDomain::TlsFingerprint,
    RotationDomain::ProxyChain,
    RotationDomain::SourceIp,
    RotationDomain::TorCircuit,
    RotationDomain::TimingPattern,
];

/// 持续伪装运行时.
///
/// 构造后调用 `spawn` 启动后台循环; 循环内按各域独立间隔持续
/// 旋转网络与终端身份. 调用方保留 `JoinHandle` 以便在 shutdown 时
/// 取消.
pub struct CamouflageRuntime {
    client: Arc<StealthHttpClient>,
    coordinator: Arc<RotationCoordinator>,
    terminal: Arc<RwLock<TerminalCamouflage>>,
    /// 四池融合池 (反代理池 × IP池 × 设备池 × 地理池).
    /// 每次网络轮转从融合池取一个 `FusedIdentity`, 保证跨维度一致.
    fusion: Arc<RwLock<FusionPool>>,
    /// 当前生效的融合身份.
    current_identity: Arc<RwLock<Option<FusedIdentity>>>,
    running: Arc<AtomicBool>,
}

impl CamouflageRuntime {
    /// 构造运行时.
    pub fn new(client: Arc<StealthHttpClient>, coordinator: Arc<RotationCoordinator>) -> Self {
        Self {
            client,
            coordinator,
            terminal: Arc::new(RwLock::new(TerminalCamouflage::new())),
            fusion: Arc::new(RwLock::new(FusionPool::new())),
            current_identity: Arc::new(RwLock::new(None)),
            running: Arc::new(AtomicBool::new(true)),
        }
    }

    /// 获取终端伪装句柄 (可供生产代码构造已伪装命令).
    pub fn terminal(&self) -> Arc<RwLock<TerminalCamouflage>> {
        Arc::clone(&self.terminal)
    }

    /// 获取融合池句柄 (可注入真实代理节点).
    pub fn fusion(&self) -> Arc<RwLock<FusionPool>> {
        Arc::clone(&self.fusion)
    }

    /// 获取当前生效的融合身份 (若尚未融合则为 None).
    pub async fn current_identity(&self) -> Option<FusedIdentity> {
        self.current_identity.read().await.clone()
    }

    /// 获取网络客户端句柄.
    pub fn client(&self) -> Arc<StealthHttpClient> {
        Arc::clone(&self.client)
    }

    /// 是否仍在运行.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    /// 立即执行一次完整融合轮转 (网络 + 终端), 供测试/手动触发.
    pub async fn rotate_once(&self) {
        self.rotate_fused().await;
        self.rotate_terminal().await;
    }

    /// 轮转网络身份: 依据当前 combo arm 重新生成指纹 + TLS, 清空客户端池.
    async fn rotate_network(&self) {
        let arm = self.client.current_combo_arm.read().await.clone();
        use super::system_fingerprint::{
            SystemFingerprintConfig, SystemFingerprintGenerator,
        };
        let config = SystemFingerprintConfig {
            platform: Some(arm.platform),
            h2_profile: Some(arm.h2_profile),
            ..Default::default()
        };
        let fp = SystemFingerprintGenerator::new().generate(&config);
        self.client.set_system_fingerprint(fp).await;
        self.client.force_clear_fingerprint().await;
    }

    /// 融合轮转: 从四池融合池取一个 `FusedIdentity`, 一次性切换
    /// 代理出口 / 源 IP / 设备指纹 / 地理语言 / 终端身份, 保证跨维度一致.
    ///
    /// 这是「反代理池 × IP池 × 设备池 × 地理池 叠加成匿名池」的落点:
    /// 单轴轮转会让 UA/语言/出口 IP 互相矛盾, 融合轮转保证同一时刻
    /// 对外呈现的是**同一个真实用户**的所有特征.
    pub async fn rotate_fused(&self) -> FusedIdentity {
        let identity = {
            let fusion = self.fusion.read().await;
            fusion.fuse_one()
        };

        // 设备指纹注入 HTTP 客户端
        let fp = identity.to_system_fingerprint();
        self.client.set_system_fingerprint(fp).await;

        // 地理语言头覆盖 (与设备指纹同源)
        let headers = identity.to_headers();
        let map: std::collections::HashMap<String, String> = headers.into_iter().collect();
        self.client.set_extra_headers(map).await;

        // 终端身份同步 (与同一 FusedIdentity 绑定)
        {
            let mut term = self.terminal.write().await;
            *term = identity.terminal.clone();
        }

        // 记录当前生效身份
        *self.current_identity.write().await = Some(identity.clone());

        identity
    }

    /// 轮转终端身份: 重新抽样环境变量/argv[0]/工作目录.
    async fn rotate_terminal(&self) {
        let mut term = self.terminal.write().await;
        term.rotate();
    }

    /// 启动后台持续轮转循环.
    ///
    /// 循环:
    /// 1. 从六个网络域中按加权随机选一个待轮转域.
    /// 2. 等待该域的下一次间隔 (Gaussian, 经 coordinator).
    /// 3. 融合轮转: 从四池融合池取一个 `FusedIdentity`, 一次性切换
    ///    代理出口/源 IP/设备指纹/地理语言/终端身份 (跨维度一致).
    /// 4. 标记该域已轮转, 进入下一轮.
    ///
    /// 返回 `JoinHandle<()>`; 调用方 `abort` 即可停止.
    pub async fn spawn(&self) -> tokio::task::JoinHandle<()> {
        let running = Arc::clone(&self.running);
        let client = Arc::clone(&self.client);
        let coordinator = Arc::clone(&self.coordinator);
        let terminal = Arc::clone(&self.terminal);
        let fusion = Arc::clone(&self.fusion);
        let current_identity = Arc::clone(&self.current_identity);

        tokio::spawn(async move {
            while running.load(Ordering::Relaxed) {
                // 按域随机选一个网络域.
                let domain = NETWORK_DOMAINS[rand::thread_rng().gen_range(0..NETWORK_DOMAINS.len())];

                // 等待该域下一次轮转间隔
                let interval_ms = coordinator.next_interval_ms(domain).await;
                let interval = Duration::from_millis(interval_ms);
                tokio::time::sleep(interval).await;

                if !running.load(Ordering::Relaxed) {
                    break;
                }

                // 融合轮转: 一次性从四池抽样, 切换代理/IP/设备/geo + 终端
                let identity = {
                    let fusion_ref = fusion.read().await;
                    fusion_ref.fuse_one()
                };

                // 设备指纹注入 HTTP 客户端
                let fp = identity.to_system_fingerprint();
                client.set_system_fingerprint(fp).await;

                // 地理语言头覆盖 (与设备指纹同源)
                let headers = identity.to_headers();
                let header_map: std::collections::HashMap<String, String> =
                    headers.into_iter().collect();
                client.set_extra_headers(header_map).await;

                // 终端身份同步 (与同一 FusedIdentity 绑定)
                {
                    let mut term = terminal.write().await;
                    *term = identity.terminal.clone();
                }

                // 记录当前生效的融合身份
                *current_identity.write().await = Some(identity);

                // 标记该域已轮转, coordinator 会重采样下一个间隔
                coordinator.mark_rotated(domain).await;

                // 短暂间隙, 避免紧凑循环
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
    }

    /// 停止运行时 (下次循环检查后退出).
    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

/// 为 `StealthHttpClient` 提供一站式启动持续伪装的入口.
///
/// 在客户端上注册 coordinator 并启动 `CamouflageRuntime` 后台任务.
/// 返回 `(runtime, join_handle)`; 调用方保留 `runtime` 以获取 terminal
/// 句柄构造伪装命令, 保留 `join_handle` 以便 shutdown 时 abort.
pub async fn start_continuous_camouflage(
    client: Arc<StealthHttpClient>,
    coordinator: Arc<RotationCoordinator>,
) -> (CamouflageRuntime, tokio::task::JoinHandle<()>) {
    // 将 coordinator 注册到客户端, 使 auto_rotate_fingerprint 生效
    client.set_coordinator(Arc::clone(&coordinator)).await;

    let runtime = CamouflageRuntime::new(client, coordinator);
    let handle = runtime.spawn().await;
    (runtime, handle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l3_embodiment::nt_shield::nt_shield_stealth_net::rotation_coordinator::RotationCoordinator;

    #[tokio::test]
    async fn test_runtime_rotate_once_network_and_terminal() {
        let client = Arc::new(StealthHttpClient::new());
        let coord = RotationCoordinator::new();
        let runtime = CamouflageRuntime::new(Arc::clone(&client), coord);

        // 记录旋转前终端身份
        let term_handle = runtime.terminal();
        let before = {
            let term = term_handle.read().await;
            term.process_name.clone()
        };
        runtime.rotate_once().await;
        let after = {
            let term = term_handle.read().await;
            term.process_name.clone()
        };
        // 终端身份应已旋转
        assert_ne!(before, after);
        assert!(runtime.is_running());
    }

    #[tokio::test]
    async fn test_runtime_rotate_terminal_changes_env_pool() {
        let client = Arc::new(StealthHttpClient::new());
        let coord = RotationCoordinator::new();
        let runtime = CamouflageRuntime::new(Arc::clone(&client), coord);

        let term_handle = runtime.terminal();
        let before = {
            let term = term_handle.read().await;
            term.home.clone()
        };
        rotate_terminal_for_test(&runtime).await;
        let after = {
            let term = term_handle.read().await;
            term.home.clone()
        };
        assert_ne!(before, after);
    }

    #[tokio::test]
    async fn test_start_continuous_camouflage_wires_coordinator() {
        let client = Arc::new(StealthHttpClient::new());
        let coord = RotationCoordinator::new();
        let (_runtime, _handle) = start_continuous_camouflage(Arc::clone(&client), coord).await;
        // coordinator 已注册到客户端
        let registered = client.coordinator.read().await.is_some();
        assert!(registered);
    }

    // 测试辅助：仅旋转终端 (避免公开 rotate_terminal)
    async fn rotate_terminal_for_test(this: &CamouflageRuntime) {
        let handle = this.terminal();
        let mut term = handle.write().await;
        term.rotate();
    }
}
