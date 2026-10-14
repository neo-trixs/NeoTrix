//! # nt-crystal-crawl — 外网抓取 → `crawl_queue.jsonl`（F3-B 走法生产接线）
//!
//! ```text
//! nt-crystal-crawl <url>... [--file urls.txt] [--domain D] [--max-pages 20] [--max-chars 4000] [--delay-ms 1000]
//! ```
//!
//! - 取数只走**既有**原语 `nt_http::fetch_safe_http_with_retry`
//!   （SSRF guard + DNS pin + 重试，与 `NtHfBridge::fetch_rows` 同口径，不自造取数器）。
//! - 落盘只写**既有**队列表单 `{url,title,content,domain}`（`IngestionEngine` /
//!   `NtFileFetch` 零改动消费；队列表单即契约）。
//! - 礼貌：hosts 间 `--delay-ms` 休眠（默认 1000ms，可配 0..=10000）；失败只记
//!   本行统计，不掀翻整批（弹性与 task_fusion 同律）。
//! - 纯函数（标题抽取/脱标/截断）有单测；取网无单测（需真网，见 F1 式冒烟）。
//!
//! 退出码：0 全成 / 2 部分失败 / 1 用法错或全灭。

use std::time::Duration;

/// 缺省每页最大字符数（与 serve `web_fetch` 4000 字截断同口径）。
const DEFAULT_MAX_CHARS: usize = 4000;
/// 缺省页数上限。
const DEFAULT_MAX_PAGES: usize = 20;
/// 缺省 host 间礼貌间隔毫秒。
const DEFAULT_DELAY_MS: u64 = 1000;

struct Args {
    urls: Vec<String>,
    domain: String,
    max_pages: usize,
    max_chars: usize,
    delay_ms: u64,
}

fn usage() -> &'static str {
    "用法: nt-crystal-crawl <url>... [--file urls.txt] [--domain D] [--max-pages N] [--max-chars N] [--delay-ms N]\n\
     抓取 URL 正文并 append 到 ~/.neotrix/crawl_queue.jsonl（{url,title,content,domain}）。"
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut urls: Vec<String> = Vec::new();
    let mut domain = "external".to_string();
    let mut max_pages = DEFAULT_MAX_PAGES;
    let mut max_chars = DEFAULT_MAX_CHARS;
    let mut delay_ms = DEFAULT_DELAY_MS;
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--help" | "-h" => return Err(usage().to_string()),
            "--file" => {
                i += 1;
                let path = argv.get(i).ok_or_else(|| "--file 缺参数".to_string())?;
                let text =
                    std::fs::read_to_string(path).map_err(|e| format!("读 URL 文件失败：{e}"))?;
                for line in text.lines() {
                    let t = line.trim();
                    if t.is_empty() || t.starts_with('#') {
                        continue;
                    }
                    urls.push(t.to_string());
                }
            }
            "--domain" => {
                i += 1;
                let d = argv.get(i).ok_or_else(|| "--domain 缺参数".to_string())?;
                if !d.trim().is_empty() {
                    domain = d.trim().to_string();
                }
            }
            "--max-pages" => {
                i += 1;
                max_pages = argv
                    .get(i)
                    .ok_or_else(|| "--max-pages 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--max-pages 不是数字".to_string())?
                    .clamp(1, 100);
            }
            "--max-chars" => {
                i += 1;
                max_chars = argv
                    .get(i)
                    .ok_or_else(|| "--max-chars 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--max-chars 不是数字".to_string())?
                    .clamp(500, 20000);
            }
            "--delay-ms" => {
                i += 1;
                delay_ms = argv
                    .get(i)
                    .ok_or_else(|| "--delay-ms 缺参数".to_string())?
                    .parse::<u64>()
                    .map_err(|_| "--delay-ms 不是数字".to_string())?
                    .min(10000);
            }
            other if other.starts_with('-') => {
                return Err(format!("未知参数 {other}\n{usage}", usage = usage()));
            }
            positional => urls.push(positional.to_string()),
        }
        i += 1;
    }
    // 去重保序（同 URL 只抓一次）。
    let mut seen = std::collections::HashSet::new();
    urls.retain(|u| seen.insert(u.clone()));
    if urls.is_empty() {
        return Err(usage().to_string());
    }
    Ok(Args {
        urls,
        domain,
        max_pages,
        max_chars,
        delay_ms,
    })
}

