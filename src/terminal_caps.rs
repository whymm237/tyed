//! Runtime terminal capability detection + color downgrade.
//! profile list: data/terminal_profiles.txt → build.rs → PROFILES

use crossterm::style::Color;

include!(concat!(env!("OUT_DIR"), "/terminal_profiles.rs"));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorSupport { None, Ansi16, Ansi256, TrueColor }

pub struct TermCaps {
    #[allow(dead_code)] pub profile: &'static str,
    pub wide_chars: bool,
    pub color: ColorSupport,
}

impl TermCaps {
    pub fn detect() -> Self {
        // 1. explicit override
        if let Ok(name) = std::env::var("TYED_TERMINAL_PROFILE") {
            if let Some(caps) = Self::from_profile_name(&name.to_lowercase()) {
                return caps;
            }
        }

        let term = std::env::var("TERM").unwrap_or_default();

        // 2. TERM=dumb
        if term == "dumb" {
            if let Some(caps) = Self::from_profile_name("dumb") {
                return caps;
            }
        }

        // 3. wide chars: LANG / LC_ALL / LC_CTYPE contains utf-8
        let locale = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LC_CTYPE"))
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_default()
            .to_lowercase();
        let is_wt = std::env::var("WT_SESSION").is_ok();
        let is_termux = std::env::var("TERMUX_VERSION").is_ok();
        let wide_chars = locale.contains("utf-8") || locale.contains("utf8") || locale.contains("utf")
            || is_wt || is_termux;

        // 4. color depth
        let colorterm = std::env::var("COLORTERM").unwrap_or_default().to_lowercase();
        let color = if colorterm == "truecolor" || colorterm == "24bit" {
            ColorSupport::TrueColor
        } else if term.contains("256color") {
            ColorSupport::Ansi256
        } else if !term.is_empty() && term != "dumb" {
            ColorSupport::Ansi16
        } else {
            ColorSupport::Ansi16
        };

        Self { profile: "auto", wide_chars, color }
    }

    fn from_profile_name(name: &str) -> Option<Self> {
        for &(pname, wide, color) in PROFILES {
            if pname == name {
                return Some(Self {
                    profile: pname,
                    wide_chars: wide,
                    color: match color {
                        "none" => ColorSupport::None,
                        "ansi16" => ColorSupport::Ansi16,
                        "ansi256" => ColorSupport::Ansi256,
                        "truecolor" => ColorSupport::TrueColor,
                        _ => ColorSupport::Ansi16,
                    },
                });
            }
        }
        None
    }

    /// 字符显示宽度：wide_chars=false 时一律按 1 列
    pub fn char_width(&self, c: char) -> usize {
        if !self.wide_chars {
            return 1;
        }
        use unicode_width::UnicodeWidthChar;
        UnicodeWidthChar::width(c).unwrap_or(1).max(1)
    }

    /// 按 color 能力把 crossterm Color 降级成 ANSI 串
    pub fn downgrade_color(&self, color: Color, is_bg: bool) -> String {
        // 【修复】：Reset = "终端默认"，必须发 49/39，不能当 (255,255,255) 渲成白色
        if matches!(color, Color::Reset) {
            return match self.color {
                ColorSupport::None => String::new(),
                _ => if is_bg { "\x1b[49m".to_string() } else { "\x1b[39m".to_string() },
            };
        }
        match self.color {
            ColorSupport::None => String::new(),
            ColorSupport::Ansi16 => {
                let (r, g, b) = color_to_rgb(color);
                let idx = nearest_16(r, g, b);
                if is_bg { ansi16_bg(idx) } else { ansi16_fg(idx) }
            }
            ColorSupport::Ansi256 => {
                let (r, g, b) = color_to_rgb(color);
                let n = nearest_256(r, g, b);
                if is_bg { format!("\x1b[48;5;{}m", n) } else { format!("\x1b[38;5;{}m", n) }
            }
            ColorSupport::TrueColor => {
                let (r, g, b) = color_to_rgb(color);
                if is_bg {
                    format!("\x1b[48;2;{};{};{}m", r, g, b)
                } else {
                    format!("\x1b[38;2;{};{};{}m", r, g, b)
                }
            }
        }
    }
}

