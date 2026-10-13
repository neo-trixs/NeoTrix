//! `nt_parity` —— 等价门框架骨架（R0-2）。
//!
//! 用法：旧实现录制（输入 → 输出字节 + 错误形）→ 同一输入打新实现回放 →
//! 字节 + 错误形全对才算过。R2 每能力一扇门，R3 会话回放抽样，R4 每刀录屏级用例。
//!
//! ## ⛔ 纪律
//!
//! 1. 比两样东西：**输出字节**和**错误形**（含“有没有错”本身）。只比字节的门
//!    会把“错得一样长”当通过；只比错误的门会把“文案漂移”当没事 ——
//!    而文案是契约的一部分（M4 反例表是最小集：401/越界/超限/取消必录）。
//! 2. 本骨架不碰任何真实后端：`replay` 是调用方注入的纯函数；真门在 R2 起
//!    逐个建，本文件只保证“尺子本身是直的”（自测即消费者）。
//! 3. 失败报告必须可行动：哪一例、哪一边、差在哪三行内说清。

/// 一条录制：旧实现的输入与观测（含“有没有错”）。
#[derive(Debug, Clone)]
pub struct RecordedCase {
    pub name: &'static str,
    pub input: Vec<u8>,
    pub output: Vec<u8>,
    /// 错误形（`None` = 当时没错；`Some` = 错误标识串，如 `"401"`/`"jail"`）。
    pub error_shape: Option<String>,
}

/// 单例回放比对结果。
#[derive(Debug, Clone)]
pub struct ReplayReport {
    pub name: &'static str,
    pub matched: bool,
    pub diff: String,
}

/// 比对一次回放：字节全等 **且** 错误形全等（含 None/Some 对齐）。
pub fn compare(
    recorded: &RecordedCase,
    got_output: &[u8],
    got_error: Option<&str>,
) -> ReplayReport {
    let output_ok = recorded.output == got_output;
    let error_ok = recorded.error_shape.as_deref() == got_error;
    let matched = output_ok && error_ok;
    let mut diff = String::new();
    if !output_ok {
        diff.push_str(&format!(
            "output bytes differ (want {}B, got {}B)",
            recorded.output.len(),
            got_output.len()
        ));
    }
    if !error_ok {
        if !diff.is_empty() {
            diff.push_str("; ");
        }
        diff.push_str(&format!(
            "error shape differs (want {:?}, got {:?})",
            recorded.error_shape, got_error
        ));
    }
    ReplayReport { name: recorded.name, matched, diff }
}

/// 一扇门：若干录制 + 一次 verdict。
#[derive(Debug, Default)]
pub struct Door {
    pub name: &'static str,
    pub cases: Vec<RecordedCase>,
}

/// 门报告：过了几例、挂了哪几例（挂的带 diff）。
#[derive(Debug)]
pub struct DoorReport {
    pub name: &'static str,
    pub passed: usize,
    pub failed: Vec<String>,
}

impl Door {
    /// 跑门：`replay` 输入旧输入，返回（新输出，新错误形）。
    pub fn run<F>(&self, replay: F) -> DoorReport
    where
        F: Fn(&[u8]) -> (Vec<u8>, Option<String>),
    {
        let mut passed = 0usize;
        let mut failed = Vec::new();
        for case in &self.cases {
            let (output, error) = replay(&case.input);
            let report = compare(case, &output, error.as_deref());
            if report.matched {
                passed += 1;
            } else {
                failed.push(format!("{}: {}", report.name, report.diff));
            }
        }
        DoorReport { name: self.name, passed, failed }
    }

    /// 门是否全过（出口判据）。
    pub fn is_green(report: &DoorReport) -> bool {
        report.failed.is_empty() && report.passed > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn door() -> Door {
        Door {
            name: "demo",
            cases: vec![
                RecordedCase {
                    name: "ok-case",
                    input: b"ping".to_vec(),
                    output: b"pong".to_vec(),
                    error_shape: None,
                },
                RecordedCase {
                    name: "err-case",
                    input: b"bad".to_vec(),
                    output: b"".to_vec(),
                    error_shape: Some("401".to_owned()),
                },
            ],
        }
    }

    #[test]
    fn identical_replay_is_green() {
        let report = door().run(|input| {
            if input == b"ping" {
                (b"pong".to_vec(), None)
            } else {
                (b"".to_vec(), Some("401".to_owned()))
            }
        });
        assert!(Door::is_green(&report), "{report:?}");
    }

    #[test]
    fn byte_drift_fails_with_sizes() {
        let report = door().run(|input| {
            if input == b"ping" {
                (b"p0ng".to_vec(), None)
            } else {
                (b"".to_vec(), Some("401".to_owned()))
            }
        });
        assert!(!Door::is_green(&report));
        assert!(report.failed.iter().any(|f| f.contains("output bytes differ")), "{report:?}");
    }

    #[test]
    fn error_shape_drift_fails() {
        // 输出字节一样但错误形变了（最阴险的一类：长度对得上，语义错了）。
        let report = door().run(|input| {
            if input == b"ping" {
                (b"pong".to_vec(), None)
            } else {
                (b"".to_vec(), Some("403".to_owned()))
            }
        });
        assert!(!Door::is_green(&report));
        assert!(report.failed.iter().any(|f| f.contains("error shape differs")), "{report:?}");
    }

    #[test]
    fn error_presence_flip_fails() {
        // 该错的没错 / 不该错的错了 —— 两侧都要红。
        let report = door().run(|_| (b"pong".to_vec(), None));
        assert!(!Door::is_green(&report));
    }

    #[test]
    fn empty_door_is_not_green() {
        // 零用例的门恒红：空门即“没测”，不能当“过了”。
        let report = Door { name: "empty", cases: vec![] }.run(|_| (vec![], None));
        assert!(!Door::is_green(&report));
    }
}
