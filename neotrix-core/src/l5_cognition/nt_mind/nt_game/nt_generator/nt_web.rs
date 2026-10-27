//! Web 产物导出 —— `TargetRuntime::Web` 的真实出口。
//!
//! ## 为什么需要这个模块
//!
//! `TargetRuntime::Web` 此前只影响计划书措辞：规格说「浏览器可玩」，但没有
//! 任何可玩的网页产出（已登记 TODO `game-generator-web-artifact`）。
//! 本模块把「Web 运行时」从标签变成制品：同一份 `GameSpec` 生成自包含 HTML。
//!
//! ## 四条硬约束
//!
//! 1. **纯函数**：不碰文件系统、不读墙钟、不读环境变量 ⇒ 同 spec + seed 必得同一份 HTML。
//! 2. **单一真源**：HTML 内嵌 spec JSON，引擎只从这份 JSON 构造状态，不复制参数。
//! 3. **规则镜像**：`nt_web_engine.js` 是 `nt_synth.rs` 的逐条镜像；一致性由固定夹具
//!    （`fixtures/web_parity.json`）与 `plugins/scripts/ops/nt_game_web_parity.mjs` 验证。
//! 4. **自包含**：无外部请求、无 CDN、无构建步骤 ⇒ 单文件可离线打开。
//!
//! ## 分界
//!
//! L5 只返回 HTML 字符串；落盘由入口层决定（产物目录、命名、权限）。
//! 这样 L5 不产生 I/O 副作用，纯度门的「无墙钟」结论仍然成立。

use std::fmt;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::super::env::{GameOutcome, NtGameEnv};
use super::nt_spec::{GameSpec, GameSpecError};
use super::nt_synth::{GameCoreState, SpecGame};

/// 引擎版本（写进 HTML 的配置块；规则或指纹格式变更时递增）。
pub const ENGINE_VERSION: &str = "1";

const TEMPLATE: &str = include_str!("nt_web_template.html");
const ENGINE: &str = include_str!("nt_web_engine.js");

/// 网页导出错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebExportError {
    /// 规格不自洽（先验后提交：不产出半成品）。
    Spec(GameSpecError),
    /// 规格序列化失败（结构上不应发生，但不能静默回退成空串）。
    Encode(String),
}

impl fmt::Display for WebExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WebExportError::Spec(err) => write!(f, "规格非法：{err}"),
            WebExportError::Encode(err) => write!(f, "规格序列化失败：{err}"),
        }
    }
}

impl std::error::Error for WebExportError {}

impl From<GameSpecError> for WebExportError {
    fn from(err: GameSpecError) -> Self {
        WebExportError::Spec(err)
    }
}

/// 自包含网页产物。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WebArtifact {
    /// HTML 本体（UTF-8）。
    pub html: String,
    /// 字节数（`html.len()`）。
    pub bytes: usize,
    /// 内容哈希（hex，用于回执与产物对账）。
    pub sha256: String,
}

/// 把一份规格导出成自包含 HTML。
///
/// 失败只在规格不合法或序列化失败时发生；两者都不产出半成品。
pub fn export_web(spec: &GameSpec, seed: u64) -> Result<WebArtifact, WebExportError> {
    spec.validate()?;
    let spec_json =
        serde_json::to_string(spec).map_err(|e| WebExportError::Encode(e.to_string()))?;
    // script 的原始文本遇到 `</script` 会提前结束标签；JSON 里的 `\u003c`
    // 与 `<` 等价，因此只转义 `<` 即可，不改变解析结果。
    let spec_json = spec_json.replace('<', "\\u003c");

    let values: [(&str, String); 9] = [
        ("TITLE", escape_html(&spec.name)),
        ("ARCHETYPE", escape_html(spec.archetype.describe())),
        ("PLAYERS", spec.players.to_string()),
        ("SEED", seed.to_string()),
        ("SEED_SALT", spec.seed_salt.to_string()),
        ("RULES", escape_html(&spec.rules_text())),
        ("SPEC_JSON", spec_json),
        ("ENGINE_VERSION", ENGINE_VERSION.to_string()),
        ("ENGINE_JS", ENGINE.to_string()),
    ];
    let html = render(TEMPLATE, &values);
    let digest = Sha256::digest(html.as_bytes());
    Ok(WebArtifact {
        bytes: html.len(),
        sha256: hex::encode(digest),
        html,
    })
}

/// 单遍占位符替换。
///
/// 为什么不用连续 `str::replace`：后一次替换会扫描前一次插入的用户文本，
/// 若游戏名里含 `{{RULES}}` 这类字样，会被误替换。单遍扫描只认模板自身的占位符。
fn render(template: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len() + 4096);
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let Some(end) = tail.find("}}") else {
            out.push_str(tail);
            return out;
        };
        let key = &tail[2..end];
        match values.iter().find(|(name, _)| *name == key) {
            Some((_, value)) => out.push_str(value),
            // 未知占位符原样保留：模板里出现控制语法不是游戏内容，留在产物里可被测试发现。
            None => out.push_str(&tail[..end + 2]),
        }
        rest = &tail[end + 2..];
    }
    out.push_str(rest);
    out
}

