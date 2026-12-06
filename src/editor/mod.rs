mod completion;
mod selection;

pub use completion::word_start_col;
use completion::Completer;
use crate::highlight::Language;

use std::io;
use std::path::PathBuf;
use std::cell::{RefCell, Cell};

#[derive(Clone, PartialEq)]
pub struct RenderCacheItem {
    pub li: usize,
    pub line_content: String,
    pub selection: Option<(usize, usize)>,
    pub scroll_x: usize,
    pub term_w: u16,
    pub gutter_w: u16,
    pub rendered: String,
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

    pub fn insert_char(&mut self, c: char) {
        self.delete_selection();
        self.preferred_col = None;
        
        if c == '\t' {
            for _ in 0..4 {
                let byte_idx = self.char_to_byte(self.cursor_row, self.cursor_col);
                self.lines[self.cursor_row].insert(byte_idx, ' ');
                self.cursor_col += 1;
            }
            self.modified = true;
            self.completion.close();
            self.selection_anchor = None;
            return;
        }

        if c == '}' {
            let line = &self.lines[self.cursor_row];
            let before: String = line.chars().take(self.cursor_col).collect();
            if before.trim().is_empty() && before.len() >= 4 {
                self.lines[self.cursor_row].drain(..4);
                self.cursor_col -= 4;
            }
        }
        
        if c == ';' {
            let line = &self.lines[self.cursor_row];
            let before: String = line.chars().take(self.cursor_col).collect();
            let trimmed = before.trim();
            if (trimmed == "return" || trimmed == "break" || trimmed == "continue" || trimmed == "pass" || trimmed == "raise"
                || trimmed.starts_with("return ") || trimmed.starts_with("break ") || trimmed.starts_with("continue ") || trimmed.starts_with("pass ") || trimmed.starts_with("raise "))
                && before.starts_with("    ") 
            {
                self.lines[self.cursor_row].drain(..4);
                self.cursor_col -= 4;
            }
        }

        let byte_idx = self.char_to_byte(self.cursor_row, self.cursor_col);
        self.lines[self.cursor_row].insert(byte_idx, c);
        self.cursor_col += 1;
        self.modified = true;
        self.selection_anchor = None;

        if c.is_alphanumeric() || c == '_' {
            let line_clone = self.lines[self.cursor_row].clone();
            self.completion.trigger(&line_clone, self.cursor_col, self.language);
        } else {
            self.completion.close();
        }
    }

    pub fn insert_newline(&mut self) {
        self.delete_selection();
        self.preferred_col = None;
        let byte_idx = self.char_to_byte(self.cursor_row, self.cursor_col);
        let line = &self.lines[self.cursor_row];
        let mut indent = 0;
        for ch in line.chars() { if ch == ' ' { indent += 1; } else { break; } }
        
        let prefix = line[..byte_idx].trim_end();
        if prefix.ends_with('{') { 
            indent += 4; 
        } else if self.language == Language::Python && prefix.ends_with(':') {
            indent += 4;
        }

        let rest = self.lines[self.cursor_row].split_off(byte_idx);
        self.lines.insert(self.cursor_row + 1, format!("{}{}", " ".repeat(indent), rest));
        self.cursor_row += 1;
        self.cursor_col = indent;
        self.modified = true;
        self.completion.close();
        self.selection_anchor = None; // Always clear selection after newline
    }

    pub fn backspace(&mut self) {
        if self.delete_selection() {
            return;
        }
        self.preferred_col = None;
        
        if self.cursor_col > 0 {
            let line = &self.lines[self.cursor_row];
            let before: String = line.chars().take(self.cursor_col).collect();
            
            if before.trim().is_empty() && before.len() >= 4 {
                let prev = self.cursor_col - 4;
                let s = self.char_to_byte(self.cursor_row, prev);
                let e = self.char_to_byte(self.cursor_row, self.cursor_col);
                self.lines[self.cursor_row].replace_range(s..e, "");
                self.cursor_col = prev;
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
        self.selection_anchor = None;
        if self.cursor_col > 0 {
            let line_clone = self.lines[self.cursor_row].clone();
            self.completion.trigger(&line_clone, self.cursor_col, self.language);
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
        self.lines[self.cursor_row] = format!("{}{}{}", before, word, after);
        self.cursor_col = start + word.chars().count();
        self.preferred_col = None;
        self.modified = true;
        self.completion.close();
        self.selection_anchor = None;
        true
    }

    pub fn indent(&mut self) {
        self.preferred_col = None;
        let (s, e) = match self.selection_range() {
            Some(((sr, _), (er, _))) => (sr, er),
            None => (self.cursor_row, self.cursor_row),
        };
        for r in s..=e {
            if r < self.lines.len() { self.lines[r].insert_str(0, "    "); }
        }
        self.cursor_col += 4;
        self.selection_anchor = None;
        self.modified = true;
    }

    pub fn unindent(&mut self) {
        self.preferred_col = None;
        let (s, e) = match self.selection_range() {
            Some(((sr, _), (er, _))) => (sr, er),
            None => (self.cursor_row, self.cursor_row),
        };
        for r in s..=e {
            if r < self.lines.len() {
                let line = &self.lines[r];
                let mut remove = 0;
                for (i, ch) in line.chars().take(4).enumerate() {
                    if ch == ' ' { remove += 1; }
                    else if ch == '\t' { remove = i + 1; break; }
                    else { break; }
                }
                if remove > 0 { self.lines[r].drain(..remove); }
            }
        }
        self.cursor_col = self.cursor_col.saturating_sub(4);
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
