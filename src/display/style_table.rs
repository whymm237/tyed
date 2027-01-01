use super::cell::{StyleColor, StyleEntry};
use std::collections::HashMap;

pub struct StyleTable {
    entries: Vec<StyleEntry>,
    ansi: Vec<String>,
    lookup: HashMap<StyleEntry, u16>,
}

impl StyleTable {
    pub fn new() -> Self {
        let mut t = StyleTable {
            entries: Vec::new(),
            ansi: Vec::new(),
            lookup: HashMap::new(),
        };
        t.intern(StyleEntry::UNSET);
        t
    }

    pub fn intern(&mut self, entry: StyleEntry) -> u16 {
        if let Some(&idx) = self.lookup.get(&entry) { return idx; }
        let idx = self.entries.len() as u16;
        let seq = compile_sgr(&entry);
        self.entries.push(entry);
        self.ansi.push(seq);
        self.lookup.insert(entry, idx);
        idx
    }

    pub fn ansi(&self, idx: u16) -> &str {
        self.ansi.get(idx as usize).map(|s| s.as_str()).unwrap_or("")
    }

#[allow(dead_code)]
    pub fn entry(&self, idx: u16) -> Option<&StyleEntry> {
        self.entries.get(idx as usize)
    }
}

fn compile_sgr(e: &StyleEntry) -> String {
    // 全 Unset 且无属性 → 纯 reset（EMPTY cell 用）
    let is_unset = matches!(e.fg, StyleColor::Unset)
        && matches!(e.bg, StyleColor::Unset)
        && !e.bold && !e.italic && !e.underline && !e.reverse;
    if is_unset {
        return "\x1b[0m".to_string();
    }
    let mut parts: Vec<String> = Vec::with_capacity(6);
    parts.push("0".to_string());
    match e.fg {
        StyleColor::Unset | StyleColor::Default => parts.push("39".to_string()),
        StyleColor::Index(i) => {
            if i < 8 { parts.push((30 + i).to_string()); }
            else if i < 16 { parts.push((90 + i - 8).to_string()); }
            else { parts.push(format!("38;5;{}", i)); }
        }
        StyleColor::Rgb(r, g, b) => parts.push(format!("38;2;{};{};{}", r, g, b)),
    }
    match e.bg {
        StyleColor::Unset | StyleColor::Default => parts.push("49".to_string()),
        StyleColor::Index(i) => {
            if i < 8 { parts.push((40 + i).to_string()); }
            else if i < 16 { parts.push((100 + i - 8).to_string()); }
            else { parts.push(format!("48;5;{}", i)); }
        }
        StyleColor::Rgb(r, g, b) => parts.push(format!("48;2;{};{};{}", r, g, b)),
    }
    if e.bold { parts.push("1".into()); }
    if e.italic { parts.push("3".into()); }
    if e.underline { parts.push("4".into()); }
    if e.reverse { parts.push("7".into()); }
    format!("\x1b[{}m", parts.join(";"))
}
