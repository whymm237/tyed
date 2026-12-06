use crate::app::App;
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Color, Print, SetBackgroundColor, SetForegroundColor};
use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;

static CACHE_HASH: AtomicU64 = AtomicU64::new(0);

pub fn invalidate() {
    CACHE_HASH.store(u64::MAX, Ordering::Relaxed);
}

pub fn draw(out: &mut impl Write, app: &App, term_w: u16, sidebar_w: u16) -> io::Result<()> {
    let mut hasher = DefaultHasher::new();
    term_w.hash(&mut hasher);
    sidebar_w.hash(&mut hasher);
    app.active_tab.hash(&mut hasher);
    for tab in &app.tabs {
        tab.path.hash(&mut hasher);
        tab.modified.hash(&mut hasher);
    }
    let hash = hasher.finish();
    
    if hash == CACHE_HASH.load(Ordering::Relaxed) {
        return Ok(());
    }
    CACHE_HASH.store(hash, Ordering::Relaxed);

    let bg = Color::Reset;
    
    // 【核心修复】：如果侧边栏隐藏了，起点挪到 x = 2，给 ▶ 留出位置
    let start_x = if app.sidebar_open { sidebar_w } else { 2 };
    let mut x = start_x;
    
    queue!(out, MoveTo(x, 1), SetBackgroundColor(bg))?;

    for (i, tab) in app.tabs.iter().enumerate() {
        let is_active = i == app.active_tab;
        let tab_bg = if is_active { Color::DarkGrey } else { bg };
        let fg = if is_active { Color::White } else { Color::DarkGrey };

        let name = tab.path.as_ref()
            .and_then(|p| p.file_name()).and_then(|s| s.to_str())
            .unwrap_or("Untitled");
        let mod_char = if tab.modified { "*" } else { " " };
        let close_char = if is_active { "×" } else { " " };
        let disp = format!(" {} {} {} ", name, mod_char, close_char);
        let w = disp.chars().count() as u16;

        if x + w > term_w { break; }
        queue!(out, MoveTo(x, 1), SetBackgroundColor(tab_bg), SetForegroundColor(fg), Print(&disp))?;
        x += w;
    }

    // 如果还有剩余空间，用默认背景填充
    if x < term_w {
        queue!(out, MoveTo(x, 1), SetBackgroundColor(bg), Print(" ".repeat((term_w - x) as usize)))?;
    }
    Ok(())
}
