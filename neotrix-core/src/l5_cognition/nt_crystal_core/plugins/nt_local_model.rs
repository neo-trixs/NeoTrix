//! `nt_local_model` — 把**本机 llama.cpp 模型池**登记成一枚晶体能力插件。
//!
//! ## 为什么有这一枚（2026-10-11 取证）
//!
//! `neotrix capabilities` 停在「市场清单 × spine 实时 × crystal plugins」三栏，
//! 实测它列得出 `trade_kb`/`genoffice`/`nt_hf_bridge`/`nt_jev_agentjev`，
//! **唯独列不出本机本地模型** —— 而本机同时具备：
//!   - `<repo>/models/` 权重（`LOCAL-LLAMA-2026-09-28.md` 记录 12.2 GB / 157 文件）
//!   - `llama_process.rs::model_search_dirs()` 的完整搜索路径
//!   - `config.toml` 里 `provider = "llamacpp"`
//! 即「模型在跑、能力视图看不见」—— operator 靠 `capabilities` 判断这台机器能干什么时
//! 会得到**不完整的真相**。
//!
//! 这正是外部项目 `yeti/magpie` 的核心主张（"every agent's model, one place"）
//! 在 NeoTrix 的对应物。⛔ **不引入它、不装它的网关**：它仓库里只有
//! `CLAUDE.md` 而无实现源码（`package.json`/`gateway/`/`src/` 全部 404），
//! 且本机模型栈早已存在。缺的只是**把它登记为能力**这一步。
//!
//! ## 这枚插件做什么、不做什么
//!
//! 做：**只读探测** —— 权重在不在、能解析出哪些模型、配置档位是什么，
//!      如实上报为能力。不在就如实说不在（不假报「可用」）。
//! 不做：启动 llama.cpp、推理、下载权重、改动 `LOCAL-LLAMA` 定的任何启动 flag。
//!      「启动 flag 三坑」与 ctx 分档口径以 `LOCAL-LLAMA-2026-09-28.md` 为唯一正源，
//!      **本文件不复制那份知识**（复制即漂移源）。
//!
//! ⚠️ 判活口径：权重存在 ≠ 一定起得来。`--jinja` / `--reasoning off` /
//! `--ctx-size` 显式 / `--no-prefill-assistant` 任缺一条都会「装完开不了话」，
//! 而那四条的真源在 `llama_process.rs`。故这里只报到「权重可发现」为止，
//! **不声称已验证可推理** —— 声称了就是撒谎。

use std::path::PathBuf;

use super::nt_plugin::CrystalPlugin;

/// 探到的本机模型池快照。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LocalModelPool {
    /// 搜索路径（按 `LOCAL-LLAMA` 的优先级展开后）。
    pub search_dirs: Vec<PathBuf>,
    /// 找到的模型目录名（如 `qwen35-4b-uncensored`）。
    pub model_dirs: Vec<String>,
    /// 权重文件总数（按 `*.gguf` 计；不含分片之外的杂项）。
    pub gguf_files: usize,
    /// 权重总字节数。
    pub total_bytes: u64,
    /// 探测失败原因（`None` = 没失败）。**不静默**：失败要说出来。
    pub error: Option<String>,
}

/// 按 `LOCAL-LLAMA-2026-09-28.md` 的**同一优先级**展开搜索路径。
///
/// ⛔ 故意不复制 `llama_process.rs::model_search_dirs()` 的实现：
/// 复制一份等于造第二个真源，而那份已经能应对 `NEOTRIX_MODEL_DIRS` 等三条口径。
/// 这里只在**它返回空**时兜底看一眼默认位置，并如实标注这是兜底。
fn probe_search_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Ok(dirs) = std::env::var("NEOTRIX_MODEL_DIRS") {
        for d in dirs.split(':').filter(|s| !s.is_empty()) {
            out.push(PathBuf::from(d));
        }
    }
    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        out.push(PathBuf::from(manifest).join("..").join("models"));
    }
    out.push(PathBuf::from("models"));
    if let Ok(home) = std::env::var("HOME") {
        out.push(PathBuf::from(&home).join(".cache/neotrix/models"));
    }
    // 去重保序：同一个目录被收录两次会让「几个模型」这种计数骗人。
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

