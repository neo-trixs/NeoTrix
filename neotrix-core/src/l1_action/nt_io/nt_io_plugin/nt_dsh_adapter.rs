//! DSH Plugin Adapter — DeepSeek Harness 插件适配（grok-bots 熔炼）。
//!
//! 将 DSH 的 cordis.patch.yml + skills.mjs 转换为 NeoTrix 的 NtDesktopPlugin。
//! 支持 engines.dsh 版本兼容声明。

use serde::Deserialize;

use super::nt_desktop_shell::NtDesktopPlugin;

/// DSH 插件 cordis.patch.yml 结构
#[derive(Debug, Clone, Deserialize)]
pub struct DshCordisPatch {
    #[serde(rename = "dsh-agent-preset", default)]
    pub agent_preset: Vec<DshAgentPresetRow>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DshAgentPresetRow {
    pub name: String,
    #[serde(default)]
    pub persona: Option<String>,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub skills: Vec<String>,
}

/// DSH 插件适配器
pub struct DshPluginAdapter;

impl DshPluginAdapter {
    /// 从 cordis.patch.yml 内容创建 NeoTrix 插件
    pub fn from_cordis_patch(yml: &str, plugin_name: &str) -> Result<AdaptedPlugin, String> {
        // 2026-10-19：serde_yaml（deprecated）→ noyalib compat 层（structured.rs 同路）。
        let patch: DshCordisPatch = noyalib::compat::serde_yaml::from_str(yml)
            .map_err(|e| format!("parse cordis.patch.yml: {}", e))?;

        let mut personas = Vec::new();
        let mut tools = Vec::new();
        let mut skills = Vec::new();

        for row in &patch.agent_preset {
            if let Some(p) = &row.persona {
                personas.push(p.clone());
            }
            tools.extend(row.tools.iter().cloned());
            skills.extend(row.skills.iter().cloned());
        }

        Ok(AdaptedPlugin {
            name: plugin_name.to_string(),
            personas,
            tools,
            skills,
        })
    }

    /// 检查 engines.dsh 版本兼容
    pub fn check_engine_compat(&self, declared: Option<&str>, current: &str) -> bool {
        match declared {
            None => true, // 未声明 = 兼容
            Some("*") => true,
            // 简化：只支持 "*" 和精确匹配（范围表达式留给生产版本）
            Some(range) => range == current,
        }
    }
}

/// 适配后的插件
#[derive(Debug, Clone)]
pub struct AdaptedPlugin {
    pub name: String,
    pub personas: Vec<String>,
    pub tools: Vec<String>,
    pub skills: Vec<String>,
}

impl AdaptedPlugin {
    /// 转为 NeoTrix 桌面壳插件（name 内部化；与 `NtDesktopPlugin::new` 同防泄漏模式）。
    ///
    /// 生产接缝：`bin/nt_desktop.rs` 的 `plugin-market install` 流程调用本方法，
    /// 适配后的插件经 `PluginRegistry` 注册。
    pub fn to_desktop_plugin(&self) -> Result<NtDesktopPlugin, String> {
        NtDesktopPlugin::new(&self.name, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOCK_PATCH: &str = r#"
dsh-agent-preset:
  - name: test-bot
    persona: "You are a test bot"
    tools:
      - read_file
      - write_file
    skills:
      - test-skill
"#;

    #[test]
    fn from_cordis_patch_parses() {
        let p = DshPluginAdapter::from_cordis_patch(MOCK_PATCH, "test-bot").unwrap();
        assert_eq!(p.name, "test-bot");
        assert_eq!(p.personas.len(), 1);
        assert_eq!(p.tools.len(), 2);
        assert_eq!(p.skills.len(), 1);
    }

    #[test]
    fn from_cordis_patch_empty() {
        let p = DshPluginAdapter::from_cordis_patch("{}", "empty").unwrap();
        assert_eq!(p.personas.len(), 0);
    }

    #[test]
    fn engine_compat_star() {
        let a = DshPluginAdapter;
        assert!(a.check_engine_compat(Some("*"), "0.2.1"));
    }

    #[test]
    fn engine_compat_none() {
        let a = DshPluginAdapter;
        assert!(a.check_engine_compat(None, "0.2.1"));
    }

    #[test]
    fn engine_compat_mismatch() {
        let a = DshPluginAdapter;
        assert!(!a.check_engine_compat(Some("0.1.0"), "0.2.1"));
    }

    #[test]
    fn adapted_plugin_converts_to_desktop_plugin() {
        let p = DshPluginAdapter::from_cordis_patch(MOCK_PATCH, "test-bot").unwrap();
        let plugin = p.to_desktop_plugin().unwrap();
        assert_eq!(plugin.service_namespace(), "plugin:test-bot");
    }
}
