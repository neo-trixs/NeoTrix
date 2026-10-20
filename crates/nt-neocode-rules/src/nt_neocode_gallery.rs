//! # nt_neocode_gallery —— 会话图廊状态机（I6 纯部）
//!
//! ## 吸收来源
//!
//! dsh-TUI 图片簇 I6 行（`TASKLIST-NEOCODE-TUI-IMAGE-FUSION-2026-10-15.md`
//! :109，MIT，零逐字复制）：「画廊（转录按消息序、草稿按 token 序、永不预取
//! 未访图、caret-peek 点导航升级 modal 不改稿、stale job 取消）」。
//!
//! ## 熔炼判断（五性质映射，含如实偏离）
//!
//! | 性质 | 本模块实现 | 偏离（待上游接线） |
//! |---|---|---|
//! | 转录按消息序 | [`collect_line_items`]：实录行扫，`ord`＝行序（≈消息序） | 结构化 `TranscriptItem.image` 待 I7；本版从行文本提引用 |
//! | 草稿按 token 序 | [`refs_in_text`]：字符序即 token 序 | `[Image #N]` 附件表待 I2；无表 ⇒ 只认路径形（token 形仍由 I4 关键反例锁为「文本」） |
//! | 永不预取未访图 | 结构：只有 `current()` 被读取；[`Gallery`] 不触 I/O | — |
//! | caret-peek 点导航升级 modal 不改稿 | [`ref_at`] 定位引用；升级＝模态卡（App 层）不动 `input` | peek 锚区＝中部浮层（token 屏幕坐标待 I2 指针语义） |
//! | stale job 取消 | 单选即发：未选中项永不发射；未发射 id 不排队删除（App 层守卫） | 异步缩略图队列（I3）建成后换真取消 |
//!
//! 排序合并（[`merge_items`]）：Draft（token 序）→ Transcript（行序）→
//! Session（打开序），按路径去重（首现胜）；容量上限 [`SESSION_CAP`]。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 会话图史容量上限（丢最旧；`ord` 单调不回卷）。
pub const SESSION_CAP: usize = 256;

/// 图像扩展名白名单（小写比较；真种校验归执行面魔数）。
const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];

/// 图源。判别值升序即合并序（Draft 0 ＜ Transcript 1 ＜ Session 2）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GallerySource {
    /// 草稿输入里的引用（token 序）。
    Draft,
    /// 实录行里的引用（消息序）。
    Transcript,
    /// 本会话打开过的图（打开序）。
    Session,
}

impl GallerySource {
    /// 短标签（列表显示用）。
    pub fn label(self) -> &'static str {
        match self {
            GallerySource::Draft => "draft",
            GallerySource::Transcript => "history",
            GallerySource::Session => "session",
        }
    }
}

/// 图项：源＋源内序＋路径原文。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GalleryItem {
    pub source: GallerySource,
    pub ord: u32,
    pub path: String,
}

/// 文本内引用位置（**字符**下标，半开区间 `[start, end)`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageRef {
    pub start: usize,
    pub end: usize,
}

/// 分隔符（词界）：空白＋半角标点＋全角标点。
///
/// 刻意**不含** `.`/`-`/`_`/`/`/`#`/`~`（路径与 token 成分）。
fn is_separator(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            ',' | ';' | ':'
                | '!'
                | '?'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '<'
                | '>'
                | '"'
                | '\''
                | '`'
                | '|'
                | '…'
                | '—'
                | '–'
                | '，'
                | '。'
                | '；'
                | '：'
                | '！'
                | '？'
                | '、'
                | '（'
                | '）'
                | '【'
                | '】'
                | '「'
                | '」'
                | '『'
                | '』'
                | '《'
                | '》'
                | '“'
                | '”'
                | '‘'
                | '’'
        )
}

/// Windows 盘符冒号（`C:\...` / `C:/...`）是**路径成分**，不是词界。
///
/// ⛔ 只用 `is_separator(':')` 会把 `C:\dir\a.png` 切成 `C` + `\dir\a.png`，
/// 后者按当前盘根解析 ⇒ 引用失效（run-76 实测：Windows 上 7 条 TUI 画廊/peek 测试红）。
/// 判据收紧到「token 首字符＝ ASCII 字母 + 紧随 `:` + 其后是路径分隔符」，
/// 避免把普通 `注意:foo.png` 这类中文冒号语境并进同一 token。
fn is_drive_colon(chars: &[char], i: usize, tok_start: usize) -> bool {
    chars[i] == ':'
        && i == tok_start + 1
        && chars[tok_start].is_ascii_alphabetic()
        && i + 1 < chars.len()
        && matches!(chars[i + 1], '\\' | '/')
}

