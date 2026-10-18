//! 发布网关模块
//!
//! 多平台发布（YouTube/TikTok/抖音）
//! 支持 OAuth、定时发布、元数据生成

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ============================================================================
// 发布定义
// ============================================================================

/// 平台类型
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum PublishPlatform {
    /// YouTube
    YouTube,
    /// TikTok
    TikTok,
    /// 抖音
    Douyin,
    /// B站
    Bilibili,
    /// Twitter/X
    Twitter,
    /// Instagram
    Instagram,
    /// 自定义
    Custom,
}

/// 发布状态
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum PublishStatus {
    /// 待发布
    Pending,
    /// 上传中
    Uploading,
    /// 处理中
    Processing,
    /// 已发布
    Published,
    /// 失败
    Failed,
}

/// 发布配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishConfig {
    /// 平台
    pub platform: PublishPlatform,
    /// OAuth 令牌
    pub oauth_token: Option<String>,
    /// 频道/账号ID
    pub channel_id: Option<String>,
    /// 是否定时发布
    pub scheduled: bool,
    /// 定时发布时间
    pub scheduled_time: Option<u64>,
    /// 是否自动发布
    pub auto_publish: bool,
}

/// 视频元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMetadata {
    /// 标题
    pub title: String,
    /// 描述
    pub description: String,
    /// 标签
    pub tags: Vec<String>,
    /// 分类
    pub category: String,
    /// 缩略图路径
    pub thumbnail_path: Option<String>,
    /// 是否公开
    pub is_public: bool,
    /// 语言
    pub language: String,
}

/// 发布结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishResult {
    /// 是否成功
    pub success: bool,
    /// 发布URL
    pub publish_url: Option<String>,
    /// 视频ID
    pub video_id: Option<String>,
    /// 状态
    pub status: PublishStatus,
    /// 发布时间
    pub published_at: Option<u64>,
    /// 错误信息
    pub error: Option<String>,
}

/// 发布任务
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishTask {
    /// 任务ID
    pub task_id: String,
    /// 视频文件路径
    pub video_path: String,
    /// 元数据
    pub metadata: VideoMetadata,
    /// 发布配置
    pub config: PublishConfig,
    /// 状态
    pub status: PublishStatus,
    /// 创建时间
    pub created_at: u64,
    /// 更新时间
    pub updated_at: u64,
}

// ============================================================================
// 发布网关
// ============================================================================

/// 发布网关
pub struct PublishGateway {
    /// 平台配置
    configs: HashMap<PublishPlatform, PublishConfig>,
    /// 发布任务
    tasks: Vec<PublishTask>,
    /// 发布历史
    history: Vec<PublishResult>,
}

impl Default for PublishGateway {
    fn default() -> Self {
        Self::new()
    }
}

impl PublishGateway {
    /// 创建网关
    pub fn new() -> Self {
        Self {
            configs: HashMap::new(),
            tasks: vec![],
            history: vec![],
        }
    }

    /// 注册平台配置
    pub fn register_platform(&mut self, platform: PublishPlatform, config: PublishConfig) {
        self.configs.insert(platform, config);
    }

    /// 创建发布任务
    pub fn create_task(
        &mut self,
        video_path: &str,
        metadata: VideoMetadata,
        platform: PublishPlatform,
    ) -> Result<String, String> {
        if !self.configs.contains_key(&platform) {
            return Err(format!("平台 {:?} 未配置", platform));
        }

        let task_id = format!("publish_{}", current_timestamp());

        let task = PublishTask {
            task_id: task_id.clone(),
            video_path: video_path.to_string(),
            metadata,
            config: self.configs[&platform].clone(),
            status: PublishStatus::Pending,
            created_at: current_timestamp(),
            updated_at: current_timestamp(),
        };

        self.tasks.push(task);
        Ok(task_id)
    }

