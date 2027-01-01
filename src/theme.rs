//! Theme runtime loader. Selection in data/theme/selection.txt.
//! Sources are `data/theme/<name>.txt` files.

use std::io::Write;

include!(concat!(env!("OUT_DIR"), "/theme_colors.rs"));
include!(concat!(env!("OUT_DIR"), "/runtime_theme.rs"));

pub static THEME_NAMES: &[&str] = &[
    "dark", "light", "solarized_dark", "gruvbox", "custom",
];

pub fn theme_path(name: &str) -> std::path::PathBuf {
    if name == "custom" {
        crate::paths::theme_custom_txt()
    } else {
        crate::paths::theme_builtin_txt(name)
    }
}

pub fn theme_display_name(name: &str) -> crate::i18n::Msg {
    use crate::i18n::*;
    match name {
        "dark" => MSG_THEME_DARK,
        "light" => MSG_THEME_LIGHT,
        "solarized_dark" => MSG_THEME_SOLARIZED_DARK,
        "gruvbox" => MSG_THEME_GRUVBOX,
        "custom" => MSG_THEME_CUSTOM,
        _ => MSG_THEME_DARK,
    }
}

pub fn load_selection() -> String {
    if let Ok(s) = std::fs::read_to_string(crate::paths::theme_selection()) {
        let name = s.trim().to_string();
        if name == "custom" && !crate::paths::theme_custom_txt().exists() {
            let _ = crate::paths::ensure_theme_dir();
            let _ = std::fs::write(crate::paths::theme_selection(), "dark");
            return "dark".to_string();
        }
        if THEME_NAMES.contains(&name.as_str()) {
            return name;
        }
    }
    let _ = crate::paths::ensure_theme_dir();
    let _ = std::fs::write(crate::paths::theme_selection(), "dark");
    "dark".to_string()
}

pub fn save_selection(name: &str) {
    let _ = crate::paths::ensure_theme_dir();
    let _ = std::fs::write(crate::paths::theme_selection(), name);
}

impl RuntimeTheme {
    pub fn load(caps: &crate::terminal_caps::TermCaps) -> Self {
        let selected = load_selection();
        let text_path = theme_path(&selected);
        let bin_path = crate::paths::theme_active_bin();
        if let Some(p) = bin_path.parent() { let _ = std::fs::create_dir_all(p); }
        let bin_str = bin_path.to_string_lossy().into_owned();

        if let Ok(src) = std::fs::read_to_string(&text_path) {
            let entries = crate::theme_io::parse_text(&src);
            if !entries.is_empty() {
                let _ = crate::theme_io::write_file(&bin_str, &entries);
            }
        }

        let mut theme = Self::build(caps);
        if let Ok(entries) = crate::theme_io::read_file(&bin_str) {
            for e in entries {
                let base = e.key.to_lowercase();
                let ansi = caps.downgrade_color(e.color, e.is_bg);
                theme.apply(&base, ansi, e.color);
            }
        }
        theme
    }
}

pub fn emit_cursor_osc(theme: &RuntimeTheme, out: &mut impl Write) -> std::io::Result<()> {
    let (r, g, b) = crate::terminal_caps::color_to_rgb(theme.ui_fg_color);
    write!(out, "\x1b]12;#{:02x}{:02x}{:02x}\x07", r, g, b)?;
    out.flush()
}

pub fn reset_cursor_osc(out: &mut impl Write) -> std::io::Result<()> {
    write!(out, "\x1b]112\x07")?;
    out.flush()
}
