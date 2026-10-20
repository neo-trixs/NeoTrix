//! # nt_neocode_vim —— vim 输入模式纯状态机（L9 第一阶段）
//!
//! ## 范围
//!
//! TASKLIST L9：`/vim` 会话级；INSERT/NORMAL 徽；`hjkl0^$wb xX d+ u iIaA oO /`；
//! Esc 归 NORMAL；NORMAL 下 `Ctrl+C`／`dd` 清稿；撤销栈复用 [`UndoStack`]（cap 100）。
//!
//! 本模块只管**纯编辑语义**（行缓冲＋光标＋模式＋撤销）：TUI 的 `apply_key`
//! 在 vim 开时先把键喂给本机，再按 [`VimOutcome`] 行事 —— 行为门（按键生效）
//! 是 TUI 接线腿，本文件不碰 crossterm 不碰渲染。
//!
//! ## 诚实边界
//!
//! - 词＝空白分隔（`w`／`b`）；多字节 CJK 按 `char` 计（调用方保证字符下标）；
//! - `/` 开搜索子态（v2.1）：草稿存机内（[`VimBuffer::search_draft`]），Enter 确认进
//!   [`VimBuffer::last_search`] 并跳首命中，`n`/`N` 环形巡靶；提示条渲染是 UI 的事；
//! - `p` 粘贴未列入 L9 清单 ⇒ 不实现（不发明键）；
//! - 撤销只记**变更前快照**（`x/X/dd` 系），光标移动不进栈。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）.

use super::nt_neocode_undo::{UndoStack, UNDO_CAP};

/// vim 模式（`/vim` 会话级开关由调用方持有，本机只记当前态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VimMode {
    Insert,
    Normal,
}

/// 喂给本机的抽象键（调用方把 crossterm `KeyCode` 翻译成它 —— 翻译表是
/// TUI 腿的事，本机不认 `KeyCode`，跨域不错位）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VimKey {
    Char(char),
    Esc,
    Enter,
    Backspace,
    CtrlC,
}

/// 本机一次喂键的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VimOutcome {
    /// 继续（光标/模式/缓冲已按语义更新）。
    Continue,
    /// `/`：需要搜索串（调用方开提示条）。
    NeedSearch,
    /// NORMAL 下 `Ctrl+C`：清稿（调用方清空输入）。
    ClearDraft,
    /// INSERT 下 Enter：提交（调用方收拢本轮输入）。
    Submit,
}

/// 快照（撤销栈条目：变更前整缓冲＋光标）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VimSnapshot {
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
}

/// vim 行缓冲。
#[derive(Clone, Debug)]
pub struct VimBuffer {
    lines: Vec<String>,
    row: usize,
    col: usize,
    mode: VimMode,
    /// `d` 已按一半（等 motion；他键即散）。
    pending_d: bool,
    /// `/` 搜索草稿（Some＝搜索子态：NORMAL 挂起，Enter 确认／Esc 取消）。
    search_draft: Option<String>,
    /// 最近确认的搜索串（`n`/`N` 巡靶；None＝从未搜过）。
    last_search: Option<String>,
    undo: UndoStack<VimSnapshot>,
}

impl Default for VimBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl VimBuffer {
    /// 空缓冲（单空行；INSERT 态 —— 打开即打字）。
    pub fn new() -> Self {
        Self {
            lines: vec![String::new()],
            row: 0,
            col: 0,
            mode: VimMode::Insert,
            pending_d: false,
            search_draft: None,
            last_search: None,
            undo: UndoStack::new(UNDO_CAP),
        }
    }

    /// 从既有草稿建缓冲（INSERT 态，光标置尾）。
    pub fn from_text(text: &str) -> Self {
        let mut lines: Vec<String> = text.split('\n').map(|s| s.to_string()).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        let row = lines.len() - 1;
        let col = lines[row].chars().count();
        Self {
            lines,
            row,
            col,
            mode: VimMode::Insert,
            pending_d: false,
            search_draft: None,
            last_search: None,
            undo: UndoStack::new(UNDO_CAP),
        }
    }