/// 抽 `<title>`（大小写不敏感；缺失/空即空串，调用方回退 URL）。
/// 纯函数（可测，不碰网）。
pub fn extract_title(html: &str) -> String {
    let low = html.to_lowercase();
    let start_tag = "<title";
    let Some(s) = low.find(start_tag) else {
        return String::new();
    };
    let rest = &low[s..];
    let Some(gt) = rest.find('>') else {
        return String::new();
    };
    let after = &html[s + gt + 1..];
    let low_after = &low[s + gt + 1..];
    let Some(end) = low_after.find("</title>") else {
        return String::new();
    };
    after[..end].trim().to_string()
}

/// HTML → 纯文本：先删 `<script>/<style>` 整块，再剥标签，解最小实体集，压空白，截断。
/// 纯函数（可测）。实体只解 `&amp; &lt; &gt; &quot; &#39; &nbsp;`（记忆用途足够；
/// 全量解码是新依赖，不值得）。
pub fn html_to_text(html: &str, cap: usize) -> String {
    let no_script = strip_blocks(html, "script");
    let no_style = strip_blocks(&no_script, "style");
    let mut text = String::with_capacity(no_style.len().min(8192));
    let mut in_tag = false;
    for c in no_style.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    let decoded = text
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    let collapsed: String = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = collapsed.trim();
    if t.chars().count() <= cap.max(1) {
        return t.to_string();
    }
    t.chars().take(cap.max(1)).collect()
}

/// 删整块 `<tag ...>...</tag>`（大小写不敏感；无闭合即删到尾）。
fn strip_blocks(html: &str, tag: &str) -> String {
    let low = html.to_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(html.len());
    let mut rest_h = html;
    let mut rest_l = low.as_str();
    loop {
        let Some(s) = rest_l.find(open.as_str()) else {
            out.push_str(rest_h);
            break;
        };
        out.push_str(&rest_h[..s]);
        let after_open = &rest_l[s..];
        let Some(e) = after_open.find(close.as_str()) else {
            break;
        };
        let skip = s + e + close.len();
        rest_h = &rest_h[skip..];
        rest_l = &rest_l[skip..];
    }
    out
}

/// 组 crawl 队行（与 `IngestionEngine::ingest_crawl_queue` 消费键对齐：
/// `url/title/content/domain`，缺一即被消费方跳过）。
/// 纯函数（可测）。
pub fn crawl_line(url: &str, title: &str, content: &str, domain: &str) -> String {
    serde_json::json!({
        "url": url,
        "title": title,
        "content": content,
        "domain": if domain.trim().is_empty() { "external" } else { domain.trim() },
    })
    .to_string()
}

fn queue_path() -> std::path::PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".neotrix")
        .join("crawl_queue.jsonl")
}

