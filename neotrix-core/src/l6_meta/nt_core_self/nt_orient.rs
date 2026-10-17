//! 定向模块（占位）。

/// 定向器（占位）。
pub struct Orienter;

impl Orienter {
    pub fn new() -> Self {
        Self
    }
    pub fn orient(&self) -> bool {
        true
    }
}

impl Default for Orienter {
    fn default() -> Self {
        Self::new()
    }
}
