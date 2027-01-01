//! XDG paths. All tyed-generated runtime files live here,
//! never inside the user's project directory.

use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("tyed");
        }
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        return home.join(".config").join("tyed");
    }
    PathBuf::from(".tyed-config")
}

#[allow(dead_code)] pub fn cache_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("tyed");
        }
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        return home.join(".cache").join("tyed");
    }
    PathBuf::from(".tyed-cache")
}

#[allow(dead_code)] pub fn ensure_config_dir() -> std::io::Result<PathBuf> {
    let d = config_dir();
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// Where source .txt files live (bundled with the repo / binary).
pub fn data_dir() -> PathBuf {
    PathBuf::from("data")
}

#[allow(dead_code)] pub fn i18n_bin() -> PathBuf { config_dir().join("i18n.bin") }
pub fn theme_active_bin() -> PathBuf { config_dir().join("theme").join("active.bin") }
pub fn theme_selection() -> PathBuf { config_dir().join("theme").join("selection.txt") }
pub fn git_accounts() -> PathBuf { config_dir().join("git_accounts.bin") }
pub fn settings() -> PathBuf { config_dir().join("settings.txt") }

pub fn theme_custom_txt() -> PathBuf { config_dir().join("theme").join("custom.txt") }
pub fn theme_builtin_txt(name: &str) -> PathBuf {
    data_dir().join("theme").join(format!("{}.txt", name))
}
pub fn ensure_theme_dir() -> std::io::Result<PathBuf> {
    let d = config_dir().join("theme");
    std::fs::create_dir_all(&d)?;
    Ok(d)
}