/// 路径形判定（扩展名白名单，大小写不敏感；`logo.PNG` 命中）。
///
/// 严格形（不做修剪——修剪归 [`refs_in_text`]）：无空白、有 `.` 且扩展名在
/// 白名单、非裸扩展名（`.png` 拒绝）。不含存在性/魔数校验（执行面职责）。
pub fn is_image_path_token(tok: &str) -> bool {
    if tok.is_empty() || tok.chars().any(|c| c.is_whitespace()) {
        return false;
    }
    let Some((stem, ext)) = tok.rsplit_once('.') else {
        return false;
    };
    if stem.is_empty() || ext.is_empty() {
        return false;
    }
    let lower = ext.to_ascii_lowercase();
    IMAGE_EXTS.contains(&lower.as_str())
}

/// 文本内全部引用（按字符序）：`[Image #N]` token 形＋图像路径形。
///
/// 形状识别（不含附件表——「形状像＋表里无＝文本」的判定归调用方，
/// 见 [`crate::nt_neocode_img_stage::looks_like_image_token`] 的调用约定）。
pub fn refs_in_text(text: &str) -> Vec<ImageRef> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut out: Vec<ImageRef> = Vec::new();

    // ① `[Image #N]` token 形（含空格 ⇒ 先于分词扫描；N 纯数字非空）。
    let prefix: [char; 7] = ['I', 'm', 'a', 'g', 'e', ' ', '#'];
    let mut i = 0;
    while i < n {
        if chars[i] == '[' {
            let inner = i + 1;
            if inner + 7 <= n && chars[inner..inner + 7] == prefix {
                let mut j = inner + 7;
                while j < n && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j > inner + 7 && j < n && chars[j] == ']' {
                    out.push(ImageRef {
                        start: i,
                        end: j + 1,
                    });
                    i = j + 1;
                    continue;
                }
            }
        }
        i += 1;
    }

    // ② 路径形词（分隔符切词；尾点（句号）修剪；扩展名白名单）。
    let mut i = 0;
    while i < n {
        if is_separator(chars[i]) {
            i += 1;
            continue;
        }
        let ws = i;
        while i < n && (!is_separator(chars[i]) || is_drive_colon(&chars, i, ws)) {
            i += 1;
        }
        let mut we = i;
        while we > ws && chars[we - 1] == '.' {
            we -= 1;
        }
        if we > ws {
            let tok: String = chars[ws..we].iter().collect();
            if is_image_path_token(&tok) {
                out.push(ImageRef { start: ws, end: we });
            }
        }
    }

    out.sort_by_key(|r| r.start);
    out
}

/// caret 处引用：`start <= caret <= end`（**含尾端**——刚打完路径光标停在
/// 尾后应见 peek；区间互不重叠（引用间必有分隔符）⇒ 无歧义）。
///
/// 边界归属：紧邻 `]x.png` 型（`end == next.start`）由先现（左）者胜。
pub fn ref_at(text: &str, caret: usize) -> Option<ImageRef> {
    refs_in_text(text)
        .into_iter()
        .find(|r| r.start <= caret && caret <= r.end)
}

/// 引用原文（字符切片，CJK 安全）。
pub fn ref_text(text: &str, r: ImageRef) -> String {
    text.chars()
        .skip(r.start)
        .take(r.end.saturating_sub(r.start))
        .collect()
}

/// 实录行扫（消息序＝行序）：每行全部引用，`ord`＝行下标。
pub fn collect_line_items(lines: &[String]) -> Vec<GalleryItem> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let ord = i.min(u32::MAX as usize) as u32;
        for r in refs_in_text(line) {
            out.push(GalleryItem {
                source: GallerySource::Transcript,
                ord,
                path: ref_text(line, r),
            });
        }
    }
    out
}

/// 合并排序＋按路径去重（首现胜；稳定排序）。
pub fn merge_items(
    draft: &[GalleryItem],
    transcript: &[GalleryItem],
    session: &[GalleryItem],
) -> Vec<GalleryItem> {
    let mut all: Vec<GalleryItem> = Vec::with_capacity(draft.len() + transcript.len() + session.len());
    all.extend_from_slice(draft);
    all.extend_from_slice(transcript);
    all.extend_from_slice(session);
    all.sort_by_key(|a| (a.source, a.ord));
    let mut seen = std::collections::HashSet::new();
    all.retain(|it| seen.insert(it.path.clone()));
    all
}

