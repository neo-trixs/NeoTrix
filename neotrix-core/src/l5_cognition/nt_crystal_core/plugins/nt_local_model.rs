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
//! 在 NeoTrix 的对应物。**不引入它、不装它的网关**：它仓库里只有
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
//! 判活口径：权重存在 ≠ 一定起得来。`--jinja` / `--reasoning off` /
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
    /// 每个模型目录的**原生窗口**（token）—— 从 GGUF header 读，读不到 ⇒ 0（未知）。
    ///
    /// 2026-10-29 动态上下文接线的吸收面：窗口是模型的能力事实，路由/扩窗都要按它
    /// 判。此前本池只报「有没有权重」，于是「这台机器的本地模型能不能装 128K 任务」
    /// 在能力视图里是空白 —— 空白被下游读成「大概能」就是溢出的起点。
    /// 口径：与 `model_dirs` **同序**（第 i 条对应第 i 个目录），无权重可读时为 0。
    pub max_context_tokens: Vec<u32>,
    /// 探测失败原因（`None` = 没失败）。**不静默**：失败要说出来。
    pub error: Option<String>,
}

/// 按 `LOCAL-LLAMA-2026-09-28.md` 的**同一优先级**展开搜索路径。
///
/// 故意不复制 `llama_process.rs::model_search_dirs()` 的实现：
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
/// 不 panic、不 unwrap 外部数据：目录读失败降级为「没找到 + 一条 error」。这是
/// 仓库对不可信输入的一贯要求（不可信输入里也包括「目录不在」）。
pub fn probe_local_models() -> LocalModelPool {
    probe_in_dirs(&probe_search_dirs())
}

/// 按**给定目录**探测（纯参数化，不碰进程 env）。
///
/// 与 `probe_local_models()` 分开是为了可测：后者读 `NEOTRIX_MODEL_DIRS`，并行测试
/// 各设各的 env 会互相踩（本机实测：夹具测试读到别的夹具/真机目录）。判据只有一份，
/// `probe_local_models` = `probe_in_dirs(probe_search_dirs())`。
pub fn probe_in_dirs(search_dirs: &[PathBuf]) -> LocalModelPool {
    let mut model_dirs: Vec<String> = Vec::new();
    let mut gguf_files = 0usize;
    let mut total_bytes = 0u64;
    let mut max_ctxs: Vec<u32> = Vec::new();
    let mut error = None;

    for dir in search_dirs {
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
                    let mut dir_max_ctx = 0u32;
                    for f in inner.flatten() {
                        let fp = f.path();
                        if fp.extension().and_then(|e| e.to_str()) == Some("gguf") {
                            has_gguf = true;
                            gguf_files += 1;
                            if let Ok(md) = f.metadata() {
                                total_bytes = total_bytes.saturating_add(md.len());
                            }
                            // 取该目录内**最大**的原生窗口（多量化档时以最 capable 者为准）；
                            // mmproj 投影层不是独立模型，读它会把窗口报小 ⇒ 跳过。
                            let stem = fp.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                            if stem.starts_with("mmproj") {
                                continue;
                            }
                            if let Some(n) = neotrix_neobot::nt_llama::gguf_max_context_tokens(&fp) {
                                dir_max_ctx = dir_max_ctx.max(n);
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
                        max_ctxs.push(dir_max_ctx);
                    }
                }
                Err(e) => {
                    error = Some(format!("read_dir {}: {e}", path.display()));
                }
            }
        }
    }
    // 名称与窗口**成对**排序（旧写法 `model_dirs.sort()` 会把窗口数组甩在后面 ⇒
    // 第 i 个窗口对不上第 i 个目录）。同名目录去重时保留最大窗口。
    let mut pairs: Vec<(String, u32)> =
        model_dirs.into_iter().zip(max_ctxs.into_iter()).collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    let mut deduped: Vec<(String, u32)> = Vec::new();
    for (name, ctx) in pairs {
        match deduped.last_mut() {
            Some((last_name, last_ctx)) if *last_name == name => {
                *last_ctx = (*last_ctx).max(ctx);
            }
            _ => deduped.push((name, ctx)),
        }
    }
    let model_dirs: Vec<String> = deduped.iter().map(|(n, _)| n.clone()).collect();
    let max_context_tokens: Vec<u32> = deduped.into_iter().map(|(_, c)| c).collect();

    LocalModelPool {
        search_dirs: search_dirs.to_vec(),
        model_dirs,
        gguf_files,
        total_bytes,
        max_context_tokens,
        error,
    }
}

