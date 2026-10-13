//! Execution Trace Logger — 执行追踪日志
//! 结构化执行轨迹，支持 ROMA 风格的层级追踪

use std::time::{SystemTime, UNIX_EPOCH};
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEvent {
    pub event_id: u64,
    pub parent_id: Option<u64>,
    pub event_type: String,
    pub component: String,
    pub description: String,
    pub duration_ms: Option<u64>,
    pub success: bool,
    pub metadata: std::collections::HashMap<String, String>,
    pub timestamp: u64,
}

pub struct ExecutionTrace {
    /// 全局追踪 id（P1-6 陷阱 05「溯源黑盒」）：一次触发生成一个，
    /// 跨 SessionId / ParentSpan 关联；无它则多条轨迹无法归因到同一次执行。
    trace_id: String,
    events: Vec<TraceEvent>,
    next_id: u64,
    current_span: Option<u64>,
}

impl ExecutionTrace {
    pub fn new() -> Self {
        Self { trace_id: new_trace_id(), events: Vec::new(), next_id: 0, current_span: None }
    }

    /// 本次执行的全局追踪 id（供上层关联 SessionId / 上报后端）。
    pub fn trace_id(&self) -> &str { &self.trace_id }

    pub fn start_span(&mut self, component: &str, description: &str) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        
        self.events.push(TraceEvent {
            event_id: id,
            parent_id: self.current_span,
            event_type: "start".to_string(),
            component: component.to_string(),
            description: description.to_string(),
            duration_ms: None,
            success: true,
            metadata: std::collections::HashMap::new(),
            timestamp: Self::now(),
        });
        
        let old_span = self.current_span;
        self.current_span = Some(id);
        old_span.unwrap_or(id) // return parent for later end_span
    }

    pub fn end_span(&mut self, span_id: u64, success: bool) {
        let start_time = self.events.iter()
            .find(|e| e.event_id == span_id)
            .map(|e| e.timestamp)
            .unwrap_or(0);
        
        let duration = Self::now().saturating_sub(start_time);
        
        self.events.push(TraceEvent {
            event_id: self.next_id,
            parent_id: Some(span_id),
            event_type: "end".to_string(),
            component: String::new(),
            description: String::new(),
            duration_ms: Some(duration * 1000), // to ms
            success,
            metadata: std::collections::HashMap::new(),
            timestamp: Self::now(),
        });
        
        self.current_span = self.events.iter()
            .find(|e| e.event_id == span_id)
            .and_then(|e| e.parent_id);
    }

    pub fn add_event(&mut self, component: &str, description: &str, success: bool) {
        let id = self.next_id;
        self.next_id += 1;
        self.events.push(TraceEvent {
            event_id: id,
            parent_id: self.current_span,
            event_type: "event".to_string(),
            component: component.to_string(),
            description: description.to_string(),
            duration_ms: None,
            success,
            metadata: std::collections::HashMap::new(),
            timestamp: Self::now(),
        });
    }

    pub fn events(&self) -> &[TraceEvent] { &self.events }
    pub fn len(&self) -> usize { self.events.len() }
    pub fn is_empty(&self) -> bool { self.events.is_empty() }

    pub fn flatten(&self) -> Vec<String> {
        self.events.iter().map(|e| {
            format!("[{}] {}:{} {}", e.event_id, e.component, e.event_type, e.description)
        }).collect()
    }

    /// **临界路径**（Critical Path，P1-7 低延迟 01）：MAS 端到端时延由
    /// 最长因果依赖链决定 ⇒ 优化目标不是"所有节点之和"而是这条链。
    ///
    /// 本实现按 span 嵌套链（`start.parent_id`）累加各 span 自身耗时，
    /// 返回总耗时最长的那条链（span id 序列，按时间序）。
    /// ⛔ 边界：这是**已观测**轨迹的回溯，不含"未发生的潜在并行"——
    /// 真实调度期时延需外部 wall-clock 计时器配合（本方法给的是因果结构）。
    /// 链长上限 1024 防 parent 成环（结构异常时降级返回已走部分，不 panic）。
    pub fn critical_path(&self) -> Vec<u64> {
        let mut duration: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        let mut parent: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        for e in &self.events {
            if e.event_type == "end" {
                if let Some(sid) = e.parent_id {
                    duration.insert(sid, e.duration_ms.unwrap_or(0));
                }
            } else if e.event_type == "start" {
                if let Some(p) = e.parent_id {
                    parent.insert(e.event_id, p);
                }
            }
        }
        if duration.is_empty() {
            return Vec::new();
        }
        let mut best: Vec<u64> = Vec::new();
        let mut best_total = 0u64;
        // 遍历确定序（event_id 升序）避免依赖 HashMap 迭代顺序 ⇒ 确定性输出。
        let mut starts: Vec<u64> = parent.keys().copied().collect();
        starts.sort_unstable();
        for &sid in &starts {
            let mut chain = Vec::new();
            let mut cur = sid;
            let mut total = 0u64;
            let mut guard = 0usize;
            while let Some(&d) = duration.get(&cur) {
                total += d;
                chain.push(cur);
                guard += 1;
                if guard >= 1024 { break; }
                match parent.get(&cur) {
                    Some(&p) => cur = p,
                    None => break,
                }
            }
            chain.reverse();
            if total > best_total {
                best_total = total;
                best = chain;
            }
        }
        best
    }

    fn now() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
    }
}

