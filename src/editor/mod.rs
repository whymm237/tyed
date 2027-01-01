mod completion;
mod selection;
pub mod snippet;
use snippet::SnippetSession;

pub use completion::word_start_col;
use completion::Completer;
use crate::highlight::Language;

use std::io;
use std::path::PathBuf;
use std::cell::{RefCell, Cell};

#[derive(Clone)]
pub struct RenderCacheItem {
    pub line_content: String,
    pub spans: Vec<crate::highlight::HighlightSpan>,
}

pub struct Editor {
    pub lines: Vec<String>,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub preferred_col: Option<usize>,
    pub scroll_y: usize,
    pub scroll_x: usize,
    pub path: Option<PathBuf>,
    pub modified: bool,
    pub selection_anchor: Option<(usize, usize)>,
    pub completion: Completer,
    pub language: Language,
    pub render_cache: RefCell<Vec<Option<RenderCacheItem>>>,
    pub prev_overlay_active: Cell<bool>,
    pub snippet: Option<SnippetSession>,
}

impl Editor {
    pub fn new() -> Self {
        Self {
            lines: vec![String::new()],
            cursor_row: 0,
            cursor_col: 0,
            preferred_col: None,
            scroll_y: 0,
            scroll_x: 0,
            path: None,
            modified: false,
            selection_anchor: None,
            completion: Completer::new(),
            language: Language::Plain,
            render_cache: RefCell::new(Vec::new()),
            prev_overlay_active: Cell::new(false),
            snippet: None,
        }
    }