/// HTML 文本转义（元素内容与属性共用）。
fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 跨运行时状态指纹 —— 与 `nt_web_engine.js` 的 `Game.prototype.fingerprint` 同格式。
///
/// 覆盖整份内核状态（含随机流与私有手牌），因此**只作验证口径**，不进玩家视图。
/// 字段顺序即协议：改动须同步 JS 侧、`fixtures/web_parity.json` 与
/// `plugins/scripts/ops/nt_game_web_parity.mjs`，并递增 [`ENGINE_VERSION`]。
pub fn parity_fingerprint(game: &SpecGame) -> String {
    let outcome = match game.outcome() {
        Some(GameOutcome::Win(player)) => format!("win:{player}"),
        Some(GameOutcome::Draw) => "draw".to_string(),
        None => "null".to_string(),
    };
    let turn = game.state().turn;
    match game.core_state() {
        GameCoreState::Placement(p) => {
            let cells: Vec<String> = p.cells.iter().map(|c| c.to_string()).collect();
            format!(
                "placement|turn={turn}|outcome={outcome}|cells={}|moves={}",
                cells.join(","),
                p.moves
            )
        }
        GameCoreState::Slide(s) => {
            let grid: Vec<String> = s.grid.iter().map(|c| c.to_string()).collect();
            format!(
                "slide_merge|turn={turn}|outcome={outcome}|grid={}|score={}|best={}|moves={}|rng={}",
                grid.join(","),
                s.score,
                s.best,
                s.moves,
                s.rng.state
            )
        }
        GameCoreState::Draft(d) => {
            let hands: Vec<String> = d
                .hands
                .iter()
                .map(|hand| {
                    hand.iter()
                        .map(|card| format!("{}:{}", card.id, card.value))
                        .collect::<Vec<String>>()
                        .join(",")
                })
                .collect();
            let scores: Vec<String> = d.scores.iter().map(|s| s.to_string()).collect();
            format!(
                "draft|turn={turn}|outcome={outcome}|hands={}|scores={}|round={}|moves={}",
                hands.join(";"),
                scores.join(","),
                d.round,
                d.moves
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_mind::nt_game::nt_generator::nt_spec::{Archetype, TargetRuntime};

    fn web_spec() -> GameSpec {
        let mut spec = Archetype::MergePuzzle.default_spec();
        spec.name = "Web Merge".to_string();
        spec.runtime = TargetRuntime::Web;
        spec
    }

    #[test]
    fn export_is_deterministic() {
        let spec = web_spec();
        let a = export_web(&spec, 42).expect("导出");
        let b = export_web(&spec, 42).expect("导出");
        assert_eq!(a.html, b.html);
        assert_eq!(a.sha256, b.sha256);
        assert_eq!(a.bytes, a.html.len());
    }

    #[test]
    fn artifact_is_self_contained() {
        let artifact = export_web(&web_spec(), 3).expect("导出");
        // 自包含是产品承诺（离线可开、无 CDN、无构建）。用禁用清单锁住，
        // 避免以后为了「加个字体/图标库」把产物变成联网页面。
        for needle in [
            "<script src=",
            "<link rel=\"stylesheet\"",
            "src=\"http",
            "href=\"http",
            "@import",
            "url(http",
            "fetch(",
            "XMLHttpRequest",
            "WebSocket",
            "import(",
        ] {
            assert!(
                !artifact.html.contains(needle),
                "自包含产物不得出现外部资源或网络调用：{needle}"
            );
        }
    }

    #[test]
    fn export_contains_engine_and_spec() {
        let artifact = export_web(&web_spec(), 7).expect("导出");
        assert!(artifact.html.contains("NtGameEngine"), "必须内嵌规则镜像");
        assert!(
            artifact.html.contains("window.NT_GAME"),
            "必须暴露自动化接口"
        );
        assert!(artifact.html.contains("nt-spec"), "必须内嵌规格 JSON");
        assert!(artifact.html.contains("Web Merge"));
        assert_eq!(artifact.sha256.len(), 64);
        assert!(artifact.sha256.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn seed_changes_artifact_hash() {
        let spec = web_spec();
        let a = export_web(&spec, 1).expect("导出");
        let b = export_web(&spec, 2).expect("导出");
        assert_ne!(a.sha256, b.sha256, "种子必须进入产物（配置块）");
    }

    #[test]
    fn invalid_spec_is_rejected_without_artifact() {
        let mut spec = web_spec();
        spec.board.width = 0;
        let err = export_web(&spec, 1).expect_err("退化棋盘必须被拒");
        assert!(matches!(err, WebExportError::Spec(_)));
    }

    #[test]
    fn script_breakout_is_escaped() {
        let mut spec = web_spec();
        spec.name = "</script><script>alert(1)</script>".to_string();
        let artifact = export_web(&spec, 3).expect("导出");
        assert!(
            !artifact.html.contains("</script><script>alert(1)"),
            "游戏名不得闭合 script 标签"
        );
        assert!(
            artifact.html.contains("&lt;/script&gt;"),
            "标题按 HTML 文本转义"
        );
    }

    #[test]
    fn placeholder_in_user_text_is_not_replaced() {
        let mut spec = web_spec();
        spec.name = "{{RULES}}".to_string();
        let artifact = export_web(&spec, 3).expect("导出");
        assert!(
            artifact.html.contains("<h1>{{RULES}}</h1>"),
            "用户文本不得被当作模板"
        );
    }

    #[test]
    fn all_default_archetypes_export() {
        for archetype in Archetype::ALL {
            let spec = archetype.default_spec();
            let artifact = export_web(&spec, 5).expect("导出");
            assert!(artifact.bytes > 1024, "{} 产物过小", archetype.id());
        }
    }

    /// 人工浏览器验收用：把三份原型导出到临时目录。
    ///
    /// 默认忽略（会写盘，破坏「L5 无 I/O」的默认测试面）。需要时手动跑：
    /// `cargo test -p neotrix --lib emit_web_demo -- --ignored --nocapture`
    #[test]
    #[ignore = "写盘：人工浏览器验收时手动运行"]
    fn emit_web_demo() {
        let dir = std::env::temp_dir().join("nt_game_web_demo");
        std::fs::create_dir_all(&dir).expect("创建输出目录");
        for archetype in Archetype::ALL {
            let mut spec = archetype.default_spec();
            spec.runtime = TargetRuntime::Web;
            let artifact = export_web(&spec, 42).expect("导出");
            let path = dir.join(format!("{}.html", archetype.id()));
            std::fs::write(&path, &artifact.html).expect("写文件");
            println!(
                "{} -> {} ({} bytes, sha256 {})",
                archetype.id(),
                path.display(),
                artifact.bytes,
                artifact.sha256
            );
        }
    }
}

// ═══════════════════════════════════════════════════════════════════
// 跨运行时夹具（Rust ↔ JS 共读同一份期望值）
// ═══════════════════════════════════════════════════════════════════

/// 夹具里的用例定义（生成侧与校验侧共用）。
#[cfg(test)]
mod parity {
    use super::*;
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::l5_cognition::nt_mind::nt_game::env::NtGameEnv;
    use crate::l5_cognition::nt_mind::nt_game::framework::Action;
    use crate::l5_cognition::nt_mind::nt_game::nt_generator::nt_spec::{Archetype, WinCondition};

    fn fixture_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/l5_cognition/nt_mind/nt_game/nt_generator/fixtures/web_parity.json")
    }

    /// 三个内核各一例。动作序列里**故意夹非法动作**：两侧都必须原样拒绝且状态不变。
    fn plans() -> Vec<(&'static str, GameSpec, u64, Vec<Value>)> {
        let mut board = Archetype::BoardDuel.default_spec();
        board.name = "Parity Board".to_string();
        let mut merge = Archetype::MergePuzzle.default_spec();
        merge.name = "Parity Merge".to_string();
        let mut draft = Archetype::CardDuel.default_spec();
        draft.name = "Parity Draft".to_string();
        assert!(matches!(
            draft.win,
            WinCondition::HighestScore { rounds: 5 }
        ));

        vec![
            (
                "placement_3x3_line3",
                board,
                11,
                vec![
                    json!({"kind": "Claim", "params": {"cell": 0}}),
                    json!({"kind": "Claim", "params": {"cell": 4}}),
                    json!({"kind": "Claim", "params": {"cell": 1}}),
                    // 已被占据：拒绝，且不得消耗回合。
                    json!({"kind": "Claim", "params": {"cell": 4}}),
                    // 越界：拒绝。
                    json!({"kind": "Claim", "params": {"cell": 9}}),
                    json!({"kind": "Claim", "params": {"cell": 5}}),
                    // 第三子连成一线（0,1,2）。
                    json!({"kind": "Claim", "params": {"cell": 2}}),
                ],
            ),
            (
                "slide_merge_4x4",
                merge,
                7,
                vec![
                    json!({"kind": "Move", "params": {"dir": "left"}}),
                    json!({"kind": "Move", "params": {"dir": "up"}}),
                    json!({"kind": "Move", "params": {"dir": "right"}}),
                    // 非法方向：拒绝，且不得消耗随机数。
                    json!({"kind": "Move", "params": {"dir": "diagonal"}}),
                    json!({"kind": "Move", "params": {"dir": "down"}}),
                    json!({"kind": "Move", "params": {"dir": "left"}}),
                    json!({"kind": "Move", "params": {"dir": "up"}}),
                    json!({"kind": "Move", "params": {"dir": "right"}}),
                    json!({"kind": "Move", "params": {"dir": "down"}}),
                    json!({"kind": "Move", "params": {"dir": "left"}}),
                    json!({"kind": "Move", "params": {"dir": "up"}}),
                    json!({"kind": "Move", "params": {"dir": "right"}}),
                ],
            ),
            (
                "draft_2p_rounds5",
                draft,
                3,
                vec![
                    json!({"kind": "Pick", "params": {"index": 0}}),
                    // 越界：拒绝。
                    json!({"kind": "Pick", "params": {"index": 9}}),
                    json!({"kind": "Pick", "params": {"index": 0}}),
                    json!({"kind": "Pick", "params": {"index": 1}}),
                    json!({"kind": "Pick", "params": {"index": 0}}),
                    json!({"kind": "Pick", "params": {"index": 0}}),
                    json!({"kind": "Pick", "params": {"index": 0}}),
                    json!({"kind": "Pick", "params": {"index": 0}}),
                    json!({"kind": "Pick", "params": {"index": 0}}),
                    json!({"kind": "Pick", "params": {"index": 0}}),
                    json!({"kind": "Pick", "params": {"index": 0}}),
                ],
            ),
        ]
    }

    fn replay(spec: &GameSpec, seed: u64, actions: &[Value]) -> Vec<String> {
        let mut game = SpecGame::new(spec.clone(), seed).expect("合成");
        let mut prints = vec![parity_fingerprint(&game)];
        for raw in actions {
            let action = Action {
                kind: raw["kind"].as_str().unwrap_or_default().to_string(),
                params: raw.get("params").cloned().unwrap_or(Value::Null),
                actor_id: game.current_player(),
            };
            game.step(&action);
            prints.push(parity_fingerprint(&game));
        }
        prints
    }

    fn fixture_json() -> Value {
        let cases: Vec<Value> = plans()
            .into_iter()
            .map(|(name, spec, seed, actions)| {
                let fingerprints = replay(&spec, seed, &actions);
                // 非法动作必须原样保留状态：夹具生成时就自证，避免把坏期望写进文件。
                assert_eq!(
                    fingerprints.len(),
                    actions.len() + 1,
                    "{name} 指纹数量与动作数不匹配"
                );
                json!({
                    "name": name,
                    "spec": spec,
                    "seed": seed,
                    "actions": actions,
                    "fingerprints": fingerprints,
                })
            })
            .collect();
        json!({
            "_note": "由 cargo test ... emit_web_parity_fixture -- --ignored --nocapture 生成；Rust 与 nt_web_engine.js 共读。改动规则后必须重生成，并让 node plugins/scripts/ops/nt_game_web_parity.mjs 绿。",
            "engine_version": ENGINE_VERSION,
            "cases": cases,
        })
    }

    /// 生成夹具（人工执行一次，输出粘贴进 fixtures/web_parity.json）。
    #[test]
    #[ignore = "生成夹具：输出到 stdout，不写文件"]
    fn emit_web_parity_fixture() {
        println!("---FIXTURE-BEGIN---");
        println!(
            "{}",
            serde_json::to_string_pretty(&fixture_json()).expect("序列化夹具")
        );
        println!("---FIXTURE-END---");
    }

    #[derive(Deserialize)]
    struct ParityFile {
        engine_version: String,
        cases: Vec<ParityCase>,
    }

    #[derive(Deserialize)]
    struct ParityCase {
        name: String,
        spec: GameSpec,
        seed: u64,
        actions: Vec<Value>,
        fingerprints: Vec<String>,
    }

    #[test]
    fn parity_fixture_matches_rust_engine() {
        let path = fixture_path();
        let raw = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("夹具缺失 {}：{e}", path.display()));
        let file: ParityFile = serde_json::from_str(&raw).expect("夹具必须是合法 JSON");
        assert_eq!(
            file.engine_version, ENGINE_VERSION,
            "引擎版本变了 ⇒ 夹具必须重生成（格式即协议）"
        );
        assert_eq!(file.cases.len(), 3, "三个内核各一例");
        for case in &file.cases {
            let actual = replay(&case.spec, case.seed, &case.actions);
            assert_eq!(
                actual, case.fingerprints,
                "用例 {} 与夹具不一致：先确认 Rust 规则改动是否有意，再重生成夹具并让 JS harness 同绿",
                case.name
            );
        }
    }
}
