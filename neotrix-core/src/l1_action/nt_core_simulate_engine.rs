use std::collections::HashMap;

use crate::l0_substrate::nt_core_self_test::SelfTest;
use neotrix_neobot::nt_production_kernel::{evaluate, GoalCheck, Measurement, Verdict};

#[derive(Debug, Clone)]
struct Scenario {
    name: String,
    description: String,
    mode: Option<String>,
    result: Option<String>,
    /// 生产核测量值 —— 本引擎不再自造一套「结果」指标；
    /// 结果字符串给人看，测量值给判定用。
    measurement: Option<Measurement>,
}

pub struct SimulateEngine {
    scenarios: HashMap<String, Scenario>,
    next_id: u64,
    simulation_count: u64,
    failure_count: u64,
}

impl SimulateEngine {
    pub fn new() -> Self {
        Self {
            scenarios: HashMap::new(),
            next_id: 0,
            simulation_count: 0,
            failure_count: 0,
        }
    }

    pub fn create_scenario(&mut self, name: &str, description: &str) -> String {
        let id = format!("sim-{}", self.next_id);
        self.next_id += 1;
        self.scenarios.insert(
            id.clone(),
            Scenario {
                name: name.to_string(),
                description: description.to_string(),
                mode: None,
                result: None,
                measurement: None,
            },
        );
        if self.scenarios.len() > 1024 {
            let oldest = self.scenarios.keys().next().cloned();
            if let Some(k) = oldest {
                self.scenarios.remove(&k);
            }
        }
        id
    }

    /// 运行仿真 — 记录 mode 与结果字符串，并**作废**该场景的旧测量。
    ///
    /// 这里刻意不写任何测量值：运行一次场景不等于拿到了证据（此前写死
    /// `grounding = 1.0`，使任何 `AtLeast(1.0)` 恒为 Pass）。测量必须由调用方
    /// 按当轮真实信号 `record_measurement`，否则判定为 `NotMeasured`。
    pub fn simulate(&mut self, id: String, mode: &str) -> Result<(), String> {
        if let Some(sc) = self.scenarios.get_mut(&id) {
            sc.mode = Some(mode.to_string());
            sc.result = Some(format!("ran:{}", sc.name));
            // 输入可能变了，旧测量随之失效。
            sc.measurement = None;
            self.simulation_count += 1;
            Ok(())
        } else {
            self.failure_count += 1;
            Err(format!("scenario {} not found", id))
        }
    }

    pub fn scenario_count(&self) -> usize {
        self.scenarios.len()
    }

    pub fn has_scenario(&self, id: &str) -> bool {
        self.scenarios.contains_key(id)
    }

    pub fn last_result(&self, id: &str) -> Option<String> {
        self.scenarios.get(id).and_then(|s| s.result.clone())
    }

    pub fn last_mode(&self, id: &str) -> Option<String> {
        self.scenarios.get(id).and_then(|s| s.mode.clone())
    }

    /// 读取场景描述 — 供日志与监控消费
    pub fn scenario_description(&self, id: &str) -> Option<String> {
        self.scenarios.get(id).map(|s| s.description.clone())
    }

    /// 记录一条外部测量（采样值须带 runs 与 ci95，否则判定为未测量）。
    pub fn record_measurement(&mut self, id: &str, measurement: Measurement) -> Result<(), String> {
        match self.scenarios.get_mut(id) {
            Some(sc) => {
                sc.measurement = Some(measurement);
                Ok(())
            }
            None => {
                self.failure_count += 1;
                Err(format!("scenario {} not found", id))
            }
        }
    }

    /// 该场景最近一次测量。没有测量返回 None（不等于测得 0）。
    pub fn last_measurement(&self, id: &str) -> Option<&Measurement> {
        self.scenarios.get(id).and_then(|s| s.measurement.as_ref())
    }

    /// 用生产核判定该场景的测量是否达标。
    /// 没有测量 ⇒ `NotMeasured`；采样未达标但落在 95% 区间内 ⇒ `Borderline`。
    pub fn verdict(&self, id: &str, check: &GoalCheck) -> Verdict {
        match self.last_measurement(id) {
            Some(m) => evaluate(check, m),
            None => Verdict::NotMeasured,
        }
    }

    pub fn simulation_count(&self) -> u64 {
        self.simulation_count
    }

    pub fn failure_count(&self) -> u64 {
        self.failure_count
    }

    /// 已成功运行过的场景数（注意：运行 ≠ 已 grounding，测量另由调用方记）。
    pub fn grounded_count(&self) -> u64 {
        self.simulation_count
    }
}

