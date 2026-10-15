//! NT-PAYLOAD-TAXONOMY — 载荷分类分级表（108 payloads 熔炼重构，2026-10-15）。
//!
//! 原物是攻击字符串（永不取）；取其技术逻辑（"分类 + 定级 + 检测提示"的
//! 元数据层）重构为纯防御分类表：OWASP API Top 10（2023，公开标准名）→
//! 严重度 + 自写检测提示。本表不含任何 payload 字符串。无 unwrap / expect / panic。

/// 分类条目（公开标准分类 + 自写防御提示）。
#[derive(Debug, Clone, PartialEq)]
pub struct NtPayloadCategory {
    pub code: &'static str,
    pub name: &'static str,
    pub severity: u8,
    pub detect_hint: &'static str,
}

/// OWASP API Security Top 10（2023）分类表。
pub const NT_PAYLOAD_TAXONOMY: &[NtPayloadCategory] = &[
    NtPayloadCategory {
        code: "API1",
        name: "Broken Object Level Authorization",
        severity: 5,
        detect_hint: "逐对象鉴权 + 越权访问计数突增告警",
    },
    NtPayloadCategory {
        code: "API2",
        name: "Broken Authentication",
        severity: 5,
        detect_hint: "认证失败率 + 凭证填充模式监控",
    },
    NtPayloadCategory {
        code: "API3",
        name: "Broken Object Property Level Authorization",
        severity: 4,
        detect_hint: "质量响应字段白名单 + 越级字段告警",
    },
    NtPayloadCategory {
        code: "API4",
        name: "Unrestricted Resource Consumption",
        severity: 4,
        detect_hint: "配额 + 速率 + 载荷上限三重门",
    },
    NtPayloadCategory {
        code: "API5",
        name: "Broken Function Level Authorization",
        severity: 5,
        detect_hint: "管理端点独立鉴权 + 调用审计",
    },
    NtPayloadCategory {
        code: "API6",
        name: "Unrestricted Access to Sensitive Business Flows",
        severity: 4,
        detect_hint: "业务流频次基线 + 滥用序列识别",
    },
    NtPayloadCategory {
        code: "API7",
        name: "Server Side Request Forgery",
        severity: 4,
        detect_hint: "出站 allowlist + 内网地址阻断",
    },
    NtPayloadCategory {
        code: "API8",
        name: "Security Misconfiguration",
        severity: 3,
        detect_hint: "基线扫描 + 默认凭证清除",
    },
    NtPayloadCategory {
        code: "API9",
        name: "Improper Inventory Management",
        severity: 3,
        detect_hint: "API 资产清单 + 影子端点发现",
    },
    NtPayloadCategory {
        code: "API10",
        name: "Unsafe Consumption of APIs",
        severity: 3,
        detect_hint: "上游响应校验 + 超时熔断",
    },
];

/// 按 code 查询；未知 ⇒ `None`。
pub fn nt_category_lookup(code: &str) -> Option<&'static NtPayloadCategory> {
    NT_PAYLOAD_TAXONOMY.iter().find(|c| c.code == code)
}

/// 不低于给定严重度的分类（调用方做检测覆盖对账）。
pub fn nt_categories_at_least(severity: u8) -> Vec<&'static NtPayloadCategory> {
    NT_PAYLOAD_TAXONOMY
        .iter()
        .filter(|c| c.severity >= severity)
        .collect()
}

/// 热插拔标记：载荷分类。
pub struct NtPayloadTaxonomyPlugin;

impl super::nt_plugin::CrystalPlugin for NtPayloadTaxonomyPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_payload_taxonomy"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["category_lookup"]
    }
    fn speculation_safe(&self) -> bool {
        true
    }
    fn fan_out_safe(&self) -> bool {
        true
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_taxonomy_has_ten_and_no_payloads() {
        assert_eq!(NT_PAYLOAD_TAXONOMY.len(), 10);
        for c in NT_PAYLOAD_TAXONOMY {
            assert!((1..=5).contains(&c.severity), "严重度越界：{}", c.code);
            assert!(!c.detect_hint.is_empty());
        }
    }

    #[test]
    fn test_lookup_and_severity_filter() {
        assert_eq!(nt_category_lookup("API1").map(|c| c.severity), Some(5));
        assert!(nt_category_lookup("API99").is_none());
        assert_eq!(nt_categories_at_least(5).len(), 3);
        assert_eq!(nt_categories_at_least(6).len(), 0);
    }
}