    pub fn load(&mut self, path: PathBuf) -> io::Result<()> {
        match std::fs::read_to_string(&path) {
            Ok(content) => {
                self.lines = content.lines().map(|s| s.to_string()).collect();
                if self.lines.is_empty() { self.lines.push(String::new()); }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => { self.lines = vec![String::new()]; }
            Err(e) => return Err(e),
        }
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.preferred_col = None;
        self.scroll_y = 0;
        self.scroll_x = 0;
        self.path = Some(path);
        self.language = Language::from_path(self.path.as_deref());
        self.modified = false;
        self.selection_anchor = None;
        self.completion.close();
        self.render_cache.borrow_mut().clear();
        Ok(())
    }

    pub fn save(&mut self) -> io::Result<()> {
        if let Some(path) = &self.path {
            std::fs::write(path, self.lines.join("\n"))?;
            self.modified = false;
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::Other, "No file path"))
        }
    }

    pub fn line_char_len(&self, row: usize) -> usize {
        self.lines.get(row).map_or(0, |l| l.chars().count())
    }

    pub fn current_line_len(&self) -> usize {
        self.line_char_len(self.cursor_row)
    }

    pub fn char_to_byte(&self, row: usize, col: usize) -> usize {
        let line = &self.lines[row];
        line.char_indices().nth(col).map(|(i, _)| i).unwrap_or(line.len())
    }

    // 【新增】：取某位置的字符，越界返回 None
    pub fn char_at(&self, row: usize, col: usize) -> Option<char> {
        self.lines.get(row)?.chars().nth(col)
    }

    pub fn set_cursor(&mut self, row: usize, col: usize) {
        if row < self.lines.len() {
            self.cursor_row = row;
            let max_col = self.line_char_len(row);
            self.cursor_col = col.min(max_col);
            self.preferred_col = None;
        }
    }

    pub fn select_word(&mut self, row: usize, col: usize) {
        if row >= self.lines.len() { return; }
        let line = &self.lines[row];
        let chars: Vec<char> = line.chars().collect();
        let n = chars.len();
        
        if n == 0 {
            self.selection_anchor = Some((row, 0));
            self.cursor_row = row;
            self.cursor_col = 0;
            return;
        }
        
        let c = col.min(n.saturating_sub(1));
        let is_word_char = |ch: char| ch.is_alphanumeric() || ch == '_';
        
        if is_word_char(chars[c]) {
            let mut start = c;
            while start > 0 && is_word_char(chars[start - 1]) {
                start -= 1;
            }
            let mut end = c;
            while end < n && is_word_char(chars[end]) {
                end += 1;
            }
            self.selection_anchor = Some((row, start));
            self.cursor_row = row;
            self.cursor_col = end;
        } else {
            self.selection_anchor = Some((row, col));
            self.cursor_row = row;
            self.cursor_col = col;
        }
        self.preferred_col = None;
    }

    pub fn select_line(&mut self, row: usize) {
        if row >= self.lines.len() { return; }
        let len = self.line_char_len(row);
        self.selection_anchor = Some((row, 0));
        self.cursor_row = row;
        self.cursor_col = len;
        self.preferred_col = None;
    }

    pub fn delete_selection(&mut self) -> bool {
        let mut deleted = false;
        if let Some(((sr, sc), (er, ec))) = self.selection_range() {
            let actual_ec = ec.min(self.line_char_len(er));
            let suffix: String = self.lines[er].chars().skip(actual_ec).collect();
            let start_byte = self.char_to_byte(sr, sc);
            
            if sr == er {
                let line = &mut self.lines[sr];
                let end_byte = line.char_indices().nth(actual_ec).map(|(i, _)| i).unwrap_or(line.len());
                line.replace_range(start_byte..end_byte, "");
            } else {
                let line_sr = &mut self.lines[sr];
                line_sr.truncate(start_byte);
                line_sr.push_str(&suffix);
                self.lines.drain((sr + 1)..=er);
            }
            
            self.cursor_row = sr;
            self.cursor_col = sc;
            self.modified = true;
            deleted = true;
        }
        self.selection_anchor = None;
        deleted
    }

    pub fn copy_selection(&self) -> Option<String> {
        let ((sr, sc), (er, ec)) = self.selection_range()?;
        let mut result = String::new();
        for r in sr..=er {
            let line = &self.lines[r];
            let start = if r == sr { sc } else { 0 };
            let end = if r == er { ec } else { line.chars().count() };
            let chunk: String = line.chars().skip(start).take(end - start).collect();
            result.push_str(&chunk);
            if r < er {
                result.push('\n');
            }
        }
        Some(result)
    }

    pub fn paste_text(&mut self, text: &str) {
        self.delete_selection();

        let clean_text = text.replace("\r\n", "\n");
        let parts: Vec<&str> = clean_text.split('\n').collect();
        if parts.is_empty() { return; }

        let byte_idx = self.char_to_byte(self.cursor_row, self.cursor_col);
        let suffix = self.lines[self.cursor_row].split_off(byte_idx);

        self.lines[self.cursor_row].push_str(parts[0]);
        self.cursor_col += parts[0].chars().count();

        if parts.len() > 1 {
            for i in 1..parts.len() {
                self.lines.insert(self.cursor_row + i, parts[i].to_string());
            }
            let last_idx = self.cursor_row + parts.len() - 1;
            self.lines[last_idx].push_str(&suffix);
            
            self.cursor_row = last_idx;
            self.cursor_col = parts[parts.len() - 1].chars().count();
        } else {
            self.lines[self.cursor_row].push_str(&suffix);
        }

        self.modified = true;
        self.preferred_col = None;
        self.completion.close();
        self.selection_anchor = None;
    }

    pub fn insert_char(&mut self, c: char, auto_pair: bool) {
        self.preferred_col = None;
        if c == '\t' {
            if self.selection_anchor.is_some() {
                self.delete_selection();
            }
            for _ in 0..4 {
                let byte_idx = self.char_to_byte(self.cursor_row, self.cursor_col);
                self.lines[self.cursor_row].insert(byte_idx, ' ');
                self.cursor_col += 1;
            }
            self.modified = true;
            self.completion.close();
            return;
        }

        // 【新增】：配对映射（开括号 → 闭括号；引号自配）
        let pair = match c {
            '(' => Some(')'),
            '[' => Some(']'),
            '{' => Some('}'),
            '"' => Some('"'),
            '\'' => Some('\''),
            _ => None,
        };

        // (1) 有选区且是开括号/引号：包裹选区
        if let Some(close) = pair {
            if self.selection_anchor.is_some() {
                if let Some(((sr, sc), (er, ec))) = self.selection_range() {
                    // 先插闭合符（位置靠后不影响起始位置）
                    let end_byte = self.char_to_byte(er, ec);
                    self.lines[er].insert(end_byte, close);
                    let start_byte = self.char_to_byte(sr, sc);
                    self.lines[sr].insert(start_byte, c);
                    // 光标放到闭合符后面
                    if sr == er {
                        self.cursor_row = sr;
                        self.cursor_col = ec + 2;
                    } else {
                        self.cursor_row = er;
                        self.cursor_col = ec + 1;
                    }
                    self.selection_anchor = None;
                    self.modified = true;
                    self.completion.close();
                    return;
                }
            }
        }

        // (2) 跳过闭合符：光标后的字符正好是 c 时，光标右移一格不插入
        if matches!(c, ')' | ']' | '}' | '"' | '\'') {
            if let Some(next) = self.char_at(self.cursor_row, self.cursor_col) {
                if next == c {
                    // 如果有选区先清掉（防止残留）
                    self.selection_anchor = None;
                    self.cursor_col += 1;
                    self.modified = true;
                    self.completion.close();
                    return;
                }
            }
        }

        // (3) 决定是否配对插入
        // 已有选区：正常插入（非开括号的情况）
        if self.selection_anchor.is_some() {
            self.delete_selection();
        }

        let should_pair = auto_pair && match c {
            '(' | '[' | '{' => true,
            '"' | '\'' => {
                // 引号：只有前一个字符不是标识符字符时才配对
                // 避免在已有字符串内部输入引号时误配
                let prev = if self.cursor_col > 0 {
                    self.char_at(self.cursor_row, self.cursor_col - 1)
                } else {
                    None
                };
                let prev_is_id = prev.map_or(false, |ch| ch.is_alphanumeric() || ch == '_');
                !prev_is_id
            }
            _ => false,
        };

        let byte_idx = self.char_to_byte(self.cursor_row, self.cursor_col);
        if should_pair {
            if let Some(close) = pair {
                self.lines[self.cursor_row].insert(byte_idx, c);
                self.lines[self.cursor_row].insert(byte_idx + c.len_utf8(), close);
                self.cursor_col += 1; // 光标在中间
            }
        } else {
            self.lines[self.cursor_row].insert(byte_idx, c);
            self.cursor_col += 1;
        }
        self.modified = true;

        if c.is_alphanumeric() || c == '_' {
            let line_clone = self.lines[self.cursor_row].clone();
            self.completion.trigger(&line_clone, self.cursor_col, self.language, &self.lines, self.cursor_row);
        } else {
            self.completion.close();
        }
    }

    pub fn insert_newline(&mut self, auto_indent: bool, tab_width: usize) {
        if self.selection_anchor.is_some() {
            self.delete_selection();
        }
        self.preferred_col = None;

        let prev_ch = if self.cursor_col > 0 {
            self.char_at(self.cursor_row, self.cursor_col - 1)
        } else { None };
        let next_ch = self.char_at(self.cursor_row, self.cursor_col);
        let line_len = self.current_line_len();

        let expand_info: Option<(usize, usize)> =
            if prev_ch == Some('{') && next_ch == Some('}') {
                Some((self.cursor_col - 1, self.cursor_col))
            } else if prev_ch == Some('}')
                && self.cursor_col >= 2
                && self.char_at(self.cursor_row, self.cursor_col - 2) == Some('{')
                && self.cursor_col == line_len
            {
                Some((self.cursor_col - 2, self.cursor_col - 1))
            } else { None };

        if let Some((brace_col, close_col)) = expand_info {
            let base_indent: usize = self.lines[self.cursor_row]
                .chars().take_while(|c| *c == ' ').count();
            let step = if auto_indent { tab_width } else { 0 };
            let new_indent = base_indent + step;

            let brace_byte = self.char_to_byte(self.cursor_row, brace_col);
            let close_byte = self.char_to_byte(self.cursor_row, close_col);

            let left = self.lines[self.cursor_row][..brace_byte + 1].to_string();
            let right = self.lines[self.cursor_row][close_byte..].to_string();

            self.lines[self.cursor_row] = left;
            self.lines.insert(self.cursor_row + 1, " ".repeat(new_indent));
            self.lines.insert(self.cursor_row + 2, format!("{}{}", " ".repeat(base_indent), right));

            self.cursor_row += 1;
            self.cursor_col = new_indent;
            self.modified = true;
            self.completion.close();
            return;
        }

        let byte_idx = self.char_to_byte(self.cursor_row, self.cursor_col);
        let base_indent: usize = self.lines[self.cursor_row]
            .chars().take_while(|c| *c == ' ').count();
        let mut indent = base_indent;

        if auto_indent {
            let line = &self.lines[self.cursor_row];
            let prefix = line[..byte_idx].trim_end();
            if prefix.ends_with('{')
                || (self.language == Language::Python && prefix.ends_with(':'))
            {
                indent += tab_width;
            }
        }

        let rest = self.lines[self.cursor_row].split_off(byte_idx);
        self.lines.insert(self.cursor_row + 1, format!("{}{}", " ".repeat(indent), rest));
        self.cursor_row += 1;
        self.cursor_col = indent;
        self.modified = true;
        self.completion.close();
    }

    pub fn backspace(&mut self) {
        if self.selection_anchor.is_some() {
            self.delete_selection();
            return;
        }
        self.preferred_col = None;
        if self.cursor_col > 0 {
            // 【新增】：配对删除 —— 光标前是开符、光标后是闭合符时一起删
            let prev_ch = self.char_at(self.cursor_row, self.cursor_col - 1);
            let cur_ch = self.char_at(self.cursor_row, self.cursor_col);
            let is_pair = match (prev_ch, cur_ch) {
                (Some('('), Some(')')) | (Some('['), Some(']'))
                | (Some('{'), Some('}')) | (Some('"'), Some('"'))
                | (Some('\''), Some('\'')) => true,
                _ => false,
            };
            if is_pair {
                let s = self.char_to_byte(self.cursor_row, self.cursor_col - 1);
                let e = self.char_to_byte(self.cursor_row, self.cursor_col + 1);
                self.lines[self.cursor_row].replace_range(s..e, "");
                self.cursor_col -= 1;
                self.modified = true;
            } else {
                let prev = self.cursor_col - 1;
                let s = self.char_to_byte(self.cursor_row, prev);
                let e = self.char_to_byte(self.cursor_row, self.cursor_col);
                self.lines[self.cursor_row].replace_range(s..e, "");
                self.cursor_col = prev;
                self.modified = true;
            }
        } else if self.cursor_row > 0 {
            let cur = self.lines.remove(self.cursor_row);
            self.cursor_row -= 1;
            let prev_len = self.current_line_len();
            self.lines[self.cursor_row].push_str(&cur);
            self.cursor_col = prev_len;
            self.modified = true;
        }
        self.completion.close();
        if self.cursor_col > 0 {
            let line_clone = self.lines[self.cursor_row].clone();
            self.completion.trigger(&line_clone, self.cursor_col, self.language, &self.lines, self.cursor_row);
        }
    }

    pub fn commit_completion(&mut self) -> bool {
        if !self.completion.active { return false; }
        let word = match self.completion.current() { Some(w) => w.to_string(), None => return false };

        let line = &self.lines[self.cursor_row];
        let start = word_start_col(line, self.cursor_col);
        let chars: Vec<char> = line.chars().collect();
        let before: String = chars[..start].iter().collect();
        let after: String = chars[self.cursor_col..].iter().collect();

        // 【实时模板展开】
        if let Some(tpl) = snippet::snippet_template(self.language, &word) {
            let before_pure = before.chars().all(|c| c == ' ');
            let base_indent = if before_pure { before.chars().count() } else { 0 };
            let expanded = snippet::expand_template(tpl, base_indent);

            let mut new_lines = expanded.lines.clone();
            if !before_pure {
                if let Some(first) = new_lines.get_mut(0) {
                    *first = format!("{}{}", before, first.trim_start_matches(' '));
                }
            }
            if !after.is_empty() {
                if let Some(last) = new_lines.last_mut() {
                    last.push_str(&after);
                }
            }

            let start_row = self.cursor_row;
            let end_row = start_row + new_lines.len().saturating_sub(1);

            self.lines[start_row] = new_lines[0].clone();
            for (i, l) in new_lines.into_iter().enumerate().skip(1) {
                self.lines.insert(start_row + i, l);
            }

            // 找第一个 var 的首次出现（扫描插入后的实际文本）
            if let Some(first_var) = tpl.vars.first() {
                let var_len = first_var.chars().count();
                let mut first_pos: Option<(usize, usize)> = None;
                for row in start_row..=end_row {
                    if let Some(pos) = find_word_in_line(&self.lines[row], first_var) {
                        first_pos = Some((row, pos));
                        break;
                    }
                }
                if let Some((fr, fc)) = first_pos {
                    self.selection_anchor = Some((fr, fc));
                    self.cursor_row = fr;
                    self.cursor_col = fc + var_len;
                    // end_pos：从模板相对坐标算，基行偏移 start_row
                    let rel_end = expanded.end_pos;
                    let abs_end = (start_row + rel_end.0, rel_end.1);
                    self.snippet = Some(SnippetSession {
                        vars: tpl.vars.iter().map(|s| s.to_string()).collect(),
                        current: 0,
                        placeholder_start: (fr, fc),
                        start_row,
                        end_row,
                        end_pos: abs_end,
                        is_rename: false,
                        original_lines: None,
                    });
                } else {
                    // 找不到 var，跳到 end_pos 并结束
                    let rel_end = expanded.end_pos;
                    self.cursor_row = start_row + rel_end.0;
                    self.cursor_col = rel_end.1;
                    self.selection_anchor = None;
                }
            } else {
                // 无 var 的模板：直接落到 END
                let rel_end = expanded.end_pos;
                self.cursor_row = start_row + rel_end.0;
                self.cursor_col = rel_end.1;
                self.selection_anchor = None;
            }

            self.preferred_col = None;
            self.modified = true;
            self.completion.close();
            return true;
        }

        // 普通单词补全
        self.lines[self.cursor_row] = format!("{}{}{}", before, word, after);
        self.cursor_col = start + word.chars().count();
        self.preferred_col = None;
        self.modified = true;
        self.completion.close();
        true
    }

    // ===== 实时模板 / 重命名公共逻辑 =====

    pub fn advance_snippet(&mut self) {
        self.sync_snippet_var();
        let Some(session) = self.snippet.as_mut() else { return };
        session.current += 1;

        if session.current >= session.vars.len() {
            let end_pos = session.end_pos;
            self.snippet = None;
            self.cursor_row = end_pos.0;
            self.cursor_col = end_pos.1;
            self.selection_anchor = None;
            return;
        }

        let next_var = session.vars[session.current].clone();
        let start_row = session.start_row;
        let end_row = session.end_row;
        for row in start_row..=end_row {
            if let Some(pos) = find_word_in_line(&self.lines[row], &next_var) {
                self.selection_anchor = Some((row, pos));
                self.cursor_row = row;
                self.cursor_col = pos + next_var.chars().count();
                if let Some(session) = self.snippet.as_mut() {
                    session.placeholder_start = (row, pos);
                }
                return;
            }
        }
        self.snippet = None;
        self.selection_anchor = None;
    }

    pub fn confirm_snippet(&mut self) {
        self.sync_snippet_var();
        self.snippet = None;
        self.selection_anchor = None;
    }

    pub fn cancel_snippet(&mut self) {
        let Some(session) = self.snippet.take() else { return };
        if session.is_rename {
            if let Some(lines) = session.original_lines {
                self.lines = lines;
            }
            self.cursor_row = session.end_pos.0;
            self.cursor_col = session.end_pos.1;
        }
        self.selection_anchor = None;
    }

    fn sync_snippet_var(&mut self) {
        let Some(session) = self.snippet.as_ref() else { return };
        let cur = session.current;
        if cur >= session.vars.len() { return; }
        let old_val = session.vars[cur].clone();
        let (p_row, p_col) = session.placeholder_start;
        let start_row = session.start_row;
        let end_row = session.end_row;

        if self.cursor_row != p_row { return; }
        if self.cursor_col <= p_col { return; }

        let new_val_len = self.cursor_col - p_col;
        let new_val: String = self.lines[p_row].chars().skip(p_col).take(new_val_len).collect();
        if new_val.is_empty() || new_val == old_val { return; }

        let old_len = old_val.chars().count();
        let new_len = new_val.chars().count();
        let ph_end = p_col + new_len;

        let mut matches: Vec<(usize, usize)> = Vec::new();
        for row in start_row..=end_row {
            let line = &self.lines[row];
            let mut sf = 0usize;
            while let Some(rel) = line[sf..].find(&old_val) {
                let abs = sf + rel;
                let cc = line[..abs].chars().count();
                let prev = line[..abs].chars().last();
                let after_b = abs + old_val.len();
                let next = line[after_b..].chars().next();
                let at_s = prev.map_or(true, |c| !c.is_alphanumeric() && c != '_');
                let at_e = next.map_or(true, |c| !c.is_alphanumeric() && c != '_');
                if at_s && at_e {
                    let overlaps = row == p_row && cc + old_len > p_col && cc < ph_end;
                    if !overlaps {
                        matches.push((row, cc));
                    }
                }
                sf = abs + old_val.len();
                if sf >= line.len() { break; }
            }
        }

        for (row, col) in matches.into_iter().rev() {
            let b = self.char_to_byte(row, col);
            let e = b + old_val.len();
            self.lines[row].replace_range(b..e, &new_val);
        }

        if let Some(session) = self.snippet.as_mut() {
            session.vars[cur] = new_val;
        }
        self.modified = true;
    }

    pub fn start_rename(&mut self) -> bool {
        let row = self.cursor_row;
        let col = self.cursor_col;
        if row >= self.lines.len() { return false; }
        let line = &self.lines[row];
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() { return false; }

        let is_ident = |ch: char| ch.is_alphanumeric() || ch == '_';
        let mut start = col.min(chars.len().saturating_sub(1));
        if !is_ident(chars[start]) {
            if start > 0 && is_ident(chars[start - 1]) {
                start -= 1;
            } else { return false; }
        }
        while start > 0 && is_ident(chars[start - 1]) { start -= 1; }
        let mut end = start;
        while end < chars.len() && is_ident(chars[end]) { end += 1; }
        let ident: String = chars[start..end].iter().collect();
        if ident.is_empty() { return false; }

        let mut first: Option<(usize, usize)> = None;
        let mut last_row = 0usize;
        for r in 0..self.lines.len() {
            let mut sf = 0usize;
            while let Some(p) = find_word_from(&self.lines[r], &ident, sf) {
                if first.is_none() { first = Some((r, p)); }
                last_row = r;
                sf = p + ident.chars().count();
            }
        }

        let Some((fr, fc)) = first else { return false; };
        let original = self.lines.clone();
        let cursor_backup = (self.cursor_row, self.cursor_col);

        self.snippet = Some(SnippetSession {
            vars: vec![ident.clone()],
            current: 0,
            placeholder_start: (fr, fc),
            start_row: 0,
            end_row: last_row,
            end_pos: cursor_backup,
            is_rename: true,
            original_lines: Some(original),
        });
        self.selection_anchor = Some((fr, fc));
        self.cursor_row = fr;
        self.cursor_col = fc + ident.chars().count();
        true
    }

    pub fn indent(&mut self, tab_width: usize) {
        self.preferred_col = None;
        let (s, e) = match self.selection_range() {
            Some(((sr, _), (er, _))) => (sr, er),
            None => (self.cursor_row, self.cursor_row),
        };
        for r in s..=e {
            if r < self.lines.len() { self.lines[r].insert_str(0, &" ".repeat(tab_width)); }
        }
        self.cursor_col += tab_width as usize;
        self.selection_anchor = None;
        self.modified = true;
    }

    pub fn unindent(&mut self, tab_width: usize) {
        self.preferred_col = None;
        let (s, e) = match self.selection_range() {
            Some(((sr, _), (er, _))) => (sr, er),
            None => (self.cursor_row, self.cursor_row),
        };
        for r in s..=e {
            if r < self.lines.len() {
                let line = &self.lines[r];
                let mut remove = 0;
                for (i, ch) in line.chars().take(tab_width).enumerate() {
                    if ch == ' ' { remove += 1; }
                    else if ch == '\t' { remove = i + 1; break; }
                    else { break; }
                }
                if remove > 0 { self.lines[r].drain(..remove); }
            }
        }
        self.cursor_col = self.cursor_col.saturating_sub(tab_width as usize);
        self.selection_anchor = None;
        self.modified = true;
    }

    pub fn move_left(&mut self) {
        self.preferred_col = None;
        if self.cursor_col > 0 { self.cursor_col -= 1; }
        else if self.cursor_row > 0 { self.cursor_row -= 1; self.cursor_col = self.current_line_len(); }
    }

    pub fn move_right(&mut self) {
        self.preferred_col = None;
        if self.cursor_col < self.current_line_len() { self.cursor_col += 1; }
        else if self.cursor_row + 1 < self.lines.len() { self.cursor_row += 1; self.cursor_col = 0; }
    }

    pub fn move_up(&mut self) {
        if self.cursor_row > 0 {
            self.cursor_row -= 1;
            let target_col = self.preferred_col.unwrap_or(self.cursor_col);
            let len = self.current_line_len();
            self.cursor_col = target_col.min(len);
            self.preferred_col = Some(target_col);
        }
    }

    pub fn move_down(&mut self) {
        if self.cursor_row + 1 < self.lines.len() {
            self.cursor_row += 1;
            let target_col = self.preferred_col.unwrap_or(self.cursor_col);
            let len = self.current_line_len();
            self.cursor_col = target_col.min(len);
            self.preferred_col = Some(target_col);
        }
    }

    pub fn move_home(&mut self) {
        self.preferred_col = None;
        self.cursor_col = 0;
    }

    pub fn move_end(&mut self) {
        self.preferred_col = None;
        self.cursor_col = self.current_line_len();
    }

    pub fn move_file_start(&mut self) {
        self.preferred_col = None;
        self.cursor_row = 0;
        self.cursor_col = 0;
    }

    pub fn move_file_end(&mut self) {
        self.preferred_col = None;
        if !self.lines.is_empty() {
            self.cursor_row = self.lines.len() - 1;
            self.cursor_col = self.current_line_len();
        }
    }

    pub fn set_scroll_y(&mut self, target_y: usize, view_h: usize) {
        let max = self.lines.len().saturating_sub(view_h);
        self.scroll_y = target_y.min(max);
        self.clamp_cursor_to_viewport(view_h);
    }

    pub fn scroll_up(&mut self, lines: usize, view_h: usize) {
        if view_h == 0 { return; }
        self.scroll_y = self.scroll_y.saturating_sub(lines);
        self.clamp_cursor_to_viewport(view_h);
    }

    pub fn scroll_down(&mut self, lines: usize, view_h: usize) {
        if view_h == 0 { return; }
        let max = self.lines.len().saturating_sub(view_h);
        self.scroll_y = (self.scroll_y + lines).min(max);
        self.clamp_cursor_to_viewport(view_h);
    }

    fn clamp_cursor_to_viewport(&mut self, view_h: usize) {
        if self.cursor_row < self.scroll_y { self.cursor_row = self.scroll_y; }
        else if self.cursor_row >= self.scroll_y + view_h { self.cursor_row = self.scroll_y + view_h - 1; }
        let len = self.current_line_len();
        if self.cursor_col > len { 
            self.cursor_col = len; 
        }
    }

    pub fn ensure_cursor_visible(&mut self, view_h: usize, view_w: usize) {
        if view_h == 0 || view_w == 0 { return; }
        if self.cursor_row < self.scroll_y { self.scroll_y = self.cursor_row; }
        else if self.cursor_row >= self.scroll_y + view_h { self.scroll_y = self.cursor_row + 1 - view_h; }
        let max = self.lines.len().saturating_sub(view_h);
        self.scroll_y = self.scroll_y.min(max);

        if self.cursor_col < self.scroll_x { self.scroll_x = self.cursor_col; }
        else if self.cursor_col >= self.scroll_x + view_w { self.scroll_x = self.cursor_col + 1 - view_w; }
    }
}


fn find_word_in_line(line: &str, word: &str) -> Option<usize> {
    find_word_from(line, word, 0)
}

fn find_word_from(line: &str, word: &str, from_char: usize) -> Option<usize> {
    let byte_start = line.char_indices().nth(from_char).map(|(i, _)| i).unwrap_or(line.len());
    let mut sf = byte_start;
    while let Some(rel) = line[sf..].find(word) {
        let abs = sf + rel;
        let cc = line[..abs].chars().count();
        let prev = line[..abs].chars().last();
        let after_b = abs + word.len();
        let next = line[after_b..].chars().next();
        let at_s = prev.map_or(true, |c| !c.is_alphanumeric() && c != '_');
        let at_e = next.map_or(true, |c| !c.is_alphanumeric() && c != '_');
        if at_s && at_e {
            return Some(cc);
        }
        sf = abs + word.len();
        if sf >= line.len() { break; }
    }
    None
}