/// 会话图史压入：空路径/重复（按路径）不压；超 `cap` 丢最旧；`cap == 0` 拒存。
pub fn push_session(list: &mut Vec<GalleryItem>, path: &str, ord: u32, cap: usize) {
    if cap == 0 || path.is_empty() || list.iter().any(|it| it.path == path) {
        return;
    }
    list.push(GalleryItem {
        source: GallerySource::Session,
        ord,
        path: path.to_string(),
    });
    while list.len() > cap {
        list.remove(0);
    }
}

/// 不回绕扫描（纯）：`dir > 0` 向后 / `dir < 0` 向前；跳过 `skip(i)`；
/// 无目标 ⇒ `None`。
pub fn scan_no_wrap(
    len: usize,
    from: usize,
    dir: isize,
    skip: impl Fn(usize) -> bool,
) -> Option<usize> {
    if dir > 0 {
        ((from + 1)..len).find(|&i| !skip(i))
    } else if dir < 0 {
        (0..from).rev().find(|&i| !skip(i))
    } else {
        None
    }
}

/// 画廊视图状态（选中＋项集；**不触 I/O**——读取归调用方且只读 `current()`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gallery {
    items: Vec<GalleryItem>,
    sel: Option<usize>,
}

impl Gallery {
    /// 建廊：空项集 ⇒ 无选中；否则选中首项。
    pub fn new(items: Vec<GalleryItem>) -> Self {
        let sel = if items.is_empty() { None } else { Some(0) };
        Self { items, sel }
    }

    pub fn items(&self) -> &[GalleryItem] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 选中下标。
    pub fn sel(&self) -> Option<usize> {
        self.sel
    }

    /// 当前项（**唯一**允许被读取/发射的项——永不预取的接口面）。
    pub fn current(&self) -> Option<&GalleryItem> {
        self.sel.and_then(|i| self.items.get(i))
    }

    /// 计数 `(第几, 总数)`（1 基；显示用）。
    pub fn counter(&self) -> Option<(usize, usize)> {
        self.sel.map(|i| (i + 1, self.items.len()))
    }

    /// 选中指定路径（首现）；未命中 ⇒ 选择不动，返回 false。
    pub fn select_path(&mut self, path: &str) -> bool {
        if let Some(i) = self.items.iter().position(|it| it.path == path) {
            self.sel = Some(i);
            true
        } else {
            false
        }
    }

