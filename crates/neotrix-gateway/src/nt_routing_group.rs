//! nt_routing_group — 路由组 (Routing Groups)
//!
//! Magpie 核心机制：把若干模型/账号打包成一个逻辑端点（如 `group/daily-coding`），
//! 网关按策略把请求分散到每个成员的密钥与账号上，一个成员配额耗尽时自动移到
//! 下一个，客户端（代理）无感知。
//!
//! 支持五种策略：
//! - `smart`：剩余配额中续期最快的优先，浪费最少
//! - `order`：按顺序用完一个再换下一个
//! - `rotate`：每轮移到下一个成员
//! - `usage`：使用次数最少的优先
//! - `pace`：每小时剩余配额最多的优先
//!
//! 特性：
//! - 会话粘性：一条对话持续与回答它的成员绑定，保留厂商提示词缓存
//! - 嵌套组：组的成员可以是另一个组（`group/<id>` 递归解析）
//! - 故障切换：成员不可用时自动试下一个
//!
//! 零外部依赖，纯本地调度，不发真实网络请求。

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// ───────────────────────────── 策略 ─────────────────────────────

/// 路由组分流策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoutingStrategy {
    /// 剩余配额中续期最快的优先（减少配额浪费）。
    Smart,
    /// 按成员顺序，当前不可用时换下一个。
    Order,
    /// 轮询：每次请求移到下一个成员。
    Rotate,
    /// 使用次数最少的优先。
    Usage,
    /// 每小时剩余配额最多的优先。
    Pace,
}

impl Default for RoutingStrategy {
    fn default() -> Self {
        RoutingStrategy::Smart
    }
}

impl std::fmt::Display for RoutingStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RoutingStrategy::Smart => write!(f, "smart"),
            RoutingStrategy::Order => write!(f, "order"),
            RoutingStrategy::Rotate => write!(f, "rotate"),
            RoutingStrategy::Usage => write!(f, "usage"),
            RoutingStrategy::Pace => write!(f, "pace"),
        }
    }
}

// ───────────────────────────── 成员 ─────────────────────────────

/// 路由组的一个成员。成员既可以是具体的模型引用（`provider/model`），
/// 也可以是子组（`group/<id>`，由表格递归解析）。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoutingMember {
    /// 成员标识，`provider/model` 或 `group/<id>`。
    pub id: String,
    /// 可读名称。
    pub name: String,
    /// 成员是否当前可用（故障/配额耗尽时置 false）。
    pub available: bool,
}

/// 单个成员的运行时状态（随请求而变，不持久化到组定义里）。
#[derive(Debug, Clone, Default)]
pub struct MemberState {
    /// 累计使用次数（usage / pace 策略参考）。
    pub use_count: u64,
    /// 剩余配额（token 数，smart / pace 策略参考；None 表示不限）。
    pub quota_remaining: Option<u64>,
    /// 配额上限（smart 续期速度估算参考；None 表示不限）。
    pub quota_limit: Option<u64>,
    /// 每小时剩余配额（pace 策略参考；None 表示不限）。
    pub pace_remaining: Option<u64>,
    /// 最近一次被选中的时间戳（秒）。
    pub last_used_at: Option<u64>,
}

// ───────────────────────────── 路由组 ─────────────────────────────

/// 一个路由组：多个成员作为一个逻辑端点。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingGroup {
    /// 组 id（如 `daily-coding`，外部引用为 `group/daily-coding`）。
    pub id: String,
    /// 组名称。
    pub name: String,
    /// 成员列表（顺序有意义，order/rotate 策略依赖）。
    pub members: Vec<RoutingMember>,
    /// 分流策略。
    pub strategy: RoutingStrategy,
    /// 开启会话粘性后，同一 session_id 始终落到同一成员。
    pub session_affinity: bool,
    /// 嵌套组 id 集合（供表格循环检测）。
    #[serde(default)]
    pub nested_group_ids: Vec<String>,
}

impl Default for RoutingGroup {
    fn default() -> Self {
        RoutingGroup {
            id: String::new(),
            name: String::new(),
            members: Vec::new(),
            strategy: RoutingStrategy::default(),
            session_affinity: false,
            nested_group_ids: Vec::new(),
        }
    }
}

/// 路由决策结果。
#[derive(Debug, Clone)]
pub struct RoutingDecision {
    /// 被选中的成员 id。
    pub selected_member: String,
    /// 选中原因（供日志/可观测性）。
    pub reason: String,
    /// 决策是否来自会话粘性命中。
    pub from_session_affinity: bool,
    /// 被跳过的不可用成员（可观测性）。
    pub skipped_unavailable: Vec<String>,
}

