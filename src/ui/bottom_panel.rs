use crate::app::{App, BottomTab};
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Color, Print, SetBackgroundColor, SetForegroundColor};
use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};

static CACHE_HASH: AtomicU64 = AtomicU64::new(0);

pub fn invalidate() {
    CACHE_HASH.store(u64::MAX, Ordering::Relaxed);
}

fn get_ansi_fg(color: vt100::Color) -> String {
    match color {
        vt100::Color::Default => "39".to_string(),
        vt100::Color::Idx(i) => format!("38;5;{}", i),
        vt100::Color::Rgb(r, g, b) => format!("38;2;{};{};{}", r, g, b),
    }
}
fn get_ansi_bg(color: vt100::Color) -> String {
    match color {
        vt100::Color::Default => "49".to_string(),
        vt100::Color::Idx(i) => format!("48;5;{}", i),
        vt100::Color::Rgb(r, g, b) => format!("48;2;{};{};{}", r, g, b),
    }
}

pub fn draw(out: &mut impl Write, app: &App, term_w: u16, term_h: u16, bottom_h: u16) -> io::Result<()> {
    if !app.bottom_open || bottom_h == 0 { return Ok(()); }
    let by = term_h.saturating_sub(bottom_h);

    queue!(out, MoveTo(0, by), SetForegroundColor(Color::DarkGrey), Print("─".repeat(term_w as usize)))?;
    queue!(out, MoveTo(0, by), SetBackgroundColor(Color::DarkGrey), Print(" ".repeat(term_w as usize)))?;

    let tabs = [
        ("TERMINAL", BottomTab::Terminal),
        ("PROBLEMS", BottomTab::Problems),
        ("OUTPUT", BottomTab::Output),
    ];

    let mut x = 0;
    for (name, tab) in tabs {
        let is_active = app.bottom_active_tab == tab;
        let fg = if is_active { Color::White } else { Color::DarkGrey };
        let bg = if is_active { Color::Black } else { Color::DarkGrey };
        let disp = format!("  {}  ", name);
        if x + disp.len() as u16 > term_w { break; }
        queue!(out, MoveTo(x, by), SetBackgroundColor(bg), SetForegroundColor(fg), Print(&disp))?;
        x += disp.len() as u16;
    }

    if term_w > 6 {
        queue!(
            out, 
            MoveTo(term_w - 6, by), 
            SetBackgroundColor(Color::DarkGrey), 
            SetForegroundColor(Color::White), 
            Print(" [ = ] ")
        )?;
    }

    queue!(out, SetBackgroundColor(Color::Reset))?;
    let blanks = " ".repeat(term_w as usize);
    for i in 1..bottom_h {
        queue!(out, MoveTo(0, by + i), Print(&blanks))?;
    }

    match app.bottom_active_tab {
        BottomTab::Terminal => {
            if let Some(pty) = &app.pty {
                let screen = pty.parser.screen();
                for row in 0..(bottom_h - 1) {
                    let mut current_style = String::new();
                    queue!(out, MoveTo(0, by + 1 + row))?;
                    for col in 0..term_w {
                        if let Some(cell) = screen.cell(row, col) {
                            if cell.contents().is_empty() { continue; }
                            let fg = get_ansi_fg(cell.fgcolor());
                            let bg = get_ansi_bg(cell.bgcolor());
                            let mut style = format!("\x1b[{};{}m", fg, bg);
                            if cell.bold() { style.insert_str(style.len() - 1, ";1"); }
                            if style != current_style {
                                queue!(out, Print(&style))?;
                                current_style = style;
                            }
                            queue!(out, Print(cell.contents()))?;
                        }
                    }
                    queue!(out, Print("\x1b[0m"))?;
                }
            } else {
                queue!(out, MoveTo(2, by + 1), SetForegroundColor(Color::DarkGrey), Print("Terminal is not initialized."))?;
            }
        }
        BottomTab::Problems => {
            queue!(out, MoveTo(2, by + 1), SetForegroundColor(Color::DarkGrey), Print("No problems have been detected in the workspace."))?;
        }
        BottomTab::Output => {
            queue!(out, MoveTo(2, by + 1), SetForegroundColor(Color::DarkGrey), Print("[Output] Task runner is idle."))?;
        }
    }

    Ok(())
}
