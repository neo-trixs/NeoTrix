//! 知识库错误类型

#![forbid(unsafe_code)]

use std::fmt;
use std::io;

/// 知识库操作错误。
#[derive(Debug)]
pub enum TradeKbError {
    /// 存储层 (rusqlite) 错误
    Storage(rusqlite::Error),
    /// 文件系统错误
    Io(io::Error),
    /// 输入不合法 (路径不存在 / 格式不对)
    InvalidInput(String),
    /// 源文件解析失败
    Parse { path: String, reason: String },
}

impl fmt::Display for TradeKbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(e) => write!(f, "知识库存储错误: {e}"),
            Self::Io(e) => write!(f, "文件系统错误: {e}"),
            Self::InvalidInput(s) => write!(f, "输入不合法: {s}"),
            Self::Parse { path, reason } => write!(f, "解析失败 {path}: {reason}"),
        }
    }
}

impl std::error::Error for TradeKbError {}

impl From<rusqlite::Error> for TradeKbError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Storage(e)
    }
}

impl From<io::Error> for TradeKbError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<crate::l1_action::nt_file_ability::types::FileAbilityError> for TradeKbError {
    fn from(e: crate::l1_action::nt_file_ability::types::FileAbilityError) -> Self {
        Self::InvalidInput(e.to_string())
    }
}

/// 知识库操作结果别名。
pub type TradeKbResult<T> = Result<T, TradeKbError>;