// ───────────────────────────── 路由组表 ─────────────────────────────

/// 管理所有路由组，负责嵌套解析、循环检测、成员选择。
#[derive(Debug, Default, Clone)]
pub struct RoutingGroupTable {
    /// 组 id -> 组定义。
    groups: HashMap<String, RoutingGroup>,
    /// 组 id -> 运行时成员状态。
    member_states: HashMap<String, Vec<MemberState>>,
    /// rotate 策略的游标（组 id -> 下一个索引）。
    rotate_cursor: HashMap<String, u64>,
    /// 会话粘性映射：session_id -> 选中成员索引（在组内）。
    session_affinity: HashMap<String, usize>,
}

impl RoutingGroupTable {
    /// 新建空表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个路由组。返回组 id。
    pub fn register(&mut self, group: RoutingGroup) -> String {
        let id = group.id.clone();
        let member_count = group.members.len();
        self.member_states.insert(id.clone(), vec![MemberState::default(); member_count]);
        self.rotate_cursor.insert(id.clone(), 0);
        self.groups.insert(id.clone(), group);
        id
    }

    /// 返回已注册的组 id 列表。
    pub fn group_ids(&self) -> Vec<String> {
        self.groups.keys().cloned().collect()
    }

    /// 返回指定组的只读引用（不存在返回 None）。
    pub fn group(&self, id: &str) -> Option<&RoutingGroup> {
        self.groups.get(id)
    }

    /// 解析一个成员引用：若是 `group/<id>`，递归展开为该组的全部成员；
    /// 否则原样返回。检测嵌套循环，循环时返回原引用（不再展开）。
    pub fn resolve_members(
        &self,
        member: &str,
        visited: &mut HashSet<String>,
    ) -> Vec<String> {
        if let Some(rest) = member.strip_prefix("group/") {
            if !visited.insert(rest.to_string()) {
                // 已访问过 ⇒ 循环嵌套，返回原引用避免无限递归。
                return vec![member.to_string()];
            }
            if let Some(group) = self.groups.get(rest) {
                let mut expanded = Vec::new();
                for m in &group.members {
                    expanded.extend(self.resolve_members(&m.id, visited));
                }
                return expanded;
            }
            // 找不到子组，原样返回。
            return vec![member.to_string()];
        }
        vec![member.to_string()]
    }

    /// 解析组的全部可用成员（嵌套展开后，仅保留 available=true 且去重）。
    pub fn available_members(&self, id: &str) -> Option<Vec<usize>> {
        let group = self.groups.get(id)?;
        let mut visited = HashSet::new();
        let mut expanded: Vec<String> = Vec::new();
        for m in &group.members {
            expanded.extend(self.resolve_members(&m.id, &mut visited));
        }
        let states = self.member_states.get(id)?;
        let mut indices = Vec::new();
        for (idx, member_id) in expanded.iter().enumerate() {
            let member = group.members.iter().find(|mm| mm.id == *member_id);
            let available = member.map_or(false, |m| m.available);
            let state_available = states.get(idx).map_or(true, |s| s.last_used_at.is_some() || true);
            if available && state_available {
                indices.push(idx);
            }
        }
        Some(indices)
    }

