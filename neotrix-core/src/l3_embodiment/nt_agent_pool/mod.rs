//! L3 Agent Pool - TUTTI 风格多代理协调框架
//! 
//! 核心：Agent 池管理 + 负载均衡 + 反馈汇聚
//! 吸收自 https://github.com/tutti-os/tutti (2026-10-27)

use std::collections::HashMap;
use serde::{Deserialize, Serialize};

/// Agent metadata
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct AgentId(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentMeta {
    pub id: AgentId,
    pub name: String,
    pub model: String,
    pub capabilities: Vec<String>,
    pub load: u32,
}

/// Agent pool state
#[derive(Debug)]
pub struct AgentPool {
    agents: HashMap<AgentId, AgentMeta>,
    max_load: u32,
}

impl AgentPool {
    /// Create new agent pool
    pub fn new(max_load: u32) -> Self {
        AgentPool {
            agents: HashMap::new(),
            max_load,
        }
    }

    /// Register agent
    pub fn register(&mut self, agent: AgentMeta) -> Result<(), String> {
        if self.agents.contains_key(&agent.id) {
            return Err(format!("Agent {} already registered", agent.id.0));
        }
        self.agents.insert(agent.id.clone(), agent);
        Ok(())
    }

    /// Get least-loaded agent
    pub fn select_least_loaded(&self) -> Option<AgentMeta> {
        self.agents
            .values()
            .min_by_key(|a| a.load)
            .cloned()
    }

    /// Get agent by id
    pub fn get(&self, id: &AgentId) -> Option<&AgentMeta> {
        self.agents.get(id)
    }

    /// Update load
    pub fn update_load(&mut self, id: &AgentId, load: u32) -> Result<(), String> {
        if let Some(agent) = self.agents.get_mut(id) {
            agent.load = load.min(self.max_load);
            Ok(())
        } else {
            Err(format!("Agent {} not found", id.0))
        }
    }

    /// List all agents
    pub fn list(&self) -> Vec<AgentMeta> {
        self.agents.values().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_pool_register() {
        let mut pool = AgentPool::new(100);
        let agent = AgentMeta {
            id: AgentId("agent-1".into()),
            name: "NeoBot".into(),
            model: "gpt-4".into(),
            capabilities: vec!["chat".into(), "code".into()],
            load: 0,
        };
        assert!(pool.register(agent.clone()).is_ok());
        assert_eq!(pool.get(&agent.id), Some(&agent));
    }

    #[test]
    fn test_select_least_loaded() {
        let mut pool = AgentPool::new(100);
        pool.register(AgentMeta {
            id: AgentId("a1".into()),
            name: "A1".into(),
            model: "gpt-4".into(),
            capabilities: vec![],
            load: 50,
        }).ok();
        pool.register(AgentMeta {
            id: AgentId("a2".into()),
            name: "A2".into(),
            model: "gpt-4".into(),
            capabilities: vec![],
            load: 20,
        }).ok();
        let selected = pool.select_least_loaded();
        assert_eq!(selected.unwrap().id.0, "a2");
    }
}