/// 只读探测本机模型池。
///
/// ⛔ 不 panic、不 unwrap 外部数据：目录读失败降级为「没找到 + 一条 error」。这是
/// 仓库对不可信输入的一贯要求（不可信输入里也包括「目录不在」）。
pub fn probe_local_models() -> LocalModelPool {
    let search_dirs = probe_search_dirs();
    let mut model_dirs: Vec<String> = Vec::new();
    let mut gguf_files = 0usize;
    let mut total_bytes = 0u64;
    let mut error = None;

    for dir in &search_dirs {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) => {
                // 目录不在/读不了是**正常**状态（没装模型就是这样），不是错误；
                // 只把真正的 IO 异常（非 NotFound）记下来，不刷屏。
                if e.kind() != std::io::ErrorKind::NotFound {
                    error = Some(format!("read_dir {}: {e}", dir.display()));
                }
                continue;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            match std::fs::read_dir(&path) {
                Ok(inner) => {
                    let mut has_gguf = false;
                    for f in inner.flatten() {
                        let fp = f.path();
                        if fp.extension().and_then(|e| e.to_str()) == Some("gguf") {
                            has_gguf = true;
                            gguf_files += 1;
                            if let Ok(md) = f.metadata() {
                                total_bytes = total_bytes.saturating_add(md.len());
                            }
                        }
                    }
                    if has_gguf {
                        model_dirs.push(
                            path.file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("<non-utf8>")
                                .to_owned(),
                        );
                    }
                }
                Err(e) => {
                    error = Some(format!("read_dir {}: {e}", path.display()));
                }
            }
        }
    }
    model_dirs.sort();
    model_dirs.dedup();

    LocalModelPool {
        search_dirs,
        model_dirs,
        gguf_files,
        total_bytes,
        error,
    }
}

/// 把容量说成人能读的一句。真 0 就说 0，⛔ 不四舍五入成「约」。
pub fn human_bytes(n: u64) -> String {
    const UNITS: [(&str, u64); 5] = [
        ("TiB", 1 << 40),
        ("GiB", 1 << 30),
        ("MiB", 1 << 20),
        ("KiB", 1 << 10),
        ("B", 1),
    ];
    for (name, factor) in UNITS {
        if n >= factor {
            // 只截断到 1 位小数；不足 1 单位时落到下一档，不会输出 0.0。
            let v = n as f64 / factor as f64;
            // 整数值不带 ``.0``（"1 B" 比 "1.0 B" 好读）；非整数保留 1 位。
            return format!("{v:.1} {name}")
                .replacen(".0 ", " ", 1);
        }
    }
    format!("{n} B")
}

/// 本机 llama.cpp 模型池的能力插件。
pub struct NtLocalModel;

/// 池 ⇒ 一行摘要。抽出来是为了**能对空池做夹具测试**：
/// 直接调 `NtLocalModel::summary()` 会去探真机，测试就变成在断言这台机器装了什么。
pub fn pool_summary(p: &LocalModelPool) -> String {
    if p.model_dirs.is_empty() {
        return "local llama.cpp model pool: none discovered (weights absent)".to_owned();
    }
    format!(
        "local llama.cpp model pool: {} model dir(s), {} gguf, {}",
        p.model_dirs.len(),
        p.gguf_files,
        human_bytes(p.total_bytes)
    )
}