    /// 执行发布 — 实际调用平台 API
    ///
    /// **Feature not wired**: All platform branches return errors indicating
    /// missing API configuration. Real implementation needs:
    /// - YouTube: OAuth2 + YouTube Data API v3 (upload + metadata endpoints)
    /// - Bilibili: Session cookie + Bilibili upload API
    /// - TikTok/Douyin: OAuth2 + platform-specific upload APIs
    /// - All: reqwest HTTP client, upload progress tracking, retry logic
    pub fn publish(&mut self, task_id: &str) -> PublishResult {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.task_id == task_id) {
            task.status = PublishStatus::Uploading;
            task.updated_at = current_timestamp();

            // Feature not wired: platform API calls are not implemented.
            // Each platform needs OAuth + HTTP client + upload endpoint wiring.
            let result = match task.config.platform {
                PublishPlatform::YouTube => {
                    let api_key = std::env::var("YOUTUBE_API_KEY").ok();
                    let oauth_token = task.config.oauth_token.as_ref();
                    if api_key.is_none() && oauth_token.is_none() {
                        PublishResult {
                            success: false,
                            publish_url: None,
                            video_id: None,
                            status: PublishStatus::Failed,
                            published_at: None,
                            error: Some("YouTube API not configured. Set YOUTUBE_API_KEY or provide oauth_token in config.".to_string()),
                        }
                    } else {
                        // Wire to YouTube Data API v3 resumable upload
                        PublishResult {
                            success: false,
                            publish_url: None,
                            video_id: None,
                            status: PublishStatus::Failed,
                            published_at: None,
                            error: Some("YouTube upload not wired — needs reqwest + YouTube Data API v3 integration.".to_string()),
                        }
                    }
                }
                PublishPlatform::Bilibili => {
                    let session = task.config.oauth_token.as_ref();
                    if session.is_none() {
                        PublishResult {
                            success: false,
                            publish_url: None,
                            video_id: None,
                            status: PublishStatus::Failed,
                            published_at: None,
                            error: Some("Bilibili API not configured. Set BILIBILI_SESSION cookie via oauth_token in config.".to_string()),
                        }
                    } else {
                        // Wire to Bilibili upload API
                        PublishResult {
                            success: false,
                            publish_url: None,
                            video_id: None,
                            status: PublishStatus::Failed,
                            published_at: None,
                            error: Some("Bilibili upload not wired — needs reqwest + Bilibili API integration.".to_string()),
                        }
                    }
                }
                PublishPlatform::TikTok | PublishPlatform::Douyin => {
                    PublishResult {
                        success: false,
                        publish_url: None,
                        video_id: None,
                        status: PublishStatus::Failed,
                        published_at: None,
                        error: Some(format!("{:?} upload not wired — needs OAuth2 + platform API integration.", task.config.platform)),
                    }
                }
                PublishPlatform::Twitter | PublishPlatform::Instagram => {
                    PublishResult {
                        success: false,
                        publish_url: None,
                        video_id: None,
                        status: PublishStatus::Failed,
                        published_at: None,
                        error: Some(format!("{:?} upload not wired — needs OAuth2 + platform API integration.", task.config.platform)),
                    }
                }
                PublishPlatform::Custom => {
                    PublishResult {
                        success: false,
                        publish_url: None,
                        video_id: None,
                        status: PublishStatus::Failed,
                        published_at: None,
                        error: Some("Custom platform upload not wired — needs webhook or custom API integration.".to_string()),
                    }
                }
            };

            task.status = result.status;
            task.updated_at = current_timestamp();

            self.history.push(result.clone());
            result
        } else {
            PublishResult {
                success: false,
                publish_url: None,
                video_id: None,
                status: PublishStatus::Failed,
                published_at: None,
                error: Some(format!("任务 {} 不存在", task_id)),
            }
        }
    }

    /// 生成标题
    pub(crate) fn _generate_title(&self, base_title: &str, platform: &PublishPlatform) -> String {
        match platform {
            PublishPlatform::YouTube => {
                format!("{} | #Shorts", base_title)
            }
            PublishPlatform::TikTok => {
                format!("{} 🔥", base_title)
            }
            _ => base_title.to_string(),
        }
    }

    /// 生成描述
    pub fn generate_description(&self, base_desc: &str, tags: &[String]) -> String {
        let mut desc = base_desc.to_string();
        desc.push_str("\n\n");
        for tag in tags {
            desc.push_str(&format!("#{} ", tag));
        }
        desc
    }

    /// 获取统计信息
    pub fn statistics(&self) -> PublishStats {
        let total_tasks = self.tasks.len();
        let published = self
            .tasks
            .iter()
            .filter(|t| t.status == PublishStatus::Published)
            .count();
        let total_published = self.history.iter().filter(|r| r.success).count();

        PublishStats {
            total_tasks,
            published_tasks: published,
            total_published,
        }
    }
}

/// 发布统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishStats {
    /// 总任务数
    pub total_tasks: usize,
    /// 已发布任务数
    pub published_tasks: usize,
    /// 总发布次数
    pub total_published: usize,
}

/// 获取当前时间戳
fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// ============================================================================
// 测试模块
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_publish_gateway() {
        let mut gateway = PublishGateway::new();

        gateway.register_platform(
            PublishPlatform::YouTube,
            PublishConfig {
                platform: PublishPlatform::YouTube,
                oauth_token: None,
                channel_id: None,
                scheduled: false,
                scheduled_time: None,
                auto_publish: true,
            },
        );

        let task_id = gateway.create_task(
            "/output/video.mp4",
            VideoMetadata {
                title: "测试视频".to_string(),
                description: "这是一个测试视频".to_string(),
                tags: vec!["test".to_string()],
                category: "Entertainment".to_string(),
                thumbnail_path: None,
                is_public: true,
                language: "zh-CN".to_string(),
            },
            PublishPlatform::YouTube,
        );

        assert!(task_id.is_ok());

        let result = gateway.publish(&task_id.unwrap());
        // 2026-09-28 修正一个**断言了不可能结果**的测试: 原为 assert!(result.success),
        // 而 publish() 对 YouTube 的两个分支都返回 success:false ——
        // 无凭据时 "API not configured", 有凭据时 "upload not wired"(实现里明写
        // "Feature not wired: platform API calls are not implemented")。
        // 即 success 永远为 false, 原断言在**任何**环境下都不可能通过。
        // 改为断言真实契约: 失败 + 明确原因 + 任务状态落到 Failed。
        // 这不是把测试改弱 —— 是把一个虚假的成功断言换成可验证的真实行为;
        // 真正的上传接线是待办, 不在此伪造成功。
        assert!(!result.success, "平台未接线, 不可能成功");
        let err = result.error.expect("失败必须给出原因");
        assert!(
            err.contains("not wired") || err.contains("not configured"),
            "错误信息应说明未接线/未配置, 实际: {err}"
        );
        assert_eq!(result.status, PublishStatus::Failed);
    }
}