// crossterm Color → RGB (见 crossterm 源码，Bright=普通名，Dark=暗色，Grey=普通白)
pub fn color_to_rgb(c: Color) -> (u8, u8, u8) {
    use Color::*;
    match c {
        Rgb { r, g, b } => (r, g, b),
        Black => (0, 0, 0),
        DarkGrey => (128, 128, 128),
        Red => (255, 0, 0),
        DarkRed => (128, 0, 0),
        Green => (0, 255, 0),
        DarkGreen => (0, 128, 0),
        Yellow => (255, 255, 0),
        DarkYellow => (128, 128, 0),
        Blue => (0, 0, 255),
        DarkBlue => (0, 0, 128),
        Magenta => (255, 0, 255),
        DarkMagenta => (128, 0, 128),
        Cyan => (0, 255, 255),
        DarkCyan => (0, 128, 128),
        White => (255, 255, 255),
        Grey => (192, 192, 192),
        Reset => (255, 255, 255),
        AnsiValue(n) => ansi256_to_rgb(n),
    }
}

fn ansi256_to_rgb(n: u8) -> (u8, u8, u8) {
    if n < 16 {
        match n {
            0 => (0, 0, 0), 1 => (128, 0, 0), 2 => (0, 128, 0), 3 => (128, 128, 0),
            4 => (0, 0, 128), 5 => (128, 0, 128), 6 => (0, 128, 128), 7 => (192, 192, 192),
            8 => (128, 128, 128), 9 => (255, 0, 0), 10 => (0, 255, 0), 11 => (255, 255, 0),
            12 => (0, 0, 255), 13 => (255, 0, 255), 14 => (0, 255, 255), 15 => (255, 255, 255),
            _ => (0, 0, 0),
        }
    } else if n < 232 {
        let n = n - 16;
        let r = (n / 36) * 51;
        let g = ((n / 6) % 6) * 51;
        let b = (n % 6) * 51;
        (r, g, b)
    } else {
        let level = (n - 232) * 10 + 8;
        (level, level, level)
    }
}

fn nearest_16(r: u8, g: u8, b: u8) -> u8 {
    const PALETTE: [(u8, u8, u8); 16] = [
        (0, 0, 0), (128, 0, 0), (0, 128, 0), (128, 128, 0),
        (0, 0, 128), (128, 0, 128), (0, 128, 128), (192, 192, 192),
        (128, 128, 128), (255, 0, 0), (0, 255, 0), (255, 255, 0),
        (0, 0, 255), (255, 0, 255), (0, 255, 255), (255, 255, 255),
    ];
    let mut best = 0u8;
    let mut best_d = u32::MAX;
    for (i, &(pr, pg, pb)) in PALETTE.iter().enumerate() {
        let dr = (r as i32 - pr as i32).pow(2);
        let dg = (g as i32 - pg as i32).pow(2);
        let db = (b as i32 - pb as i32).pow(2);
        let d = (dr + dg + db) as u32;
        if d < best_d {
            best_d = d;
            best = i as u8;
        }
    }
    best
}

fn nearest_256(r: u8, g: u8, b: u8) -> u8 {
    let mut best = 16u8;
    let mut best_d = u32::MAX;
    for n in 16..=255u16 {
        let (pr, pg, pb) = ansi256_to_rgb(n as u8);
        let dr = (r as i32 - pr as i32).pow(2);
        let dg = (g as i32 - pg as i32).pow(2);
        let db = (b as i32 - pb as i32).pow(2);
        let d = (dr + dg + db) as u32;
        if d < best_d {
            best_d = d;
            best = n as u8;
        }
    }
    best
}

fn ansi16_fg(idx: u8) -> String {
    if idx < 8 { format!("\x1b[{}m", 30 + idx) } else { format!("\x1b[{}m", 90 + (idx - 8)) }
}
fn ansi16_bg(idx: u8) -> String {
    if idx < 8 { format!("\x1b[{}m", 40 + idx) } else { format!("\x1b[{}m", 100 + (idx - 8)) }
}
