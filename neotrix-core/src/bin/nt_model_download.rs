#![forbid(unsafe_code)]
//! `nt-model-download` — 模型权重下载（`DownloadEngine` 的 R-P79 生产接线）。
//!
//! 为什么要有这个二进制：
//! - 仓内唯一的生产下载引擎是 `l1_action::nt_media::DownloadEngine`
//!  （HF 自适应镜像 + 分块并行 + `.done` 续传 + 磁盘预检，见 `streaming/engine.rs`）。
//! - 此前模型权重靠手敲 `curl` 拉（`WEIGHTS-INVENTORY-2026-09-28.md` 的来源表即手工下载），
//!   引擎与权重链路零相交 ⇒ “下载插件”长期处于未接线态。
//! - 本二进制把引擎接到权重链路上：`HF resolve URL → DownloadTask → DownloadEngine →
//!   落盘 models/ → 可选 LFS oid（= 内容 SHA-256）校验`。
//!
//! 用法：
//! ```text
//! nt-model-download --preset qwen35-9b-q4km [--out models/qwen35-9b-uncensored]
//! nt-model-download --repo OWNER/NAME --file a.gguf [--sha256 <lfs-oid>] --out models/xxx
//! nt-model-download --help
//! ```
//!
//! 退出码：0 全成 / 1 下载或校验失败 / 2 用法错。
//! 幂等：已存在且 `.done` 标记完整即跳过（引擎 `is_done` 口径）；`--force` 删 `.done` 重下。

use std::path::{Path, PathBuf};

use neotrix::l1_action::nt_media::{done_marker_path, DownloadConfig, DownloadEngine, DownloadStatus, DownloadTask};

// ── 9B 预设（2026-10-15 实测 HF tree 口径） ──

const PRESET_NAME: &str = "qwen35-9b-q4km";
const PRESET_REPO: &str = "HauhauCS/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive";
const PRESET_REVISION: &str = "main";
const PRESET_OUT_DIR: &str = "models/qwen35-9b-uncensored";
const PRESET_Q4KM: &str = "Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-Q4_K_M.gguf";
const PRESET_Q4KM_SHA256: &str =
    "2ca636d9e81d3d23ca9b60c234fe185d30ec082eeba69ce770fdb0c76559a4f5";
const PRESET_Q4KM_SIZE: u64 = 5_627_044_224;
const PRESET_MMPROJ: &str = "mmproj-Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-BF16.gguf";
const PRESET_MMPROJ_SHA256: &str =
    "05f662501f8bd45607b079723a3e238a4e888fd085a10a53f4057a0e250f6934";
const PRESET_MMPROJ_SIZE: u64 = 921_704_448;

/// 单文件任务（`expected_sha256` 为上游 LFS oid = 内容 SHA-256；空即不校验）。
#[derive(Debug, Clone)]
pub struct FileJob {
    pub filename: String,
    pub expected_sha256: String,
    pub size: u64,
}

/// HF resolve 地址（与引擎 `is_huggingface_url` + `resolve_mirror` 同口径）。
pub fn hf_resolve_url(repo: &str, revision: &str, file: &str) -> String {
    format!(
        "https://huggingface.co/{}/resolve/{}/{}",
        repo.trim().trim_matches('/'),
        revision.trim(),
        file.trim()
    )
}

/// 9B Q4_K_M 预设：权重 + mmproj（顺序即下载顺序：先大权重后投影）。
pub fn preset_9b_q4km(out_dir: &str) -> (String, String, PathBuf, Vec<FileJob>) {
    let out = if out_dir.trim().is_empty() {
        PRESET_OUT_DIR.to_string()
    } else {
        out_dir.trim().to_string()
    };
    (
        PRESET_REPO.to_string(),
        PRESET_REVISION.to_string(),
        PathBuf::from(out),
        vec![
            FileJob {
                filename: PRESET_Q4KM.to_string(),
                expected_sha256: PRESET_Q4KM_SHA256.to_string(),
                size: PRESET_Q4KM_SIZE,
            },
            FileJob {
                filename: PRESET_MMPROJ.to_string(),
                expected_sha256: PRESET_MMPROJ_SHA256.to_string(),
                size: PRESET_MMPROJ_SIZE,
            },
        ],
    )
}

struct Args {
    repo: String,
    revision: String,
    out: PathBuf,
    jobs: Vec<FileJob>,
    force: bool,
    /// 每文件分块并发。小文件用 1 可避开 HF resolver 限流
    /// （2026-10-26 实测：默认 16 路并发下大文件多次在第 12 块被 `network error` 打断，
    /// 降到 1 后再下即通过 sha256 校验）。
    concurrency: usize,
}