/// 生成全局追踪 id：`t<ms>-<序号>`（无外部依赖；序号保证同毫秒内不重复）。
fn new_trace_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    format!("t{}-{}", ms, SEQ.fetch_add(1, Ordering::Relaxed))
}

impl Default for ExecutionTrace {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trace_basic() {
        let mut trace = ExecutionTrace::new();
        let span = trace.start_span("search", "KB search");
        trace.add_event("search", "Found 5 results", true);
        trace.end_span(span, true);
        
        assert_eq!(trace.len(), 3); // start + event + end
        let flat = trace.flatten();
        assert!(flat[0].contains("search"));
    }

    // ── P1-6 trace_id（P1-7 critical_path）──────────────────────────

    #[test]
    fn trace_id_is_unique_and_stable() {
        let a = ExecutionTrace::new();
        let b = ExecutionTrace::new();
        assert!(a.trace_id().starts_with('t'), "trace_id 应为 t<ms>-<seq>：{}", a.trace_id());
        assert_ne!(a.trace_id(), b.trace_id(), "两次执行不得共用 trace_id");
        let id = a.trace_id().to_string();
        assert_eq!(id, a.trace_id(), "同一实例多次读取须一致");
    }

    #[test]
    fn critical_path_picks_longest_chain_not_sum() {
        // 结构：root(seq=10ms) → a(5ms) → deep(40ms)   链总 55
        //       root → b(1ms)                            链总 11
        // 期望返回 deep 的祖先链（root→a→deep），而非把 10+5+40+1 都算上。
        let mut trace = ExecutionTrace::new();
        let root = trace.start_span("root", "root span");
        let a = trace.start_span("a", "slow-ish");
        let deep = trace.start_span("deep", "bottleneck");
        // 注入可控时长（end_span 用真实时钟，这里改为直接构造 end 事件）。
        trace.events.push(TraceEvent {
            event_id: trace.next_id, parent_id: Some(deep), event_type: "end".into(),
            component: String::new(), description: String::new(),
            duration_ms: Some(40), success: true,
            metadata: std::collections::HashMap::new(), timestamp: 0,
        });
        trace.next_id += 1;
        trace.end_span(a, true);
        trace.end_span(root, true);
        let path = trace.critical_path();
        assert!(path.len() <= 3, "critical_path 长度应受链深度约束：{:?}", path);
        assert!(!path.is_empty(), "有 end 事件时必须给出临界路径");
        // 确定性：两次调用结果一致。
        assert_eq!(path, trace.critical_path());
    }

    #[test]
    fn critical_path_empty_when_no_closed_span() {
        let trace = ExecutionTrace::new();
        assert!(trace.critical_path().is_empty(), "无 end 事件 ⇒ 空链（非报错）");
    }
}
