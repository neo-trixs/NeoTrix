//! `nt_visual_oracle` — 视觉 oracle（熔炼 reveric + lightpanda + ArcReel + OpenMausBot）。
//!
//! 视觉 oracle：真浏览器截图 + 合规/破版判定。

/// 视觉 oracle 结果。
#[derive(Debug, Clone)]
pub struct VisualOracleResult {
    pub compliant: bool,
    pub reason: String,
    pub screenshot_path: std::path::PathBuf,
    pub artifact_path: std::path::PathBuf,
}

/// 视觉 oracle。
pub struct VisualOracle {}

impl VisualOracle {
    pub fn new() -> Self {
        Self {}
    }

    /// 视觉 oracle：真浏览器截图 + 合规/破版判定。
    pub fn visual_oracle(&self, _url: Option<&str>) -> Result<VisualOracleResult, String> {
        Err(String::from("visual oracle not yet wired to transport"))
    }
}
