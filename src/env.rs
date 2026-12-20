#[derive(Clone, Debug)]
pub struct RunEnv {
    pub os: &'static str,
    pub is_ssh: bool,
    pub is_tty: bool,
    pub is_gui: bool,
    #[allow(dead_code)] pub is_termux: bool,
    #[allow(dead_code)] pub is_windows_terminal: bool,
    #[allow(dead_code)] pub is_touch_env: bool,
    #[allow(dead_code)] pub term: Option<String>,
}

impl RunEnv {
    pub fn detect() -> Self {
        let os = if cfg!(target_os = "windows") {
            "Windows"
        } else if cfg!(target_os = "macos") {
            "macOS"
        } else if cfg!(target_family = "unix") {
            "Linux"
        } else {
            "Unknown"
        };

        let is_ssh = std::env::var("SSH_CONNECTION").is_ok() 
            || std::env::var("SSH_CLIENT").is_ok()
            || std::env::var("SSH_TTY").is_ok();

        let term = std::env::var("TERM").ok();
        let is_tty = term.as_deref() == Some("linux");
        
        let has_display = std::env::var("DISPLAY").is_ok() 
            || std::env::var("WAYLAND_DISPLAY").is_ok();
        let is_gui = has_display && !is_tty;

        let is_termux = std::env::var("TERMUX_VERSION").is_ok();
        let is_windows_terminal = std::env::var("WT_SESSION").is_ok();
        
        let is_touch_env = is_termux 
            || is_windows_terminal 
            || std::env::var("TYED_TOUCH_MODE").map_or(false, |v| v == "1" || v.to_lowercase() == "true");

        Self {
            os,
            is_ssh,
            is_tty,
            is_gui,
            is_termux,
            is_windows_terminal,
            is_touch_env,
            term,
        }
    }

    pub fn summary(&self) -> String {
        let mode = if self.is_tty { "TTY" } else if self.is_gui { "GUI" } else { "Term" };
        let ssh = if self.is_ssh { "SSH" } else { "Local" };
        format!("{} | {} | {}", self.os, ssh, mode)
    }
}