    pub fn mode(&self) -> VimMode {
        self.mode
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn cursor(&self) -> (usize, usize) {
        (self.row, self.col)
    }

    /// 切 NORMAL（真 vim 律：Esc 回退一格，非首列时）。
    pub fn to_normal(&mut self) {
        self.mode = VimMode::Normal;
        self.pending_d = false;
        self.clamp_cursor();
        self.col = self.col.saturating_sub(1);
    }
    /// 切 INSERT。
    pub fn to_insert(&mut self) {
        self.mode = VimMode::Insert;
        self.pending_d = false;
    }

    /// 撤销深度（供 UI 徽／测试）。
    /// ⛔ **未接线规格**（nt-unwired-spec）：本方法零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    （2026-10-20 F9 零消费普查登记：文档承诺的 UI 徽未实现、测试也未引用 ⇒ 撤销深度不可见）
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// 搜索草稿（`/` 提示条渲染用；None＝不在搜索子态）。
    pub fn search_draft(&self) -> Option<&str> {
        self.search_draft.as_deref()
    }

    /// 最近确认的搜索串（供测试／调用方）。
    pub fn last_search(&self) -> Option<&str> {
        self.last_search.as_deref()
    }

    fn snapshot(&self) -> VimSnapshot {
        VimSnapshot {
            lines: self.lines.clone(),
            row: self.row,
            col: self.col,
        }
    }

    fn checkpoint(&mut self) {
        self.undo.push(self.snapshot());
    }

    fn line_len(&self, row: usize) -> usize {
        self.lines.get(row).map(|l| l.chars().count()).unwrap_or(0)
    }

    fn clamp_cursor(&mut self) {
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.row = self.row.min(self.lines.len() - 1);
        self.col = self.col.min(self.line_len(self.row));
    }

    fn remove_char_at(&mut self, row: usize, col: usize) {
        if let Some(line) = self.lines.get_mut(row) {
            let chars: Vec<char> = line.chars().collect();
            if col < chars.len() {
                let rest: String = chars[col + 1..].iter().collect();
                let head: String = chars[..col].iter().collect();
                *line = format!("{head}{rest}");
            }
        }
    }

    fn is_word_char(c: char) -> bool {
        !c.is_whitespace()
    }

    fn word_forward(&self, row: usize, col: usize) -> (usize, usize) {
        let chars: Vec<char> = self.lines.get(row).map(|l| l.chars().collect()).unwrap_or_default();
        let mut c = col;
        // 跳过当前词剩余
        while c < chars.len() && Self::is_word_char(chars[c]) {
            c += 1;
        }
        // 跳过空白到下词头
        while c < chars.len() && !Self::is_word_char(chars[c]) {
            c += 1;
        }
        if c >= chars.len() {
            // 行尾：下行行首（有下行），否则行尾
            if row + 1 < self.lines.len() {
                return (row + 1, 0);
            }
            return (row, chars.len());
        }
        (row, c)
    }

    fn word_backward(&self, row: usize, col: usize) -> (usize, usize) {
        let chars: Vec<char> = self.lines.get(row).map(|l| l.chars().collect()).unwrap_or_default();
        if col == 0 {
            if row > 0 {
                let prev = self.line_len(row - 1);
                return (row - 1, prev);
            }
            return (row, 0);
        }
        let mut c = col - 1;
        // 跳过空白到上词尾
        while c > 0 && !Self::is_word_char(chars[c]) {
            c -= 1;
        }
        // 跳到词头
        while c > 0 && Self::is_word_char(chars[c - 1]) {
            c -= 1;
        }
        (row, c)
    }

    fn line_head_nonblank(&self, row: usize) -> usize {
        self.lines
            .get(row)
            .map(|l| l.chars().take_while(|c| c.is_whitespace()).count())
            .unwrap_or(0)
    }

    /// 行内从前字符下标起找 `pat`（返回匹配起点字符下标；CJK 安全；空 `pat`＝None）。
    fn find_in_line(line: &str, pat: &str, from_char: usize) -> Option<usize> {
        if pat.is_empty() {
            return None;
        }
        let byte = line
            .char_indices()
            .nth(from_char)
            .map(|(b, _)| b)
            .unwrap_or(line.len());
        let tail = line.get(byte..)?;
        let off = tail.find(pat)?;
        let skipped = tail.get(..off)?;
        Some(from_char + skipped.chars().count())
    }

    /// 行内找**最末**匹配（匹配起点字符下标 `< before_char`；`N` 反向步进用）。
    fn find_last_in_line(line: &str, pat: &str, before_char: usize) -> Option<usize> {
        let mut best = None;
        let mut from = 0usize;
        while let Some(c) = Self::find_in_line(line, pat, from) {
            if c >= before_char {
                break;
            }
            best = Some(c);
            from = c + 1;
        }
        best
    }

    /// 前向环形找：起点＝`(row, from_col)`；后续行从头；绕回起点行再从头查一次。
    fn find_match_forward(&self, pat: &str, row: usize, from_col: usize) -> Option<(usize, usize)> {
        let n = self.lines.len();
        if n == 0 {
            return None;
        }
        for k in 0..=n {
            let r = (row + k) % n;
            let from = if k == 0 { from_col } else { 0 };
            if let Some(col) = Self::find_in_line(&self.lines[r], pat, from) {
                return Some((r, col));
            }
        }
        None
    }

    /// 后向环形找：起点行 `[0, before_col)`；此前行整行从尾向前；绕回起点行整行。
    fn find_match_backward(
        &self,
        pat: &str,
        row: usize,
        before_col: usize,
    ) -> Option<(usize, usize)> {
        let n = self.lines.len();
        if n == 0 {
            return None;
        }
        for k in 0..=n {
            let r = (row + n - k) % n;
            let limit = if k == 0 { before_col } else { usize::MAX };
            if let Some(col) = Self::find_last_in_line(&self.lines[r], pat, limit) {
                return Some((r, col));
            }
        }
        None
    }

    /// 巡靶：`forward`＝`n`（光标后环形），否则 `N`（光标前环形）；
    /// 无 `last_search`／无命中＝光标不动（不发明跳转）。
    fn search_jump(&mut self, forward: bool) {
        let Some(pat) = self.last_search.as_deref() else {
            return;
        };
        let hit = if forward {
            self.find_match_forward(pat, self.row, self.col + 1)
        } else {
            self.find_match_backward(pat, self.row, self.col)
        };
        if let Some((r, c)) = hit {
            self.row = r;
            self.col = c;
        }
    }

    fn delete_line(&mut self) {
        self.checkpoint();
        if self.lines.len() <= 1 {
            self.lines = vec![String::new()];
        } else {
            self.lines.remove(self.row);
        }
        self.clamp_cursor();
    }

    /// 喂键（NORMAL／INSERT 分流；返回值只报"调用方要做什么"，状态已就地更新）。
    pub fn feed(&mut self, key: VimKey) -> VimOutcome {
        match self.mode {
            VimMode::Insert => self.feed_insert(key),
            VimMode::Normal => self.feed_normal(key),
        }
    }

    fn feed_insert(&mut self, key: VimKey) -> VimOutcome {
        match key {
            VimKey::Esc => {
                self.to_normal();
                VimOutcome::Continue
            }
            VimKey::Enter => VimOutcome::Submit,
            VimKey::Backspace => {
                // 行首退格：拼上一行（空缓冲不动）
                if self.col > 0 {
                    self.checkpoint();
                    if let Some(line) = self.lines.get_mut(self.row) {
                        let chars: Vec<char> = line.chars().collect();
                        let head: String = chars[..self.col - 1].iter().collect();
                        let rest: String = chars[self.col..].iter().collect();
                        *line = format!("{head}{rest}");
                    }
                    self.col -= 1;
                } else if self.row > 0 {
                    self.checkpoint();
                    let cur = self.lines.remove(self.row);
                    self.row -= 1;
                    self.col = self.line_len(self.row);
                    if let Some(prev) = self.lines.get_mut(self.row) {
                        prev.push_str(&cur);
                    }
                }
                VimOutcome::Continue
            }
            VimKey::Char(c) => {
                self.checkpoint();
                if let Some(line) = self.lines.get_mut(self.row) {
                    let chars: Vec<char> = line.chars().collect();
                    let head: String = chars[..self.col.min(chars.len())].iter().collect();
                    let rest: String = chars[self.col.min(chars.len())..].iter().collect();
                    *line = format!("{head}{c}{rest}");
                }
                self.col += 1;
                VimOutcome::Continue
            }
            VimKey::CtrlC => VimOutcome::Continue,
        }
    }

    fn feed_normal(&mut self, key: VimKey) -> VimOutcome {
        // `/` 搜索子态（打开后独占：Esc/Ctrl+C 取消，Enter 确认，其余入草稿）。
        if self.search_draft.is_some() {
            match key {
                VimKey::Esc | VimKey::CtrlC => self.search_draft = None,
                VimKey::Backspace => {
                    if let Some(d) = self.search_draft.as_mut() {
                        d.pop();
                    }
                }
                VimKey::Enter => {
                    if let Some(draft) = self.search_draft.take() {
                        if !draft.is_empty() {
                            self.last_search = Some(draft);
                            self.search_jump(true);
                        }
                    }
                }
                VimKey::Char(c) => {
                    if let Some(d) = self.search_draft.as_mut() {
                        d.push(c);
                    }
                }
            }
            return VimOutcome::Continue;
        }
        // `d` 序列：只认 dd/dw/db/d$/d0，其余键即散
        if self.pending_d {
            self.pending_d = false;
            match key {
                VimKey::Char('d') => {
                    self.delete_line();
                    return VimOutcome::Continue;
                }
                VimKey::Char('w') => {
                    let (r, c) = self.word_forward(self.row, self.col);
                    self.checkpoint();
                    // 删到目标（同行段；跨行退化为删到行尾）
                    if r == self.row {
                        if let Some(line) = self.lines.get_mut(self.row) {
                            let chars: Vec<char> = line.chars().collect();
                            let head: String = chars[..self.col.min(chars.len())].iter().collect();
                            let rest: String = chars[c.min(chars.len())..].iter().collect();
                            *line = format!("{head}{rest}");
                        }
                    } else if let Some(line) = self.lines.get_mut(self.row) {
                        let chars: Vec<char> = line.chars().collect();
                        let head: String = chars[..self.col.min(chars.len())].iter().collect();
                        *line = head;
                    }
                    self.clamp_cursor();
                    return VimOutcome::Continue;
                }
                VimKey::Char('b') => {
                    let (r, c) = self.word_backward(self.row, self.col);
                    self.checkpoint();
                    if r == self.row {
                        if let Some(line) = self.lines.get_mut(self.row) {
                            let chars: Vec<char> = line.chars().collect();
                            let head: String = chars[..c.min(chars.len())].iter().collect();
                            let rest: String = chars[self.col.min(chars.len())..].iter().collect();
                            *line = format!("{head}{rest}");
                        }
                        self.col = c;
                    }
                    self.clamp_cursor();
                    return VimOutcome::Continue;
                }
                VimKey::Char('$') => {
                    self.checkpoint();
                    if let Some(line) = self.lines.get_mut(self.row) {
                        let chars: Vec<char> = line.chars().collect();
                        let head: String = chars[..self.col.min(chars.len())].iter().collect();
                        *line = head;
                    }
                    self.clamp_cursor();
                    return VimOutcome::Continue;
                }
                VimKey::Char('0') => {
                    self.checkpoint();
                    if let Some(line) = self.lines.get_mut(self.row) {
                        let chars: Vec<char> = line.chars().collect();
                        let rest: String = chars[self.col.min(chars.len())..].iter().collect();
                        *line = rest;
                    }
                    self.col = 0;
                    return VimOutcome::Continue;
                }
                _ => return VimOutcome::Continue,
            }
        }
        match key {
            VimKey::Esc => {
                self.clamp_cursor();
                VimOutcome::Continue
            }
            VimKey::CtrlC => VimOutcome::ClearDraft,
            VimKey::Enter => VimOutcome::Submit,
            VimKey::Backspace | VimKey::Char('h') => {
                self.col = self.col.saturating_sub(1);
                VimOutcome::Continue
            }
            VimKey::Char('l') => {
                self.col = (self.col + 1).min(self.line_len(self.row));
                VimOutcome::Continue
            }
            VimKey::Char('j') => {
                if self.row + 1 < self.lines.len() {
                    self.row += 1;
                    self.clamp_cursor();
                }
                VimOutcome::Continue
            }
            VimKey::Char('k') => {
                self.row = self.row.saturating_sub(1);
                self.clamp_cursor();
                VimOutcome::Continue
            }
            VimKey::Char('0') => {
                self.col = 0;
                VimOutcome::Continue
            }
            VimKey::Char('^') => {
                self.col = self.line_head_nonblank(self.row);
                VimOutcome::Continue
            }
            VimKey::Char('$') => {
                self.col = self.line_len(self.row);
                VimOutcome::Continue
            }
            VimKey::Char('w') => {
                let (r, c) = self.word_forward(self.row, self.col);
                self.row = r;
                self.col = c;
                VimOutcome::Continue
            }
            VimKey::Char('b') => {
                let (r, c) = self.word_backward(self.row, self.col);
                self.row = r;
                self.col = c;
                VimOutcome::Continue
            }
            VimKey::Char('x') => {
                self.checkpoint();
                self.remove_char_at(self.row, self.col);
                self.clamp_cursor();
                VimOutcome::Continue
            }
            VimKey::Char('X') => {
                if self.col > 0 {
                    self.checkpoint();
                    self.col -= 1;
                    self.remove_char_at(self.row, self.col);
                }
                VimOutcome::Continue
            }
            VimKey::Char('d') => {
                self.pending_d = true;
                VimOutcome::Continue
            }
            VimKey::Char('u') => {
                if let Some(snap) = self.undo.undo() {
                    self.lines = snap.lines;
                    self.row = snap.row;
                    self.col = snap.col;
                    self.clamp_cursor();
                }
                VimOutcome::Continue
            }
            VimKey::Char('i') => {
                self.to_insert();
                VimOutcome::Continue
            }
            VimKey::Char('a') => {
                self.col = (self.col + 1).min(self.line_len(self.row));
                self.to_insert();
                VimOutcome::Continue
            }
            VimKey::Char('I') => {
                self.col = self.line_head_nonblank(self.row);
                self.to_insert();
                VimOutcome::Continue
            }
            VimKey::Char('A') => {
                self.col = self.line_len(self.row);
                self.to_insert();
                VimOutcome::Continue
            }
            VimKey::Char('o') => {
                self.checkpoint();
                self.lines.insert(self.row + 1, String::new());
                self.row += 1;
                self.col = 0;
                self.to_insert();
                VimOutcome::Continue
            }
            VimKey::Char('O') => {
                self.checkpoint();
                self.lines.insert(self.row, String::new());
                self.col = 0;
                self.to_insert();
                VimOutcome::Continue
            }
            VimKey::Char('n') => {
                self.search_jump(true);
                VimOutcome::Continue
            }
            VimKey::Char('N') => {
                self.search_jump(false);
                VimOutcome::Continue
            }
            VimKey::Char('/') => {
                self.search_draft = Some(String::new());
                VimOutcome::NeedSearch
            }
            VimKey::Char(_) => VimOutcome::Continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf(text: &str) -> VimBuffer {
        let mut b = VimBuffer::from_text(text);
        b.to_normal();
        b.row = 0;
        b.col = 0;
        b
    }

    #[test]
    fn motions_hjkl_clamp() {
        let mut b = buf("ab\ncdef");
        assert_eq!(b.feed(VimKey::Char('l')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 1));
        assert_eq!(b.feed(VimKey::Char('j')), VimOutcome::Continue);
        // 下行超长列钳制
        assert_eq!(b.cursor(), (1, 1));
        assert_eq!(b.feed(VimKey::Char('k')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 1));
        assert_eq!(b.feed(VimKey::Char('h')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 0));
    }

    #[test]
    fn motions_line_and_word() {
        let mut b = buf("  hello world");
        assert_eq!(b.feed(VimKey::Char('$')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 13));
        assert_eq!(b.feed(VimKey::Char('0')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 0));
        assert_eq!(b.feed(VimKey::Char('^')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 2));
        assert_eq!(b.feed(VimKey::Char('w')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 8));
        assert_eq!(b.feed(VimKey::Char('b')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 2));
    }

    #[test]
    fn operators_x_dd_and_undo() {
        // ★ x 改字进撤销栈（变异探针：去 checkpoint 即红）
        let mut b = buf("abc");
        assert_eq!(b.feed(VimKey::Char('x')), VimOutcome::Continue);
        assert_eq!(b.lines(), &["bc".to_string()]);
        assert_eq!(b.feed(VimKey::Char('u')), VimOutcome::Continue);
        assert_eq!(b.lines(), &["abc".to_string()]);
        // dd 单行即清稿（TASKLIST 清稿语义）
        assert_eq!(b.feed(VimKey::Char('d')), VimOutcome::Continue);
        assert_eq!(b.feed(VimKey::Char('d')), VimOutcome::Continue);
        assert_eq!(b.lines(), &[String::new()]);
        // d 后跟他键即散（`dx` 非法，vim 本体也是 beep 不动）
        let mut b2 = buf("abc");
        assert_eq!(b2.feed(VimKey::Char('d')), VimOutcome::Continue);
        assert_eq!(b2.feed(VimKey::Char('x')), VimOutcome::Continue);
        assert_eq!(b2.lines(), &["abc".to_string()], "d 已散，x 非 motion 不动");
    }

    #[test]
    fn insert_variants_and_esc() {
        let mut b = buf("hi");
        assert_eq!(b.feed(VimKey::Char('A')), VimOutcome::Continue);
        assert_eq!(b.mode(), VimMode::Insert);
        assert_eq!(b.cursor(), (0, 2));
        assert_eq!(b.feed(VimKey::Char('!')), VimOutcome::Continue);
        assert_eq!(b.lines(), &["hi!".to_string()]);
        assert_eq!(b.feed(VimKey::Esc), VimOutcome::Continue);
        assert_eq!(b.mode(), VimMode::Normal);
        // NORMAL Ctrl+C 报清稿（调用方清空；本机不动缓冲）
        assert_eq!(b.feed(VimKey::CtrlC), VimOutcome::ClearDraft);
        // `/` 报需搜索（v2.1：同时开搜索子态，草稿在机内）
        assert_eq!(b.feed(VimKey::Char('/')), VimOutcome::NeedSearch);
    }

    #[test]
    fn search_state_machine_and_wrap() {
        // ★ v2.1：`/` 开子态——草稿/取消/确认/巡靶（n/N 环形）；无搜索串 n/N 不动。
        let mut b = buf("abc\nxbc");
        // 从未搜过：n 不动
        assert_eq!(b.feed(VimKey::Char('n')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 0));
        // `/` 开条；字符入草稿
        assert_eq!(b.feed(VimKey::Char('/')), VimOutcome::NeedSearch);
        assert_eq!(b.search_draft(), Some(""));
        for c in "bc".chars() {
            assert_eq!(b.feed(VimKey::Char(c)), VimOutcome::Continue);
        }
        assert_eq!(b.search_draft(), Some("bc"));
        // Esc 取消：草稿清、last 未立
        assert_eq!(b.feed(VimKey::Esc), VimOutcome::Continue);
        assert_eq!(b.search_draft(), None);
        assert_eq!(b.last_search(), None);
        // 再开＋确认：跳首命中（从光标后 1 起）
        assert_eq!(b.feed(VimKey::Char('/')), VimOutcome::NeedSearch);
        for c in "bc".chars() {
            let _ = b.feed(VimKey::Char(c));
        }
        assert_eq!(b.feed(VimKey::Enter), VimOutcome::Continue);
        assert_eq!(b.last_search(), Some("bc"));
        assert_eq!(b.cursor(), (0, 1), "abc 的 bc 在列 1");
        // n 前向：xbc(列 1) → 环形绕回 abc(列 1)
        assert_eq!(b.feed(VimKey::Char('n')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (1, 1), "xbc 的 bc 在列 1");
        assert_eq!(b.feed(VimKey::Char('n')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (0, 1), "环形绕回");
        // N 反向：回到 xbc
        assert_eq!(b.feed(VimKey::Char('N')), VimOutcome::Continue);
        assert_eq!(b.cursor(), (1, 1));
        // 空 Enter：取消且不动 last
        assert_eq!(b.feed(VimKey::Char('/')), VimOutcome::NeedSearch);
        assert_eq!(b.feed(VimKey::Enter), VimOutcome::Continue);
        assert_eq!(b.search_draft(), None);
        assert_eq!(b.last_search(), Some("bc"));
        // 无命中：确认后光标不动（不发明跳转）
        assert_eq!(b.feed(VimKey::Char('/')), VimOutcome::NeedSearch);
        for c in "zz".chars() {
            let _ = b.feed(VimKey::Char(c));
        }
        assert_eq!(b.feed(VimKey::Enter), VimOutcome::Continue);
        assert_eq!(b.last_search(), Some("zz"));
        assert_eq!(b.cursor(), (1, 1), "无命中不动");
    }
}