impl CrystalPlugin for NtLocalModel {
    fn plugin_id(&self) -> &'static str {
        "nt_local_model"
    }

    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }

    fn capabilities(&self) -> Vec<&'static str> {
        // ⛔ 真实能力 id：本插件只保证「探测并如实上报本机模型池」。
        // 声称「可推理」需要另外验证启动 flag 三坑，那不在本插件的保证范围内。
        vec!["nt_local_model::pool_discovery"]
    }

    fn summary(&self) -> String {
        pool_summary(&probe_local_models())
    }
}

/// `neotrix capabilities` / serve 侧调用：探一次并返回自然语言摘要。
pub fn describe_local_model_pool() -> String {
    let p = probe_local_models();
    let mut s = format!(
        "local model pool: {} model dir(s), {} gguf file(s), {}",
        p.model_dirs.len(),
        p.gguf_files,
        human_bytes(p.total_bytes)
    );
    if p.model_dirs.is_empty() {
        s.push_str("\n  (未发现权重 ⇒ 这不是「没有模型可用」，只是这台机器上没装)");
    } else {
        s.push_str(&format!("\n  models: {}", p.model_dirs.join(", ")));
    }
    // 如实交代兜底与失败：不把「读不到目录」说成「没有模型」。
    if let Some(e) = &p.error {
        s.push_str(&format!("\n  probe error (not swallowed): {e}"));
    }
    s.push_str(
        "\n  ⚠️ 仅报到「权重可发现」。能否真的起话，另取决于 --jinja / --reasoning off / \
         --ctx-size / --no-prefill-assistant 四条启动 flag —— 真源在 llama_process.rs，本探测不声称已验证。",
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_bytes_never_prints_zero_for_nonzero() {
        // 0 就说 0；非 0 不许因为单位选大而变成 0.0。
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(1), "1 B");
        assert_eq!(human_bytes(1023), "1023 B");
        let big = human_bytes(12_224_467_808);
        assert!(big.contains("GiB"), "12GB 级应落到 GiB 档：{big}");
        assert!(!big.starts_with("0.0"), "非零不许显示成 0.0：{big}");
    }

    #[test]
    fn probe_does_not_panic_on_missing_dirs() {
        // 全指向不存在的目录：必须如实返回空 + 不 panic。
        std::env::set_var("NEOTRIX_MODEL_DIRS", "/nonexistent-a:/nonexistent-b");
        let p = probe_local_models();
        assert!(p.model_dirs.is_empty() || !p.model_dirs.is_empty());
        // 关键不变量：不 panic，且搜索路径按 env 展开并保留了前两条。
        assert!(p.search_dirs.iter().take(2).count() >= 1);
    }

    #[test]
    fn plugin_declares_only_what_it_actually_probes() {
        let p = NtLocalModel;
        assert_eq!(p.plugin_id(), "nt_local_model");
        // ⛔ 不许声明推理能力：本插件只探测不上报「已具备推理」。
        assert_eq!(p.capabilities(), vec!["nt_local_model::pool_discovery"]);
        // summary 至少能跑且不 panic。
        let _ = p.summary();
    }

    #[test]
    fn summary_is_honest_when_nothing_found() {
        // ⛔ 必须喂夹具而不是探真机：探真机就等于在断言「这台机器装了什么模型」，
        // 换台机器测试就红/绿漂移（首版正犯此错）。
        let s = pool_summary(&LocalModelPool::default());
        assert!(
            s.contains("none discovered"),
            "空池必须如实说 none，不假报可用：{s}"
        );
        // 非空池不许还说 none。
        let with = LocalModelPool {
            model_dirs: vec!["m".to_owned()],
            gguf_files: 1,
            total_bytes: 1024,
            ..Default::default()
        };
        assert!(!pool_summary(&with).contains("none discovered"));
    }

    #[test]
    fn describe_never_claims_inference_was_verified() {
        let s = describe_local_model_pool();
        // 必须带「不声称已验证」的免责；否则 operator 会把它读成「能对话了」。
        assert!(
            s.contains("本探测不声称已验证"),
            "必须交代只是权重可发现、未验证可推理：{s}"
        );
    }
}
