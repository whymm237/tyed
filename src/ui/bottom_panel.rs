use crate::app::{App, BottomTab};
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Color, Print, SetBackgroundColor, SetForegroundColor};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use unicode_width::UnicodeWidthStr;

static CACHE_HASH: AtomicU64 = AtomicU64::new(0);

pub fn invalidate() {
    CACHE_HASH.store(u64::MAX, Ordering::Relaxed);
}

fn get_ansi_fg(color: vt100::Color) -> String {
    match color {
        vt100::Color::Default => "39".to_string(),
        vt100::Color::Idx(i) => match i {
            0..=7 => (30 + i).to_string(),
            8..=15 => (90 + i - 8).to_string(),
            _ => format!("38;5;{}", i),
        },
        vt100::Color::Rgb(r, g, b) => format!("38;2;{};{};{}", r, g, b),
    }
}
fn get_ansi_bg(color: vt100::Color) -> String {
    match color {
        vt100::Color::Default => "49".to_string(),
        vt100::Color::Idx(i) => match i {
            0..=7 => (40 + i).to_string(),
            8..=15 => (100 + i - 8).to_string(),
            _ => format!("48;5;{}", i),
        },
        vt100::Color::Rgb(r, g, b) => format!("48;2;{};{};{}", r, g, b),
    }
}

pub fn draw(out: &mut impl Write, app: &App, term_w: u16, term_h: u16, bottom_h: u16) -> io::Result<()> {
    if !app.bottom_open || bottom_h == 0 {
        CACHE_HASH.store(u64::MAX, Ordering::Relaxed);
        return Ok(());
    }
    let by = term_h.saturating_sub(bottom_h);

    let mut hasher = DefaultHasher::new();
    term_w.hash(&mut hasher);
    bottom_h.hash(&mut hasher);
    let tab_id: u8 = match app.bottom_active_tab {
        BottomTab::Terminal => 0,
        BottomTab::Problems => 1,
        BottomTab::Output => 2,
    };
    tab_id.hash(&mut hasher);
    let chrome_hash = hasher.finish();

    let chrome_changed = chrome_hash != CACHE_HASH.load(Ordering::Relaxed);
    if chrome_changed {
        CACHE_HASH.store(chrome_hash, Ordering::Relaxed);

        queue!(
            out, MoveTo(0, by),
            SetBackgroundColor(Color::Rgb { r: 30, g: 30, b: 35 }),
            Print(" ".repeat(term_w as usize))
        )?;

        let tabs = [
            ("TERMINAL", BottomTab::Terminal),
            ("PROBLEMS", BottomTab::Problems),
            ("OUTPUT", BottomTab::Output),
        ];
        let mut x = 0;
        for (name, tab) in tabs {
            let is_active = app.bottom_active_tab == tab;
            let fg = if is_active { Color::White } else { Color::DarkGrey };
            let bg = if is_active {
                Color::Rgb { r: 45, g: 45, b: 55 }
            } else {
                Color::Rgb { r: 30, g: 30, b: 35 }
            };
            let disp = format!("  {}  ", name);
            if x + disp.len() as u16 > term_w { break; }
            queue!(out, MoveTo(x, by), SetBackgroundColor(bg), SetForegroundColor(fg), Print(&disp))?;
            x += disp.len() as u16;
        }

        if term_w > 6 {
            queue!(
                out, MoveTo(term_w - 6, by),
                SetBackgroundColor(Color::Rgb { r: 30, g: 30, b: 35 }),
                SetForegroundColor(Color::DarkGrey),
                Print(" [ = ] ")
            )?;
        }

        // 清内容区：用 Reset（49 = 与有内容默认单元格一致，避免清屏闪黑）
        let blanks = " ".repeat(term_w as usize);
        queue!(out, SetBackgroundColor(Color::Reset))?;
        for i in 1..bottom_h {
            queue!(out, MoveTo(0, by + i), Print(&blanks))?;
        }

        if let Some(pty) = &app.pty {
            pty.render_cache.borrow_mut().clear();
        }
    }

    match app.bottom_active_tab {
        BottomTab::Terminal => {
            if let Some(pty) = &app.pty {
                let screen = pty.parser.screen();
                let nrows = bottom_h.saturating_sub(1) as usize;
                let mut cache = pty.render_cache.borrow_mut();
                if cache.len() != nrows {
                    cache.resize(nrows, String::new());
                }
                for row in 0..nrows {
                    let mut line = String::new();
                    let mut current_style = String::new();
                    let mut col: u16 = 0;
                    let mut visual_width: u16 = 0;
                    while col < term_w && visual_width < term_w {
                        if let Some(cell) = screen.cell(row as u16, col) {
                            let contents = cell.contents();
                            let is_blank = contents.trim().is_empty();
                            let fg = get_ansi_fg(cell.fgcolor());
                            // 【修复】：你的终端主题里 49(Default)=纯黑，40(ANSI Black)=深灰。
                            // 不要强行用 40，直接沿用 cell 自己的 bg（空 cell 默认就是 49 纯黑）。
                            let bg = get_ansi_bg(cell.bgcolor());
                            let mut style = format!("\x1b[{};{}m", fg, bg);
                            if cell.bold() {
                                style.insert_str(style.len() - 1, ";1");
                            }
                            if style != current_style {
                                line.push_str(&style);
                                current_style = style;
                            }
                            if is_blank {
                                line.push(' ');
                                col += 1;
                                visual_width += 1;
                            } else {
                                let w = UnicodeWidthStr::width(contents) as u16;
                                if w == 0 {
                                    col += 1;
                                } else {
                                    line.push_str(contents);
                                    col += w;
                                    visual_width += w;
                                }
                            }
                        } else {
                            line.push(' ');
                            col += 1;
                            visual_width += 1;
                        }
                    }
                    // 兜底补满到 term_w（用 40 = 纯黑）
                    if visual_width < term_w {
                        line.push_str("\x1b[49m");
                        while visual_width < term_w {
                            line.push(' ');
                            visual_width += 1;
                        }
                    }
                    line.push_str("\x1b[0m");
                    if cache[row] != line {
                        queue!(out, MoveTo(0, by + 1 + row as u16), Print(&line))?;
                        cache[row] = line;
                    }
                }
            } else {
                queue!(
                    out, MoveTo(2, by + 1),
                    SetBackgroundColor(Color::Reset),
                    SetForegroundColor(Color::DarkGrey),
                    Print("Terminal is not initialized.")
                )?;
            }
        }
        BottomTab::Problems => {
            if chrome_changed {
                queue!(
                    out, MoveTo(2, by + 1),
                    SetBackgroundColor(Color::Reset),
                    SetForegroundColor(Color::DarkGrey),
                    Print("No problems have been detected in the workspace.")
                )?;
            }
        }
        BottomTab::Output => {
            if chrome_changed {
                queue!(
                    out, MoveTo(2, by + 1),
                    SetBackgroundColor(Color::Reset),
                    SetForegroundColor(Color::DarkGrey),
                    Print("[Output] Task runner is idle.")
                )?;
            }
        }
    }

    Ok(())
}