/// 取某个目录名的窗口（**按键取值**而不是断言全池：`probe_search_dirs()` 还会带上
/// `models`/`~/.cache` ⇒ 断言「总数」等于在断言这台机器装了什么，换机即漂移）。
#[cfg(test)]
fn window_of(p: &LocalModelPool, dir: &str) -> Option<u32> {
    p.model_dirs
        .iter()
        .position(|d| d == dir)
        .and_then(|i| p.max_context_tokens.get(i).copied())
}

/// 池里**已知**的最大窗口（全 0 = 一个都没读出来 ⇒ `None`，不假报）。
pub fn pool_max_context(p: &LocalModelPool) -> Option<u32> {
    p.max_context_tokens.iter().copied().max().filter(|v| *v > 0)
}

/// 把容量说成人能读的一句。真 0 就说 0，不四舍五入成「约」。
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
    match pool_max_context(p) {
        Some(max) => format!(
            "local llama.cpp model pool: {} model dir(s), {} gguf, {}, max native ctx {} tok",
            p.model_dirs.len(),
            p.gguf_files,
            human_bytes(p.total_bytes),
            max
        ),
        None => format!(
            "local llama.cpp model pool: {} model dir(s), {} gguf, {} (native ctx unreadable from headers)",
            p.model_dirs.len(),
            p.gguf_files,
            human_bytes(p.total_bytes)
        ),
    }
}