    /// 导航（不回绕；跳过 `skip(i)`＝已知坏项）。动没动返回。
    pub fn nav(&mut self, dir: isize, skip: impl Fn(usize) -> bool) -> bool {
        let Some(cur) = self.sel else {
            return false;
        };
        match scan_no_wrap(self.items.len(), cur, dir, skip) {
            Some(t) if t != cur => {
                self.sel = Some(t);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(src: GallerySource, ord: u32, path: &str) -> GalleryItem {
        GalleryItem {
            source: src,
            ord,
            path: path.to_string(),
        }
    }

    // ── 路径形 ──────────────────────────────────────────────────────────

    #[test]
    fn path_token_whitelist_is_case_insensitive_and_strict() {
        assert!(is_image_path_token("foo.png"));
        assert!(is_image_path_token("/a/b/c.JPEG"), "logo.PNG 类大小写命中");
        assert!(is_image_path_token("dir/x.WebP"));
        assert!(!is_image_path_token("foo.pngx"), "尾缀额外字符不得命中");
        assert!(!is_image_path_token(".png"), "裸扩展名不算路径");
        assert!(!is_image_path_token("foo."), "空扩展名不算");
        assert!(!is_image_path_token("foo"), "无点不算");
        assert!(!is_image_path_token("a b.png"), "含空白不算（词扫不会产出，防御性）");
        assert!(!is_image_path_token(""), "空串不算");
    }

    // ── 引用扫描 ────────────────────────────────────────────────────────

    #[test]
    fn refs_find_token_form_with_cjk_around() {
        // token 形含空格 ⇒ 必须整段识别（分词扫不到）
        let text = "看 [Image #3] 好";
        let refs = refs_in_text(text);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0], ImageRef { start: 2, end: 12 });
        assert_eq!(ref_text(text, refs[0]), "[Image #3]");
    }

    #[test]
    fn refs_find_paths_between_cjk_punct() {
        let text = "看，/tmp/a.png。还有 b.PNG";
        let refs = refs_in_text(text);
        assert_eq!(refs.len(), 2);
        assert_eq!(ref_text(text, refs[0]), "/tmp/a.png");
        assert_eq!(ref_text(text, refs[1]), "b.PNG");
        // 字符下标（CJK 安全）：`看，`占 2 ⇒ 路径起于 2
        assert_eq!(refs[0].start, 2);
    }

    #[test]
    fn refs_trim_trailing_sentence_dot() {
        let text = "see /tmp/a.png.";
        let refs = refs_in_text(text);
        assert_eq!(refs.len(), 1);
        assert_eq!(ref_text(text, refs[0]), "/tmp/a.png", "句号不属路径");
    }

    #[test]
    fn refs_ignore_non_images() {
        let refs = refs_in_text("x.txt y.zip .png z notpng");
        assert!(refs.is_empty(), "{refs:?}");
    }

    #[test]
    fn refs_order_by_position_across_forms() {
        // token 形在路径形之后 ⇒ 排序按位置（两遍扫描的合并）
        let text = "a.png [Image #2]";
        let refs = refs_in_text(text);
        assert_eq!(refs.len(), 2);
        assert!(refs[0].start < refs[1].start);
        assert_eq!(ref_text(text, refs[0]), "a.png");
        assert_eq!(ref_text(text, refs[1]), "[Image #2]");
    }

    // ── caret 判定 ──────────────────────────────────────────────────────

    #[test]
    fn ref_at_inclusive_edges() {
        // 尾端含（刚打完路径光标在尾后应见 peek）——变异：改 `<` ⇒ 红
        let text = "open /tmp/a.png now";
        let r = ImageRef { start: 5, end: 15 };
        assert_eq!(ref_at(text, 5), Some(r), "首端含");
        assert_eq!(ref_at(text, 10), Some(r), "内");
        assert_eq!(ref_at(text, 15), Some(r), "尾端含");
        assert_eq!(ref_at(text, 4), None, "尾端之后一格：前空格（非引用）");
        assert_eq!(ref_at(text, 16), None, "空格");
        assert_eq!(ref_at(text, 0), None);
    }

    #[test]
    fn ref_at_prefers_left_on_touching_boundary() {
        // `[Image #2]x.png`：`]` 与 `x` 之间无分隔符 ⇒ 左（token）先现胜；
        // 该边界歧义由调用方「token 无附件表 ⇒ 文本」消解（不给 peek）。
        let text = "[Image #2]x.png";
        let r = ref_at(text, 10).expect("边界命中");
        assert_eq!(r, ImageRef { start: 0, end: 10 });
    }

    // ── 行扫 / 合并 / 图史 ──────────────────────────────────────────────

    #[test]
    fn collect_lines_by_message_order() {
        let lines = vec![
            "first x.png".to_string(),
            "no image here".to_string(),
            "see y.jpg and z.gif".to_string(),
        ];
        let items = collect_line_items(&lines);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].ord, 0);
        assert_eq!(items[0].path, "x.png");
        assert_eq!(items[1].ord, 2);
        assert_eq!(items[1].path, "y.jpg");
        assert_eq!(items[2].ord, 2, "同行多项共享行序");
        assert_eq!(items[2].path, "z.gif");
        assert!(items.iter().all(|it| it.source == GallerySource::Transcript));
    }

    #[test]
    fn merge_orders_sources_and_dedups_first_wins() {
        let draft = vec![item(GallerySource::Draft, 0, "d.png")];
        let transcript = vec![
            item(GallerySource::Transcript, 0, "t1.png"),
            item(GallerySource::Transcript, 1, "shared.png"),
        ];
        let session = vec![
            item(GallerySource::Session, 0, "shared.png"),
            item(GallerySource::Session, 1, "s.png"),
        ];
        let merged = merge_items(&draft, &transcript, &session);
        let paths: Vec<&str> = merged.iter().map(|it| it.path.as_str()).collect();
        assert_eq!(paths, vec!["d.png", "t1.png", "shared.png", "s.png"]);
        let shared = merged.iter().find(|it| it.path == "shared.png").expect("在");
        assert_eq!(shared.source, GallerySource::Transcript, "首现胜＝转录行序");
    }

    #[test]
    fn push_session_dedups_and_caps() {
        let mut list = Vec::new();
        push_session(&mut list, "a.png", 0, 2);
        push_session(&mut list, "a.png", 1, 2);
        assert_eq!(list.len(), 1, "重复不压");
        push_session(&mut list, "b.png", 2, 2);
        push_session(&mut list, "c.png", 3, 2);
        let paths: Vec<&str> = list.iter().map(|it| it.path.as_str()).collect();
        assert_eq!(paths, vec!["b.png", "c.png"], "满 cap 丢最旧");
        push_session(&mut list, "d.png", 4, 0);
        assert_eq!(list.len(), 2, "cap 0 拒存");
    }

    // ── Gallery 状态机 ──────────────────────────────────────────────────

    #[test]
    fn gallery_empty_is_inert() {
        let mut g = Gallery::new(vec![]);
        assert!(g.is_empty());
        assert_eq!(g.sel(), None);
        assert_eq!(g.current(), None);
        assert_eq!(g.counter(), None);
        assert!(!g.nav(1, |_| false));
        assert!(!g.select_path("x.png"));
    }

    #[test]
    fn gallery_nav_no_wrap() {
        // 不回绕——变异：改回绕 ⇒ 红
        let mut g = Gallery::new(vec![
            item(GallerySource::Draft, 0, "a.png"),
            item(GallerySource::Draft, 1, "b.png"),
            item(GallerySource::Draft, 2, "c.png"),
        ]);
        assert_eq!(g.sel(), Some(0));
        assert!(!g.nav(-1, |_| false), "首端不前");
        assert_eq!(g.sel(), Some(0));
        assert!(g.nav(1, |_| false));
        assert_eq!(g.sel(), Some(1));
        assert_eq!(g.counter(), Some((2, 3)));
        assert!(g.nav(1, |_| false));
        assert_eq!(g.sel(), Some(2));
        assert!(!g.nav(1, |_| false), "末端不进");
        assert_eq!(g.sel(), Some(2));
        assert!(g.nav(-1, |_| false));
        assert_eq!(g.sel(), Some(1));
    }

    #[test]
    fn gallery_nav_skips_failed() {
        let mut g = Gallery::new(vec![
            item(GallerySource::Draft, 0, "a.png"),
            item(GallerySource::Draft, 1, "bad.png"),
            item(GallerySource::Draft, 2, "c.png"),
        ]);
        let failed = [1usize];
        assert!(g.nav(1, |i| failed.contains(&i)), "跳过坏项直达 c");
        assert_eq!(g.sel(), Some(2));
        assert!(!g.nav(1, |i| failed.contains(&i)), "末端仍不进（跳过后）");
        assert!(g.nav(-1, |i| failed.contains(&i)));
        assert_eq!(g.sel(), Some(0), "回程也跳坏项");
    }

    #[test]
    fn gallery_nav_all_skipped_is_noop() {
        let mut g = Gallery::new(vec![
            item(GallerySource::Draft, 0, "a.png"),
            item(GallerySource::Draft, 1, "b.png"),
        ]);
        assert!(!g.nav(1, |_| true), "全坏 ⇒ 不动");
        assert_eq!(g.sel(), Some(0));
    }

    #[test]
    fn gallery_select_path_first_match_wins() {
        let mut g = Gallery::new(vec![
            item(GallerySource::Draft, 0, "a.png"),
            item(GallerySource::Draft, 1, "b.png"),
            item(GallerySource::Draft, 2, "a.png"),
        ]);
        assert!(g.select_path("b.png"));
        assert_eq!(g.sel(), Some(1));
        assert_eq!(g.current().map(|it| it.path.as_str()), Some("b.png"));
        assert!(g.select_path("a.png"));
        assert_eq!(g.sel(), Some(0), "首现胜");
        assert!(!g.select_path("zzz.png"));
        assert_eq!(g.sel(), Some(0), "未命中选择不动");
    }

    // ── 常量／标签 ──────────────────────────────────────────────────────

    #[test]
    fn constants_and_labels_pinned() {
        assert_eq!(SESSION_CAP, 256);
        assert_eq!(GallerySource::Draft.label(), "draft");
        assert_eq!(GallerySource::Transcript.label(), "history");
        assert_eq!(GallerySource::Session.label(), "session");
        // 判别序＝合并序（Draft < Transcript < Session）
        assert!(GallerySource::Draft < GallerySource::Transcript);
        assert!(GallerySource::Transcript < GallerySource::Session);
    }

    /// run-76 Windows 实证：盘符冒号不得当词界（否则 7 条 TUI 画廊/peek 测试红）。
    #[test]
    fn windows_drive_letter_path_is_one_ref() {
        let text = r"看看 C:\Users\me\a.png 这张";
        let refs = refs_in_text(text);
        assert_eq!(refs.len(), 1, "盘符路径应为一个引用");
        assert_eq!(ref_text(text, refs[0]), r"C:\Users\me\a.png");
        // 正控：普通冒号仍是词界（不得把中文上下文并进路径）。
        let zh = "注意:foo.png";
        let r = refs_in_text(zh);
        assert_eq!(r.len(), 1);
        assert_eq!(ref_text(zh, r[0]), "foo.png");
    }
}