fn append_line(path: &std::path::Path, line: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建队失败：{e}"))?;
    }
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("开队失败：{e}"))?;
    writeln!(f, "{line}").map_err(|e| format!("写队失败：{e}"))?;
    Ok(())
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", usage());
        std::process::exit(0);
    }
    let args = match parse_args(&argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    let path = queue_path();
    let mut ok = 0usize;
    let mut fail = 0usize;
    for (i, url) in args.urls.iter().take(args.max_pages).enumerate() {
        if i > 0 && args.delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(args.delay_ms));
        }
        let body = match neotrix::l4_emotion::nt_memory::nt_memory_kb::nt_http::fetch_safe_http_with_retry(
            url,
        ) {
            Ok((b, _host)) => b,
            Err(e) => {
                eprintln!("[{i}] 取失败 {url}：{e}");
                fail += 1;
                continue;
            }
        };
        let title = {
            let t = extract_title(&body);
            if t.is_empty() {
                url.clone()
            } else {
                t
            }
        };
        let content = html_to_text(&body, args.max_chars);
        if content.trim().is_empty() {
            eprintln!("[{i}] 空正文跳过 {url}");
            fail += 1;
            continue;
        }
        let line = crawl_line(url, &title, &content, &args.domain);
        match append_line(&path, &line) {
            Ok(()) => {
                println!("[{i}] 入队 {url}（{}字）", content.chars().count());
                ok += 1;
            }
            Err(e) => {
                eprintln!("[{i}] 写队失败 {url}：{e}");
                fail += 1;
            }
        }
    }
    println!("抓取完毕：成 {ok} / 败 {fail}，队列 {}", path.display());
    std::process::exit(if fail == 0 {
        0
    } else if ok > 0 {
        2
    } else {
        1
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv_of(items: &[&str]) -> Vec<String> {
        std::iter::once("nt-crystal-crawl")
            .chain(items.iter().copied())
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn test_parse_urls_and_flags() {
        let a = parse_args(&argv_of(&[
            "https://a.example/x",
            "https://a.example/x",
            "https://b.example/y",
            "--domain",
            "hf-test",
            "--max-pages",
            "5",
            "--max-chars",
            "1000",
            "--delay-ms",
            "0",
        ]))
        .unwrap();
        // 去重保序：重复 URL 只留首个。
        assert_eq!(a.urls, vec!["https://a.example/x", "https://b.example/y"]);
        assert_eq!(a.domain, "hf-test");
        assert_eq!(a.max_pages, 5);
        assert_eq!(a.max_chars, 1000);
        assert_eq!(a.delay_ms, 0);
    }

    #[test]
    fn test_parse_rejects_empty_unknown_and_bad_number() {
        assert!(parse_args(&argv_of(&[])).is_err());
        assert!(parse_args(&argv_of(&["--nope"])).is_err());
        assert!(parse_args(&argv_of(&["--max-pages", "x"])).is_err());
        // 钳位：0→1，超大→100。
        let a = parse_args(&argv_of(&["https://a.example/", "--max-pages", "0"])).unwrap();
        assert_eq!(a.max_pages, 1);
        let b = parse_args(&argv_of(&["https://a.example/", "--max-pages", "9999"])).unwrap();
        assert_eq!(b.max_pages, 100);
    }

    #[test]
    fn test_parse_file_reads_urls_skips_blanks_comments() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("urls.txt");
        std::fs::write(&p, "https://a.example/1\n\n# 注释\n  https://b.example/2  \n").unwrap();
        let argv = vec![
            "nt-crystal-crawl".to_string(),
            "--file".to_string(),
            p.to_string_lossy().into_owned(),
        ];
        let a = parse_args(&argv).unwrap();
        assert_eq!(a.urls, vec!["https://a.example/1", "https://b.example/2"]);
        assert!(parse_args(&argv_of(&["--file", "/nonexistent-nt-xyz/urls.txt"])).is_err());
    }

    #[test]
    fn test_extract_title_shapes() {
        assert_eq!(
            extract_title("<html><head><TITLE>大标题甲</TITLE></head></html>"),
            "大标题甲"
        );
        assert!(extract_title("<p>无标题正文</p>").is_empty());
        assert!(extract_title("<title>未闭合").is_empty());
        assert_eq!(extract_title("<title>  两端空白  </title>"), "两端空白");
    }

    #[test]
    fn test_html_to_text_strips_script_style_tags_entities() {
        let html = "<html><head><style>.a{color:red}</style></head><body>\
            <script>var x = 1 < 2;</script><h1>标题甲</h1><p>a&nbsp;&amp;&nbsp;b</p></body></html>";
        let t = html_to_text(html, 4000);
        assert!(t.contains("标题甲"));
        assert!(t.contains("a & b"));
        assert!(!t.contains("var x"));
        assert!(!t.contains("color:red"));
        assert!(!t.contains('<') && !t.contains('>'));
    }

    #[test]
    fn test_html_to_text_truncates_by_chars() {
        let t = html_to_text("<p>甲乙丙丁戊己庚辛壬癸</p>", 4);
        assert_eq!(t, "甲乙丙丁");
        assert!(html_to_text("   ", 4000).is_empty());
    }

    #[test]
    fn test_crawl_line_matches_consumer_schema() {
        // 消费方 `ingest_crawl_queue` 读的四个键必须全在，否则该行被静默跳过。
        let line = crawl_line("https://a.example/x", "题", "正文内容足够", "hf-test");
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v.get("url").and_then(|x| x.as_str()), Some("https://a.example/x"));
        assert_eq!(v.get("title").and_then(|x| x.as_str()), Some("题"));
        assert!(!v
            .get("content")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .is_empty());
        assert_eq!(v.get("domain").and_then(|x| x.as_str()), Some("hf-test"));
        // 空 domain 回退 external（消费方 `unwrap_or("external")` 同口径）。
        let line2 = crawl_line("u", "t", "c", "  ");
        let v2: serde_json::Value = serde_json::from_str(&line2).unwrap();
        assert_eq!(v2.get("domain").and_then(|x| x.as_str()), Some("external"));
    }
}
