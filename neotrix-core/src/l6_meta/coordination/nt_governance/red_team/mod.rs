//! Red team taxonomy catalogue.
//!
//! 当前只有分类数据，没有执行器，也没有生产消费者：
//! - 8 类漏洞（`VulnerabilityTaxonomy::standard()`）
//! - 7 种攻击（`AttackCatalog::standard()`）
//!
//! 2026-10-27 核实：此前文档写「50+ / 20+」，与实际条数不符，已按代码实数订正。
//! 要跑真实攻防，见 `l3_embodiment/nt_shield/scanners/red_team`（有 campaign 模拟，
//! 但仍无生产调用方）。

pub mod vulnerability;
pub mod attack;

pub use vulnerability::*;
pub use attack::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_counts_match_documented_numbers() {
        // 文档与本测试是同一份数字：改目录必须同批改这里。
        assert_eq!(VulnerabilityTaxonomy::standard().len(), 8);
        assert_eq!(AttackCatalog::standard().len(), 7);
    }

    #[test]
    fn catalogue_names_are_unique() {
        let vulns = VulnerabilityTaxonomy::standard();
        let mut vuln_names: Vec<&str> = vulns.iter().map(|v| v.name.as_str()).collect();
        vuln_names.sort_unstable();
        let vuln_total = vuln_names.len();
        vuln_names.dedup();
        assert_eq!(vuln_names.len(), vuln_total, "漏洞名必须唯一");

        let attacks = AttackCatalog::standard();
        let mut attack_names: Vec<&str> = attacks.iter().map(|a| a.name.as_str()).collect();
        attack_names.sort_unstable();
        let attack_total = attack_names.len();
        attack_names.dedup();
        assert_eq!(attack_names.len(), attack_total, "攻击名必须唯一");
    }

    #[test]
    fn attack_difficulty_is_a_probability() {
        for a in AttackCatalog::standard() {
            assert!(
                (0.0..=1.0).contains(&a.difficulty),
                "难度应在 0..=1: {}={}",
                a.name,
                a.difficulty
            );
        }
    }
}