impl Default for SimulateEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SelfTest for SimulateEngine {
    fn name(&self) -> &'static str {
        "SimulateEngine"
    }

    fn self_test(&self) -> Result<(), Vec<String>> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_and_simulate_records_result() {
        let mut e = SimulateEngine::new();
        let id = e.create_scenario("health", "check");
        assert!(e.simulate(id.clone(), "stable").is_ok());
        assert_eq!(e.last_result(&id), Some("ran:health".to_string()));
        assert_eq!(e.last_mode(&id), Some("stable".to_string()));
        assert_eq!(e.simulation_count(), 1);
    }

    #[test]
    fn test_simulate_unknown_scenario_fails() {
        let mut e = SimulateEngine::new();
        assert!(e.simulate("ghost".into(), "stable").is_err());
        assert_eq!(e.failure_count(), 1);
        assert_eq!(e.simulation_count(), 0);
    }

    #[test]
    fn test_has_scenario() {
        let mut e = SimulateEngine::new();
        let id = e.create_scenario("s", "d");
        assert!(e.has_scenario(&id));
        assert!(!e.has_scenario("nope"));
    }

    #[test]
    fn test_capacity_eviction() {
        let mut e = SimulateEngine::new();
        for i in 0..1100 {
            e.create_scenario(&format!("s{}", i), "d");
        }
        assert!(e.scenario_count() <= 1024);
    }

    #[test]
    fn test_simulate_does_not_fabricate_measurement() {
        let mut e = SimulateEngine::new();
        let id = e.create_scenario("health", "check");
        assert!(e.simulate(id.clone(), "stable").is_ok());
        // 跑了一次场景 ≠ 有证据：测量必须由调用方给。
        assert_eq!(e.last_measurement(&id), None);
        assert_eq!(e.last_result(&id), Some("ran:health".to_string()));
        let check = GoalCheck::hard(
            "x",
            "x 成立",
            "x",
            neotrix_neobot::nt_production_kernel::CheckRule::AtLeast(1.0),
        );
        assert_eq!(e.verdict(&id, &check), Verdict::NotMeasured);
    }

    #[test]
    fn test_resimulate_invalidates_previous_measurement() {
        let mut e = SimulateEngine::new();
        let id = e.create_scenario("health", "check");
        assert!(e.record_measurement(&id, Measurement::exact("x", 1.0)).is_ok());
        assert!(e.simulate(id.clone(), "stable").is_ok());
        assert_eq!(e.last_measurement(&id), None, "re-run must drop stale evidence");
    }

    #[test]
    fn test_verdict_consumes_kernel_semantics() {
        let mut e = SimulateEngine::new();
        let id = e.create_scenario("s", "d");
        let grounding = GoalCheck::hard(
            "g",
            "grounding 成立",
            "grounding",
            neotrix_neobot::nt_production_kernel::CheckRule::AtLeast(1.0),
        );
        assert_eq!(e.verdict(&id, &grounding), Verdict::NotMeasured, "no measurement yet");

        assert!(e.simulate(id.clone(), "stable").is_ok());
        assert_eq!(
            e.verdict(&id, &grounding),
            Verdict::NotMeasured,
            "running the scenario is not evidence"
        );
        assert!(e.record_measurement(&id, Measurement::exact("grounding", 1.0)).is_ok());
        assert_eq!(e.verdict(&id, &grounding), Verdict::Pass);

        // 采样值：观测 0.95，目标 <= 0.94，差距 0.01 落在 ci95=0.02 内 ⇒ borderline
        let sampled = Measurement::sampled("rtp", 0.95, 1000, 0.02);
        assert!(e.record_measurement(&id, sampled).is_ok());
        let rtp = GoalCheck::hard(
            "rtp",
            "RTP <= 0.94",
            "rtp",
            neotrix_neobot::nt_production_kernel::CheckRule::AtMost(0.94),
        );
        assert_eq!(e.verdict(&id, &rtp), Verdict::Borderline);
    }

    #[test]
    fn test_record_measurement_unknown_scenario() {
        let mut e = SimulateEngine::new();
        assert!(e.record_measurement("ghost", Measurement::exact("x", 1.0)).is_err());
        assert_eq!(e.failure_count(), 1);
    }

    #[test]
    fn test_last_result_before_simulate_is_none() {
        let mut e = SimulateEngine::new();
        let id = e.create_scenario("s", "d");
        assert_eq!(e.last_result(&id), None);
    }
}
