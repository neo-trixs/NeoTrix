//! S3 typed surfaces + audit — 任务操作面的类型化门面（eleven 3laws + thin-orchestrator 吸收）。

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceAction {
    Claim { task_id: String },
    Inbox { task_id: String, payload: serde_json::Value },
    EngineCall { task_id: String, op: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceReceipt {
    pub surface_id: String,
    pub action: SurfaceAction,
    pub task_id: String,
}

#[derive(Debug, Clone)]
pub struct NtSurface {
    pub id: String,
    pub actions: Vec<SurfaceAction>,
}

pub struct NtSurfaceRegistry {
    surfaces: Mutex<HashMap<String, NtSurface>>,
}

impl NtSurfaceRegistry {
    pub fn new() -> Self { Self { surfaces: Mutex::new(HashMap::new()) } }
    pub fn register(&self, surface: NtSurface) -> Result<(), String> {
        let mut s = self.surfaces.lock().map_err(|_| "lock poisoned")?;
        if s.contains_key(&surface.id) { return Err(format!("surface exists: {}", surface.id)); }
        s.insert(surface.id.clone(), surface);
        Ok(())
    }
    pub fn audit(&self, task_id: &str, action: SurfaceAction) -> Result<SurfaceReceipt, String> {
        let receipt = SurfaceReceipt {
            surface_id: format!("surface_{}", task_id),
            action,
            task_id: task_id.to_string(),
        };
        Ok(receipt)
    }
}

impl Default for NtSurfaceRegistry { fn default() -> Self { Self::new() } }