fn usage() -> &'static str {
    "用法: nt-model-download --preset qwen35-9b-q4km [--out DIR] [--force] [--concurrency N]\n\
     或: nt-model-download --repo OWNER/NAME --file F.gguf [--sha256 OID] [--revision main] --out DIR [--force] [--concurrency N]"
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut preset = String::new();
    let mut repo = String::new();
    let mut revision = PRESET_REVISION.to_string();
    let mut out = String::new();
    let mut files: Vec<String> = Vec::new();
    let mut shas: Vec<String> = Vec::new();
    let mut force = false;
    let mut concurrency = 16usize;
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--help" | "-h" => return Err(usage().to_string()),
            "--preset" => {
                i += 1;
                preset = argv.get(i).ok_or_else(|| "--preset 缺参数".to_string())?.clone();
            }
            "--repo" => {
                i += 1;
                repo = argv.get(i).ok_or_else(|| "--repo 缺参数".to_string())?.clone();
            }
            "--revision" => {
                i += 1;
                revision = argv.get(i).ok_or_else(|| "--revision 缺参数".to_string())?.clone();
            }
            "--out" => {
                i += 1;
                out = argv.get(i).ok_or_else(|| "--out 缺参数".to_string())?.clone();
            }
            "--file" => {
                i += 1;
                files.push(argv.get(i).ok_or_else(|| "--file 缺参数".to_string())?.clone());
            }
            "--sha256" => {
                i += 1;
                shas.push(argv.get(i).ok_or_else(|| "--sha256 缺参数".to_string())?.clone());
            }
            "--force" => force = true,
            "--concurrency" => {
                i += 1;
                concurrency = argv
                    .get(i)
                    .ok_or_else(|| "--concurrency 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--concurrency 必须是正整数".to_string())?;
                if concurrency == 0 || concurrency > 64 {
                    return Err("--concurrency 取值 1..=64".to_string());
                }
            }
            other => return Err(format!("未知参数 {other}\n{usage}", usage = usage())),
        }
        i += 1;
    }
    if !preset.is_empty() {
        if preset != PRESET_NAME {
            return Err(format!("未知预设 {preset}（仅支持 {PRESET_NAME}）"));
        }
        let (r, rev, o, jobs) = preset_9b_q4km(if out.is_empty() { PRESET_OUT_DIR } else { &out });
        return Ok(Args { repo: r, revision: rev, out: o, jobs, force, concurrency });
    }
    if repo.trim().is_empty() || files.is_empty() || out.trim().is_empty() {
        return Err(usage().to_string());
    }
    if !shas.is_empty() && shas.len() != files.len() {
        return Err("--sha256 个数必须与 --file 一一对应（或都不给）".to_string());
    }
    let jobs = files
        .into_iter()
        .enumerate()
        .map(|(idx, f)| FileJob {
            filename: f,
            expected_sha256: shas.get(idx).cloned().unwrap_or_default(),
            size: 0,
        })
        .collect();
    Ok(Args { repo, revision, out: PathBuf::from(out), jobs, force, concurrency })
}

/// 落点：`--out` 是目录则 `join(文件名)`；是 `.gguf` 文件则直用（仅单文件模式）。
fn dest_for(out: &Path, job: &FileJob, multi: bool) -> PathBuf {
    if multi || !out.extension().is_some_and(|e| e == "gguf") {
        out.join(&job.filename)
    } else {
        out.to_path_buf()
    }
}

