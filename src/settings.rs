use std::fs;
use crate::i18n::*;

fn settings_path() -> std::path::PathBuf { crate::paths::settings() }

#[derive(Clone, Debug)]
pub struct Settings {
    pub tab_width: u8,
    pub auto_indent: bool,
    pub auto_pair: bool,
    pub line_numbers: bool,
    pub toast_ms: u64,
    pub language: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tab_width: 4,
            auto_indent: true,
            auto_pair: true,
            line_numbers: true,
            toast_ms: 2000,
            language: 0,
        }
    }
}

fn detect_system_lang() -> u8 {
    if let Ok(v) = std::env::var("TYED_LANG") {
        let l = v.to_lowercase();
        if l.starts_with("zh") || l == "cn" || l == "chinese" { return 1; }
        if l.starts_with("en") { return 0; }
    }
    let loc = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default()
        .to_lowercase();
    if loc.starts_with("zh") { 1 } else { 0 }
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Self::default();
        let mut has_lang = false;
        if let Ok(text) = fs::read_to_string(settings_path()) {
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') { continue; }
                if let Some((k, v)) = line.split_once('=') {
                    let k = k.trim();
                    let v = v.trim();
                    match k {
                        "tab_width" => if let Ok(n) = v.parse::<u8>() { s.tab_width = n.clamp(1, 16); },
                        "auto_indent" => if let Ok(b) = v.parse::<bool>() { s.auto_indent = b; },
                        "auto_pair" => if let Ok(b) = v.parse::<bool>() { s.auto_pair = b; },
                        "line_numbers" => if let Ok(b) = v.parse::<bool>() { s.line_numbers = b; },
                        "toast_ms" => if let Ok(n) = v.parse::<u64>() { s.toast_ms = n.clamp(100, 60000); },
                        "language" => {
                            has_lang = true;
                            let l = v.to_lowercase();
                            if l.starts_with("zh") || l == "cn" || l == "chinese" || l == "1" {
                                s.language = 1;
                            } else if l.starts_with("en") || l == "0" {
                                s.language = 0;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if !has_lang {
            s.language = detect_system_lang();
        }
        s
    }

    pub fn save(&self) {
        if let Some(parent) = settings_path().parent() {
            let _ = fs::create_dir_all(parent);
        }
        let lang_str = if self.language == 1 { "zh" } else { "en" };
        let content = format!(
            "# tyed settings\n\
             tab_width = {}\n\
             auto_indent = {}\n\
             auto_pair = {}\n\
             line_numbers = {}\n\
             toast_ms = {}\n\
             language = {}\n",
            self.tab_width, self.auto_indent, self.auto_pair, self.line_numbers, self.toast_ms, lang_str
        );
        let _ = fs::write(settings_path(), content);
    }

    /// 文本编辑提交：解析并应用
    pub fn try_set(&mut self, item: SettingsItem, raw: &str) -> Result<(), String> {
        let raw = raw.trim();
        if raw.is_empty() { return Err(MSG_ERR_EMPTY.to_string()); }
        match item {
            SettingsItem::TabWidth => {
                let n: u8 = raw.parse().map_err(|_| MSG_ERR_INT.to_string())?;
                if !(1..=16).contains(&n) {
                    return Err(MSG_ERR_RANGE.replace("{}", "1").replace("{}", "16"));
                }
                self.tab_width = n;
            }
            SettingsItem::ToastMs => {
                let n: u64 = raw.parse().map_err(|_| MSG_ERR_INT.to_string())?;
                if !(100..=60000).contains(&n) {
                    return Err(MSG_ERR_RANGE.replace("{}", "100").replace("{}", "60000"));
                }
                self.toast_ms = n;
            }
            SettingsItem::AutoIndent => self.auto_indent = parse_bool(raw)?,
            SettingsItem::AutoPair => self.auto_pair = parse_bool(raw)?,
            SettingsItem::LineNumbers => self.line_numbers = parse_bool(raw)?,
            SettingsItem::Language => {
                let l = raw.to_lowercase();
                if l == "zh" || l == "zh_cn" || l == "zh-cn" || l == "chinese" || l == "中文" || l == "1" {
                    self.language = 1;
                } else if l == "en" || l == "english" || l == "英文" || l == "0" {
                    self.language = 0;
                } else {
                    return Err(MSG_ERR_RANGE.replace("{}", "en").replace("{}", "zh"));
                }
            }
            SettingsItem::Theme => {
                let l = raw.to_lowercase();
                if crate::theme::THEME_NAMES.contains(&l.as_str()) {
                    crate::theme::save_selection(&l);
                } else {
                    return Err(format!("unknown theme '{}'", raw));
                }
            }
            SettingsItem::EditTheme => {}
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SettingsItem {
    TabWidth,
    AutoIndent,
    AutoPair,
    LineNumbers,
    ToastMs,
    Language,
    Theme,
    EditTheme,
}

pub static SETTINGS_ITEMS: &[SettingsItem] = &[
    SettingsItem::TabWidth,
    SettingsItem::AutoIndent,
    SettingsItem::AutoPair,
    SettingsItem::LineNumbers,
    SettingsItem::ToastMs,
    SettingsItem::Language,
    SettingsItem::Theme,
    SettingsItem::EditTheme,
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SettingsMode {
    List,
    ThemeEdit,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SettingsCategory {
    Editor,
    Interface,
    Appearance,
}

impl SettingsCategory {
    pub fn label(self) -> crate::i18n::Msg {
        match self {
            SettingsCategory::Editor => crate::i18n::MSG_SET_CATEGORY_EDITOR,
            SettingsCategory::Interface => crate::i18n::MSG_SET_CATEGORY_INTERFACE,
            SettingsCategory::Appearance => crate::i18n::MSG_SET_CATEGORY_APPEARANCE,
        }
    }
}

impl SettingsItem {
    pub fn category(self) -> SettingsCategory {
        match self {
            SettingsItem::TabWidth
            | SettingsItem::AutoIndent
            | SettingsItem::AutoPair
            | SettingsItem::LineNumbers => SettingsCategory::Editor,
            SettingsItem::ToastMs | SettingsItem::Language => SettingsCategory::Interface,
            SettingsItem::Theme | SettingsItem::EditTheme => SettingsCategory::Appearance,
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            SettingsItem::TabWidth => "T",
            SettingsItem::AutoIndent => "I",
            SettingsItem::AutoPair => "P",
            SettingsItem::LineNumbers => "#",
            SettingsItem::ToastMs => "!",
            SettingsItem::Language => "L",
            SettingsItem::Theme => "C",
            SettingsItem::EditTheme => "*",
        }
    }

    /// 返回布尔值（如果是布尔项）
    pub fn bool_value(self, s: &Settings) -> Option<bool> {
        match self {
            SettingsItem::AutoIndent => Some(s.auto_indent),
            SettingsItem::AutoPair => Some(s.auto_pair),
            SettingsItem::LineNumbers => Some(s.line_numbers),
            _ => None,
        }
    }

    pub fn is_command(self) -> bool {
        matches!(self, SettingsItem::EditTheme)
    }

    pub fn label(self) -> Msg {
        match self {
            SettingsItem::TabWidth => MSG_SET_TAB_WIDTH,
            SettingsItem::AutoIndent => MSG_SET_AUTO_INDENT,
            SettingsItem::AutoPair => MSG_SET_AUTO_PAIR,
            SettingsItem::LineNumbers => MSG_SET_LINE_NUMBERS,
            SettingsItem::ToastMs => MSG_SET_TOAST_MS,
            SettingsItem::Language => MSG_SET_LANGUAGE,
            SettingsItem::Theme => MSG_SET_THEME,
            SettingsItem::EditTheme => MSG_SET_EDIT_THEME,
        }
    }

    pub fn value_str(self, s: &Settings) -> String {
        match self {
            SettingsItem::TabWidth => MSG_SET_SPACES.replace("{}", &s.tab_width.to_string()),
            SettingsItem::AutoIndent => bool_str(s.auto_indent),
            SettingsItem::AutoPair => bool_str(s.auto_pair),
            SettingsItem::LineNumbers => bool_str(s.line_numbers),
            SettingsItem::ToastMs => MSG_SET_MS.replace("{}", &s.toast_ms.to_string()),
            SettingsItem::Language => {
                if s.language == 1 { MSG_SET_LANG_ZH.to_string() } else { MSG_SET_LANG_EN.to_string() }
            }
            SettingsItem::Theme => {
                crate::theme::theme_display_name(&crate::theme::load_selection()).get().to_string()
            }
            SettingsItem::EditTheme => String::new(),
        }
    }

    pub fn initial_edit(self, s: &Settings) -> String {
        match self {
            SettingsItem::TabWidth => s.tab_width.to_string(),
            SettingsItem::AutoIndent => if s.auto_indent { "true" } else { "false" }.to_string(),
            SettingsItem::AutoPair => if s.auto_pair { "true" } else { "false" }.to_string(),
            SettingsItem::LineNumbers => if s.line_numbers { "true" } else { "false" }.to_string(),
            SettingsItem::ToastMs => s.toast_ms.to_string(),
            SettingsItem::Language => if s.language == 1 { "zh".to_string() } else { "en".to_string() },
            SettingsItem::Theme => crate::theme::load_selection(),
            SettingsItem::EditTheme => String::new(),
        }
    }

    /// 步进（← → / Space）：循环切换值
    pub fn step(self, s: &mut Settings, forward: bool) {
        match self {
            SettingsItem::TabWidth => {
                let order = [2u8, 4, 8];
                let cur = order.iter().position(|&x| x == s.tab_width).unwrap_or(1);
                let next = if forward { (cur + 1) % order.len() } else { (cur + order.len() - 1) % order.len() };
                s.tab_width = order[next];
            }
            SettingsItem::AutoIndent => s.auto_indent = !s.auto_indent,
            SettingsItem::AutoPair => s.auto_pair = !s.auto_pair,
            SettingsItem::LineNumbers => s.line_numbers = !s.line_numbers,
            SettingsItem::ToastMs => {
                let order = [500u64, 1000, 2000, 5000];
                let cur = order.iter().position(|&x| x == s.toast_ms).unwrap_or(2);
                let next = if forward { (cur + 1) % order.len() } else { (cur + order.len() - 1) % order.len() };
                s.toast_ms = order[next];
            }
            SettingsItem::Language => {
                s.language = if s.language == 1 { 0 } else { 1 };
            }
            SettingsItem::Theme => {
                let current = crate::theme::load_selection();
                let names = crate::theme::THEME_NAMES;
                let idx = names.iter().position(|&x| x == current.as_str()).unwrap_or(0);
                let next = if forward {
                    (idx + 1) % names.len()
                } else {
                    (idx + names.len() - 1) % names.len()
                };
                crate::theme::save_selection(names[next]);
            }
            SettingsItem::EditTheme => {}
        }
    }


}

fn bool_str(b: bool) -> String {
    if b { MSG_SET_ON.to_string() } else { MSG_SET_OFF.to_string() }
}

fn parse_bool(s: &str) -> Result<bool, String> {
    match s.to_lowercase().as_str() {
        "true" | "on" | "1" | "yes" | "y" | "开" => Ok(true),
        "false" | "off" | "0" | "no" | "n" | "关" => Ok(false),
        _ => Err(MSG_ERR_BOOL.replace("{}", s)),
    }
}

#[derive(Clone)]
pub struct SettingsEdit {
    pub item: SettingsItem,
    pub buffer: String,
    pub cursor: usize,
}