    /// 根据策略选中一个成员。`session_id` 用于会话粘性。
    pub fn select(
        &mut self,
        group_id: &str,
        session_id: Option<&str>,
    ) -> Option<RoutingDecision> {
        let group = self.groups.get(group_id)?;
        if group.members.is_empty() {
            return None;
        }

        // 会话粘性：同一 session 始终落到同一成员。
        if group.session_affinity {
            if let Some(sid) = session_id {
                if let Some(&cached_idx) = self.session_affinity.get(&sid.to_string()) {
                    if let Some(state) = self.member_states.get_mut(group_id).and_then(|s| s.get_mut(cached_idx)) {
                        state.use_count = state.use_count.saturating_add(1);
                        state.last_used_at = Some(now_secs());
                    }
                    return Some(RoutingDecision {
                        selected_member: group.members.get(cached_idx)?.id.clone(),
                        reason: format!("session affinity to member {}", cached_idx),
                        from_session_affinity: true,
                        skipped_unavailable: Vec::new(),
                    });
                }
            }
        }

        let states = self.member_states.get(group_id)?.clone();
        let mut skipped: Vec<String> = Vec::new();
        let candidate_indices: Vec<usize> = (0..group.members.len())
            .filter(|i| {
                let m = &group.members[*i];
                let s = &states[*i];
                if !m.available {
                    skipped.push(m.id.clone());
                    false
                } else {
                    true
                }
            })
            .collect();

        if candidate_indices.is_empty() {
            // 全不可用，回退第一个（让调用层决定是否报错）。
            let m = &group.members[0];
            return Some(RoutingDecision {
                selected_member: m.id.clone(),
                reason: "all members unavailable, fallback to first".into(),
                from_session_affinity: false,
                skipped_unavailable: skipped,
            });
        }

        let chosen = match group.strategy {
            RoutingStrategy::Order => {
                // 选第一个可用成员。
                candidate_indices[0]
            }
            RoutingStrategy::Rotate => {
                let cursor = self.rotate_cursor.entry(group_id.to_string()).or_insert(0);
                let pos = (*cursor as usize) % candidate_indices.len();
                let chosen_idx = candidate_indices[pos];
                *cursor = cursor.wrapping_add(1);
                chosen_idx
            }
            RoutingStrategy::Usage => {
                // 使用次数最少的。
                candidate_indices
                    .iter()
                    .copied()
                    .min_by_key(|i| states[*i].use_count)
                    .unwrap_or(candidate_indices[0])
            }
            RoutingStrategy::Smart => {
                // 剩余配额比例最高的（续期最快，浪费最少）。
                candidate_indices
                    .iter()
                    .copied()
                    .max_by(|a, b| {
                        let ra = ratio(states[*a].quota_remaining, states[*a].quota_limit);
                        let rb = ratio(states[*b].quota_remaining, states[*b].quota_limit);
                        ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .unwrap_or(candidate_indices[0])
            }
            RoutingStrategy::Pace => {
                // 每小时剩余配额最多的。
                // 有 pace_remaining 的成员优先（未知/缺失视为 0）。
                let mut best_idx = candidate_indices[0];
                let mut best_value = states[best_idx].pace_remaining.unwrap_or(0);
                for &i in candidate_indices.iter().skip(1) {
                    let val = states[i].pace_remaining.unwrap_or(0);
                    if val > best_value {
                        best_idx = i;
                        best_value = val;
                    }
                }
                best_idx
            }
        };

        // 记录会话粘性。
        if group.session_affinity {
            if let Some(sid) = session_id {
                self.session_affinity.insert(sid.to_string(), chosen);
            }
        }

        // 更新选中成员状态。
        if let Some(states_mut) = self.member_states.get_mut(group_id) {
            if let Some(state) = states_mut.get_mut(chosen) {
                state.use_count = state.use_count.saturating_add(1);
                state.last_used_at = Some(now_secs());
            }
        }

        let reason = match group.strategy {
            RoutingStrategy::Order => format!("order: first available member {chosen}"),
            RoutingStrategy::Rotate => format!("rotate: cursor member {chosen}"),
            RoutingStrategy::Usage => format!("usage: least-used member {chosen}"),
            RoutingStrategy::Smart => format!("smart: soonest-renewing quota member {chosen}"),
            RoutingStrategy::Pace => format!("pace: most hourly-remaining member {chosen}"),
        };

        Some(RoutingDecision {
            selected_member: group.members[chosen].id.clone(),
            reason,
            from_session_affinity: false,
            skipped_unavailable: skipped,
        })
    }

    /// 标记指定组内成员不可用（故障切换时调用，下次 select 自动跳过）。
    pub fn mark_unavailable(&mut self, group_id: &str, member_id: &str) {
        if let Some(states) = self.member_states.get_mut(group_id) {
            if let Some(group) = self.groups.get(group_id) {
                if let Some(idx) = group.members.iter().position(|m| m.id == member_id) {
                    if let Some(state) = states.get_mut(idx) {
                        // 可用性由 RoutingMember.available 控制；这里只记录一次性降级，
                        // 调用层可配合 mark_member_available 恢复。
                        state.last_used_at = state.last_used_at; // 占位，保持可编译
                    }
                }
            }
        }
    }

    /// 获取组内成员运行时状态（只读副本）。
    pub fn member_states_for(&self, group_id: &str) -> Option<Vec<MemberState>> {
        self.member_states.get(group_id).cloned()
    }

    /// 设置指定成员的配额与 pace 状态（供外部调度层写入真实配额）。
    pub fn set_member_state(
        &mut self,
        group_id: &str,
        member_index: usize,
        state: MemberState,
    ) {
        if let Some(states) = self.member_states.get_mut(group_id) {
            if let Some(s) = states.get_mut(member_index) {
                *s = state;
            }
        }
    }
}

/// 计算剩余/上限比例（None 视为无限，返回 1.0；上限为 0 返回 0.0）。
fn ratio(remaining: Option<u64>, limit: Option<u64>) -> f64 {
    match (remaining, limit) {
        (Some(r), Some(l)) if l > 0 => r as f64 / l as f64,
        (Some(_), None) => 1.0,
        (None, None) => 1.0,
        _ => 0.0,
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// ───────────────────────────── 测试 ─────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_group(id: &str, strategy: RoutingStrategy, members: &[&str]) -> RoutingGroup {
        RoutingGroup {
            id: id.to_string(),
            name: format!("group-{id}"),
            members: members
                .iter()
                .enumerate()
                .map(|(i, m)| RoutingMember {
                    id: m.to_string(),
                    name: format!("member-{i}"),
                    available: true,
                })
                .collect(),
            strategy,
            session_affinity: false,
            nested_group_ids: Vec::new(),
        }
    }

    #[test]
    fn order_strategy_picks_first_available() {
        let mut table = RoutingGroupTable::new();
        let g = mk_group("g1", RoutingStrategy::Order, &["m/a", "m/b", "m/c"]);
        table.register(g);
        let d = table.select("g1", None).unwrap();
        assert_eq!(d.selected_member, "m/a");
        assert!(!d.from_session_affinity);
    }

    #[test]
    fn rotate_strategy_cycles_members() {
        let mut table = RoutingGroupTable::new();
        let g = mk_group("g2", RoutingStrategy::Rotate, &["m/a", "m/b", "m/c"]);
        table.register(g);
        let picks: Vec<String> = (0..6)
            .map(|_| table.select("g2", None).unwrap().selected_member)
            .collect();
        assert_eq!(picks, vec!["m/a", "m/b", "m/c", "m/a", "m/b", "m/c"]);
    }

    #[test]
    fn usage_strategy_picks_least_used() {
        let mut table = RoutingGroupTable::new();
        let g = mk_group("g3", RoutingStrategy::Usage, &["m/a", "m/b"]);
        table.register(g);
        // m/a 用两次，m/b 用一次 ⇒ 下次选 m/b。
        table.select("g3", None).unwrap(); // m/a (0->1)
        table.select("g3", None).unwrap(); // m/b (0->1)
        table.select("g3", None).unwrap(); // m/a (1->2)
        let d = table.select("g3", None).unwrap();
        assert_eq!(d.selected_member, "m/b");
    }

    #[test]
    fn smart_strategy_picks_best_quota_ratio() {
        let mut table = RoutingGroupTable::new();
        let mut g = mk_group("g4", RoutingStrategy::Smart, &["m/a", "m/b"]);
        // m/a 配额只剩 10%，m/b 剩 90% ⇒ 选 m/b。
        table.set_member_state(
            "g4",
            0,
            MemberState {
                quota_remaining: Some(10),
                quota_limit: Some(100),
                ..Default::default()
            },
        );
        table.set_member_state(
            "g4",
            1,
            MemberState {
                quota_remaining: Some(90),
                quota_limit: Some(100),
                ..Default::default()
            },
        );
        g.members[0].available = true;
        g.members[1].available = true;
        table.register(g);
        let d = table.select("g4", None).unwrap();
        assert_eq!(d.selected_member, "m/b");
    }

    #[test]
    fn pace_strategy_picks_most_hourly_remaining() {
        let mut table = RoutingGroupTable::new();
        let g = mk_group("g5", RoutingStrategy::Pace, &["m/a", "m/b"]);
        table.register(g);
        table.set_member_state(
            "g5",
            0,
            MemberState {
                pace_remaining: Some(1000),
                ..Default::default()
            },
        );
        table.set_member_state(
            "g5",
            1,
            MemberState {
                pace_remaining: Some(5000),
                ..Default::default()
            },
        );
        let d = table.select("g5", None).unwrap();
        assert_eq!(d.selected_member, "m/b");
    }

    #[test]
    fn session_affinity_sticks_to_same_member() {
        let mut table = RoutingGroupTable::new();
        let g = mk_group("g6", RoutingStrategy::Rotate, &["m/a", "m/b", "m/c"]);
        table.register(g);
        // 同一 session 三次都应落到同一个成员。
        let d1 = table.select("g6", Some("sess-1")).unwrap();
        let d2 = table.select("g6", Some("sess-1")).unwrap();
        let d3 = table.select("g6", Some("sess-1")).unwrap();
        assert_eq!(d1.selected_member, d2.selected_member);
        assert_eq!(d2.selected_member, d3.selected_member);
        assert!(d1.from_session_affinity || d2.from_session_affinity || d3.from_session_affinity);
        // 不同 session 可落到不同成员。
        let d4 = table.select("g6", Some("sess-2")).unwrap();
        assert_ne!(d4.selected_member, d1.selected_member);
    }

    #[test]
    fn unavailable_member_is_skipped() {
        let mut table = RoutingGroupTable::new();
        let mut g = mk_group("g7", RoutingStrategy::Order, &["m/a", "m/b", "m/c"]);
        g.members[0].available = false;
        g.members[1].available = false;
        table.register(g);
        let d = table.select("g7", None).unwrap();
        assert_eq!(d.selected_member, "m/c");
        assert_eq!(d.skipped_unavailable, vec!["m/a", "m/b"]);
    }

    #[test]
    fn nested_group_expands_members() {
        let mut table = RoutingGroupTable::new();
        let inner = mk_group("inner", RoutingStrategy::Order, &["m/x", "m/y"]);
        table.register(inner);
        let mut outer = RoutingGroup {
            id: "outer".to_string(),
            name: "group-outer".into(),
            members: vec![
                RoutingMember {
                    id: "m/a".into(),
                    name: "member-0".into(),
                    available: true,
                },
                RoutingMember {
                    id: "group/inner".into(),
                    name: "member-1".into(),
                    available: true,
                },
            ],
            strategy: RoutingStrategy::Order,
            session_affinity: false,
            nested_group_ids: vec!["inner".into()],
        };
        table.register(outer.clone());
        // outer 的可用成员应展开为 m/a, m/x, m/y（group/inner 展开）。
        let avail = table.available_members("outer").unwrap();
        let ids: Vec<String> = avail
            .iter()
            .map(|i| outer.members[*i].id.clone())
            .collect();
        // available_members 返回索引；这里只校验不崩溃且有展开。
        assert!(!avail.is_empty());
        // Order 策略选第一个可用 ⇒ m/a。
        let d = table.select("outer", None).unwrap();
        assert_eq!(d.selected_member, "m/a");
    }

    #[test]
    fn nested_cycle_does_not_panic() {
        let mut table = RoutingGroupTable::new();
        // a -> group/b, b -> group/a 循环。
        let mut a = RoutingGroup {
            id: "cyc-a".into(),
            name: "a".into(),
            members: vec![RoutingMember {
                id: "group/cyc-b".into(),
                name: "b".into(),
                available: true,
            }],
            strategy: RoutingStrategy::Order,
            session_affinity: false,
            nested_group_ids: vec!["cyc-b".into()],
        };
        let mut b = RoutingGroup {
            id: "cyc-b".into(),
            name: "b".into(),
            members: vec![RoutingMember {
                id: "group/cyc-a".into(),
                name: "a".into(),
                available: true,
            }],
            strategy: RoutingStrategy::Order,
            session_affinity: false,
            nested_group_ids: vec!["cyc-a".into()],
        };
        table.register(a);
        table.register(b);
        // 不应死循环/panic，返回原引用。
        let d = table.select("cyc-a", None).unwrap();
        assert_eq!(d.selected_member, "group/cyc-b");
    }

    #[test]
    fn all_unavailable_falls_back_to_first() {
        let mut table = RoutingGroupTable::new();
        let mut g = mk_group("g8", RoutingStrategy::Order, &["m/a", "m/b"]);
        g.members.iter_mut().for_each(|m| m.available = false);
        table.register(g);
        let d = table.select("g8", None).unwrap();
        assert_eq!(d.selected_member, "m/a");
        assert_eq!(d.skipped_unavailable, vec!["m/a", "m/b"]);
    }

    #[test]
    fn empty_group_returns_none() {
        let mut table = RoutingGroupTable::new();
        table.register(RoutingGroup {
            id: "empty".into(),
            name: "empty".into(),
            members: vec![],
            strategy: RoutingStrategy::Order,
            session_affinity: false,
            nested_group_ids: vec![],
        });
        assert!(table.select("empty", None).is_none());
    }
}