#[tokio::main]
async fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let args = match parse_args(&argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if let Err(e) = std::fs::create_dir_all(&args.out) {
        eprintln!("建输出目录失败 {}: {e}", args.out.display());
        std::process::exit(1);
    }
    // `--force` 语义：删权重本体 + `.done` 标记，下次必走完整下载（2026-10-15 修正：
    // 曾只删标记不删权重，但引擎对满长文件信任长度直接返回 ⇒ force 形同虚设）。
    let mut dl_config = DownloadConfig::default();
    dl_config.max_concurrent = args.concurrency;
    let engine = DownloadEngine::new(dl_config);
    let multi = args.jobs.len() > 1;
    let mut ok = 0usize;
    let mut fail = 0usize;
    for job in &args.jobs {
        let url = hf_resolve_url(&args.repo, &args.revision, &job.filename);
        let dest = dest_for(&args.out, job, multi);
        if args.force {
            // 真重下：删权重本体 + 新口径标记 + 旧口径残留（迁移期两种都清）。
            // 只删标记不删权重的话，满长文件会被信任长度直接跳过（2026-10-15 修正）。
            let _ = std::fs::remove_file(&dest);
            let _ = std::fs::remove_file(done_marker_path(&dest));
            let _ = std::fs::remove_file(dest.with_extension("done"));
        }
        println!("[nt-model-download] {} -> {}", url, dest.display());
        let task = DownloadTask::new(url.clone(), &dest);
        match engine.download(&task).await {
            DownloadStatus::Completed { elapsed_secs, size_mb } => {
                println!(
                    "[nt-model-download] 完成 {} ({:.1}MB, {:.0}s)",
                    job.filename, size_mb, elapsed_secs
                );
            }
            DownloadStatus::Failed(e) => {
                eprintln!("[nt-model-download] 下载失败 {}: {e}", job.filename);
                fail += 1;
                continue;
            }
            DownloadStatus::Cancelled => {
                eprintln!("[nt-model-download] 已取消 {}", job.filename);
                fail += 1;
                continue;
            }
            _ => {}
        }
        if !job.expected_sha256.trim().is_empty() {
            match neotrix::l1_action::nt_media::verify_sha256(&dest, &job.expected_sha256).await {
                Ok(true) => {
                    println!("[nt-model-download] 校验通过 {} (LFS oid 一致)", job.filename);
                    ok += 1;
                }
                Ok(false) => {
                    eprintln!(
                        "[nt-model-download] 校验不符 {}：本地 SHA-256 ≠ 上游 LFS oid {}",
                        job.filename, job.expected_sha256
                    );
                    fail += 1;
                }
                Err(e) => {
                    eprintln!("[nt-model-download] 校验读失败 {}: {e}", job.filename);
                    fail += 1;
                }
            }
        } else {
            ok += 1;
        }
    }
    println!("[nt-model-download] 成 {ok} / 败 {fail}，落点 {}", args.out.display());
    if fail > 0 {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv_of(items: &[&str]) -> Vec<String> {
        std::iter::once("nt-model-download")
            .chain(items.iter().copied())
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn test_hf_resolve_url_shape() {
        let u = hf_resolve_url("HauhauCS/Qwen3.5-9B-X", "main", "a.gguf");
        assert_eq!(u, "https://huggingface.co/HauhauCS/Qwen3.5-9B-X/resolve/main/a.gguf");
    }

    #[test]
    fn test_preset_has_weight_then_mmproj() {
        let (repo, rev, out, jobs) = preset_9b_q4km("");
        assert_eq!(repo, PRESET_REPO);
        assert_eq!(rev, "main");
        assert_eq!(out, PathBuf::from(PRESET_OUT_DIR));
        assert_eq!(jobs.len(), 2);
        assert!(jobs[0].filename.contains("Q4_K_M"));
        assert!(jobs[0].filename.contains("9B"));
        assert!(jobs[1].filename.starts_with("mmproj-"));
        assert_eq!(jobs[0].expected_sha256, PRESET_Q4KM_SHA256);
        assert_eq!(jobs[1].expected_sha256, PRESET_MMPROJ_SHA256);
    }

    #[test]
    fn test_parse_preset_defaults_and_out_override() {
        let a = parse_args(&argv_of(&["--preset", "qwen35-9b-q4km"])).unwrap();
        assert_eq!(a.repo, PRESET_REPO);
        assert_eq!(a.jobs.len(), 2);
        let b = parse_args(&argv_of(&["--preset", "qwen35-9b-q4km", "--out", "models/x"])).unwrap();
        assert_eq!(b.out, PathBuf::from("models/x"));
    }

    #[test]
    fn test_parse_rejects_unknown_preset_and_mismatched_sha() {
        assert!(parse_args(&argv_of(&["--preset", "nope"])).is_err());
        assert!(parse_args(&argv_of(&[
            "--repo", "o/n", "--file", "a.gguf", "--file", "b.gguf",
            "--sha256", "abc", "--out", "models/x",
        ]))
        .is_err());
        assert!(parse_args(&argv_of(&[])).is_err());
    }

    #[test]
    fn test_dest_for_dir_vs_file() {
        let job = FileJob { filename: "a.gguf".into(), expected_sha256: String::new(), size: 0 };
        assert_eq!(
            dest_for(Path::new("models/x"), &job, true),
            PathBuf::from("models/x/a.gguf")
        );
        // 单文件且 out 本身是 .gguf 路径 → 直用。
        assert_eq!(
            dest_for(Path::new("models/x/a.gguf"), &job, false),
            PathBuf::from("models/x/a.gguf")
        );
    }

    #[test]
    fn test_parse_concurrency_bounds_and_default() {
        let base = ["--repo", "o/n", "--file", "a.gguf", "--out", "models/x"];
        let default = parse_args(&argv_of(&base)).unwrap();
        assert_eq!(default.concurrency, 16, "缺省沿用引擎默认并发");

        let single = parse_args(&argv_of(&[&base[..], &["--concurrency", "1"]].concat())).unwrap();
        assert_eq!(single.concurrency, 1);

        // 0 与超上限是用法错误，不是「悄悄夹到边界」（否则限流规避会失效而不报）。
        assert!(parse_args(&argv_of(&[&base[..], &["--concurrency", "0"]].concat())).is_err());
        assert!(parse_args(&argv_of(&[&base[..], &["--concurrency", "65"]].concat())).is_err());
        assert!(parse_args(&argv_of(&[&base[..], &["--concurrency", "x"]].concat())).is_err());
        assert!(parse_args(&argv_of(&[&base[..], &["--concurrency"]].concat())).is_err());
    }
}
