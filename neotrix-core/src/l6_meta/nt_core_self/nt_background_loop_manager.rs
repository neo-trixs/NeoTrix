//! # 意识后台循环管理器 (Background Loop Manager)
//!
//! 整合自 `l6_meta/evolution/nt_mind_background_loop_manager.rs`（系统 B）。
//! 管理自主进化循环、健康检查、知识同步、构建监控等后台循环的注册、调度与生命周期。

use serde::{Deserialize, Serialize};

/// 背景循环管理器
pub struct BackgroundLoopManager {
    loops: Vec<BackgroundLoop>,
    config: LoopConfig,
    stats: LoopStats,
}

/// 循环配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoopConfig {
    pub max_concurrent_loops: usize,
    pub default_interval: u64,
    pub enable_resource_limits: bool,
    pub max_memory_mb: u64,
    pub max_cpu_percent: f64,
    pub graceful_shutdown_timeout: u64,
}

impl Default for LoopConfig {
    fn default() -> Self {
        Self {
            max_concurrent_loops: 3,
            default_interval: 60,
            enable_resource_limits: true,
            max_memory_mb: 512,
            max_cpu_percent: 50.0,
            graceful_shutdown_timeout: 30,
        }
    }
}

/// 背景循环
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundLoop {
    pub loop_id: String,
    pub name: String,
    pub loop_type: LoopType,
    pub status: LoopStatus,
    pub interval: u64,
    pub last_run: Option<i64>,
    pub next_run: Option<i64>,
    pub resource_usage: ResourceUsage,
}

/// 循环类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoopType {
    Evolution,
    HealthCheck,
    KnowledgeSync,
    BuildMonitor,
    Custom,
}

/// 循环状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoopStatus {
    Running,
    Paused,
    Stopped,
    Error,
}

/// 资源使用
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceUsage {
    pub memory_mb: f64,
    pub cpu_percent: f64,
}

/// 循环统计
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoopStats {
    pub total_loops: u64,
    pub running_loops: u64,
    pub completed_runs: u64,
    pub failed_runs: u64,
}

impl BackgroundLoopManager {
    pub fn new() -> Self {
        Self {
            loops: Vec::new(),
            config: LoopConfig::default(),
            stats: LoopStats::default(),
        }
    }

    pub fn with_config(config: LoopConfig) -> Self {
        Self {
            loops: Vec::new(),
            config,
            stats: LoopStats::default(),
        }
    }

    /// 注册一个后台循环
    pub fn register_loop(&mut self, loop_: BackgroundLoop) -> bool {
        if self.loops.iter().any(|l| l.loop_id == loop_.loop_id) {
            return false; // 已存在
        }
        self.stats.total_loops += 1;
        self.loops.push(loop_);
        true
    }

    /// 移除一个后台循环
    pub fn remove_loop(&mut self, loop_id: &str) -> bool {
        if let Some(pos) = self.loops.iter().position(|l| l.loop_id == loop_id) {
            self.loops.remove(pos);
            self.stats.total_loops = self.stats.total_loops.saturating_sub(1);
            true
        } else {
            false
        }
    }

    /// 获取所有循环
    pub fn loops(&self) -> &[BackgroundLoop] {
        &self.loops
    }

    /// 获取统计
    pub fn stats(&self) -> &LoopStats {
        &self.stats
    }

    /// 获取配置
    pub fn config(&self) -> &LoopConfig {
        &self.config
    }

    /// 标记循环运行中
    pub fn set_running(&mut self, loop_id: &str) -> bool {
        if let Some(l) = self.loops.iter_mut().find(|l| l.loop_id == loop_id) {
            l.status = LoopStatus::Running;
            l.last_run = Some(crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts());
            self.stats.running_loops = self
                .loops
                .iter()
                .filter(|l| matches!(l.status, LoopStatus::Running))
                .count() as u64;
            true
        } else {
            false
        }
    }

    /// 标记循环完成
    pub fn mark_completed(&mut self, loop_id: &str, success: bool) -> bool {
        if let Some(l) = self.loops.iter_mut().find(|l| l.loop_id == loop_id) {
            l.status = if success {
                LoopStatus::Stopped
            } else {
                LoopStatus::Error
            };
            l.next_run = Some(
                crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts() + l.interval as i64,
            );
            if success {
                self.stats.completed_runs += 1;
            } else {
                self.stats.failed_runs += 1;
            }
            self.stats.running_loops = self
                .loops
                .iter()
                .filter(|l| matches!(l.status, LoopStatus::Running))
                .count() as u64;
            true
        } else {
            false
        }
    }

    /// 获取可并发运行的循环槽位
    pub fn available_slots(&self) -> usize {
        let running = self
            .loops
            .iter()
            .filter(|l| matches!(l.status, LoopStatus::Running))
            .count();
        self.config.max_concurrent_loops.saturating_sub(running)
    }
}

impl Default for BackgroundLoopManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts;

    #[test]
    fn test_register_and_remove_loop() {
        let mut mgr = BackgroundLoopManager::new();
        let loop_ = BackgroundLoop {
            loop_id: "loop-1".into(),
            name: "Evolution Loop".into(),
            loop_type: LoopType::Evolution,
            status: LoopStatus::Stopped,
            interval: 60,
            last_run: None,
            next_run: None,
            resource_usage: ResourceUsage {
                memory_mb: 100.0,
                cpu_percent: 10.0,
            },
        };
        assert!(mgr.register_loop(loop_));
        assert_eq!(mgr.loops().len(), 1);
        assert_eq!(mgr.stats().total_loops, 1);

        assert!(mgr.remove_loop("loop-1"));
        assert_eq!(mgr.loops().len(), 0);
        assert!(!mgr.remove_loop("loop-1")); // 再次移除应失败
    }

    #[test]
    fn test_set_running_and_complete() {
        let mut mgr = BackgroundLoopManager::new();
        let loop_ = BackgroundLoop {
            loop_id: "loop-1".into(),
            name: "Health Check".into(),
            loop_type: LoopType::HealthCheck,
            status: LoopStatus::Stopped,
            interval: 30,
            last_run: None,
            next_run: None,
            resource_usage: ResourceUsage {
                memory_mb: 50.0,
                cpu_percent: 5.0,
            },
        };
        mgr.register_loop(loop_);

        assert!(mgr.set_running("loop-1"));
        assert_eq!(mgr.stats().running_loops, 1);
        assert_eq!(mgr.available_slots(), mgr.config.max_concurrent_loops - 1);

        assert!(mgr.mark_completed("loop-1", true));
        assert_eq!(mgr.stats().completed_runs, 1);
        assert_eq!(mgr.stats().running_loops, 0);
        assert!(mgr.loops()[0].next_run.is_some());
    }

    #[test]
    fn test_available_slots_respected() {
        let mut mgr = BackgroundLoopManager::with_config(LoopConfig {
            max_concurrent_loops: 2,
            ..Default::default()
        });
        for i in 0..3 {
            mgr.register_loop(BackgroundLoop {
                loop_id: format!("loop-{}", i),
                name: format!("Loop {}", i),
                loop_type: LoopType::Custom,
                status: LoopStatus::Running,
                interval: 60,
                last_run: Some(now_ts()),
                next_run: None,
                resource_usage: ResourceUsage {
                    memory_mb: 10.0,
                    cpu_percent: 1.0,
                },
            });
        }
        // 只有 2 个槽位，第 3 个应无可用槽位
        assert_eq!(mgr.available_slots(), 0);
    }
}