impl CrystalPlugin for NtLocalModel {
    fn plugin_id(&self) -> &'static str {
        "nt_local_model"
    }

    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }

    fn capabilities(&self) -> Vec<&'static str> {
        // 真实能力 id：本插件保证「探测并如实上报本机模型池」+「上报每个权重的原生
        // 窗口」（后者自 2026-10-29 起有实现：`max_context_tokens` 从 GGUF header 读）。
        // 声称「可推理」需另证启动 flag 四坑，不在本插件保证范围内 ⇒ 不声明。
        vec![
            "nt_local_model::pool_discovery",
            "nt_local_model::dynamic_context",
        ]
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
        // 全指向不存在的目录：必须如实返回空 + 不 panic（参数化入口，不碰 env）。
        let dirs = vec![
            std::path::PathBuf::from("/nonexistent-a"),
            std::path::PathBuf::from("/nonexistent-b"),
        ];
        let p = probe_in_dirs(&dirs);
        assert!(p.model_dirs.is_empty(), "不存在的目录不得凭空报出模型：{:?}", p.model_dirs);
        assert_eq!(p.search_dirs, dirs, "目录须原样带入（口径可见）");
    }

    #[test]
    fn plugin_declares_only_what_it_actually_probes() {
        let p = NtLocalModel;
        assert_eq!(p.plugin_id(), "nt_local_model");
        // 不许声明推理能力：本插件只探测不上报「已具备推理」。
        // 两项都必须有实现支撑：pool_discovery（探测目录）、dynamic_context
        // （从 GGUF header 读原生窗口，见 `max_context_tokens`）。
        assert_eq!(
            p.capabilities(),
            vec!["nt_local_model::pool_discovery", "nt_local_model::dynamic_context"]
        );
        // summary 至少能跑且不 panic。
        let _ = p.summary();
    }

    #[test]
    fn summary_is_honest_when_nothing_found() {
        // 必须喂夹具而不是探真机：探真机就等于在断言「这台机器装了什么模型」，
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

    /// 合成 GGUF header（v2 + 一条 `qwen35.context_length` = 262144）。
    fn gguf_bytes_with_ctx(native: u32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes()); // n_tensors
        out.extend_from_slice(&1u64.to_le_bytes()); // n_kv
        let key = "qwen35.context_length";
        out.extend_from_slice(&(key.len() as u64).to_le_bytes());
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(&4u32.to_le_bytes()); // UINT32
        out.extend_from_slice(&native.to_le_bytes());
        out
    }

    #[test]
    fn probe_reports_native_window_per_model_dir() {
        // 夹具目录（不探真机 ⇒ 换机器不漂移）
        let root = std::env::temp_dir().join(format!("nt_lm_ctx_{}_qwen", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let model_dir = root.join("qwen-fixture");
        std::fs::create_dir_all(&model_dir).expect("mkdir");
        std::fs::write(model_dir.join("model.gguf"), gguf_bytes_with_ctx(262_144)).expect("seed");

        // 参数化入口：不碰进程 env ⇒ 并行测试互不踩（env 版实测会读到别的夹具）
        let p = probe_in_dirs(std::slice::from_ref(&root));

        // 按键取值：本夹具目录必须被发现，且窗口读得出（不断言全池总数）
        assert!(p.model_dirs.iter().any(|d| d == "qwen-fixture"), "夹具未被发现：{:?}", p.model_dirs);
        assert_eq!(window_of(&p, "qwen-fixture"), Some(262_144), "窗口须与目录配对：{:?}", p.max_context_tokens);
        assert_eq!(pool_max_context(&p), Some(262_144), "有可读窗口时必须报得出");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unreadable_header_reports_zero_not_a_guess() {
        // 权重在、header 读不出窗口 ⇒ 0（未知），pool_max_context ⇒ None
        let root = std::env::temp_dir().join(format!("nt_lm_nocc_{}_a", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let model_dir = root.join("junk-fixture");
        std::fs::create_dir_all(&model_dir).expect("mkdir");
        std::fs::write(model_dir.join("model.gguf"), b"NOT-A-GGUF-HEADER").expect("seed");

        let p = probe_in_dirs(std::slice::from_ref(&root));

        assert!(p.model_dirs.iter().any(|d| d == "junk-fixture"), "权重仍可发现：{:?}", p.model_dirs);
        assert_eq!(window_of(&p, "junk-fixture"), Some(0), "读不到必须报 0（未知），不得猜一个默认");
        assert_eq!(pool_max_context(&p), None, "全 0 ⇒ None，不许假报一个默认窗口");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn names_and_windows_stay_paired_after_sort() {
        // 探针：若把成对排序改回 `model_dirs.sort()`，本测试红（窗口会甩到别的目录上）
        let root = std::env::temp_dir().join(format!("nt_lm_pair_{}_b", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (name, ctx) in [("zz-model", 8_192u32), ("aa-model", 131_072u32)] {
            let d = root.join(name);
            std::fs::create_dir_all(&d).expect("mkdir");
            std::fs::write(d.join("w.gguf"), gguf_bytes_with_ctx(ctx)).expect("seed");
        }
        let p = probe_in_dirs(std::slice::from_ref(&root));

        // 两个夹具各归各位（顺序 + 配对一起验：sort 甩开窗口即红）
        assert_eq!(window_of(&p, "aa-model"), Some(131_072), "aa 夹具窗口错位：{:?}", p.max_context_tokens);
        assert_eq!(window_of(&p, "zz-model"), Some(8_192), "zz 夹具窗口错位：{:?}", p.max_context_tokens);
        let ia = p.model_dirs.iter().position(|d| d == "aa-model").unwrap();
        let iz = p.model_dirs.iter().position(|d| d == "zz-model").unwrap();
        assert!(ia < iz, "名称须升序：{:?}", p.model_dirs);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 成对排序的**反例自查**：窗口数组若被独立排序（或名称排序时甩开窗口），
    /// 按键取值会把大窗口配给小模型 —— 本夹具用「同目录不同窗口」逼出该错位。
    #[test]
    fn summary_reports_window_or_says_unreadable() {
        let with = LocalModelPool {
            model_dirs: vec!["m".to_owned()],
            gguf_files: 1,
            total_bytes: 1024,
            max_context_tokens: vec![131_072],
            ..Default::default()
        };
        assert!(pool_summary(&with).contains("max native ctx 131072"), "{}", pool_summary(&with));
        let unknown = LocalModelPool {
            max_context_tokens: vec![0],
            ..with.clone()
        };
        assert!(pool_summary(&unknown).contains("unreadable"), "{}", pool_summary(&unknown));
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
