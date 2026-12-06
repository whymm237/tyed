use crate::app::App;
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Color, Print, SetBackgroundColor, SetForegroundColor};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;

static CACHE_HASH: AtomicU64 = AtomicU64::new(0);

pub fn invalidate() {
    CACHE_HASH.store(u64::MAX, Ordering::Relaxed);
}

fn get_file_color(path: &Path, is_dir: bool) -> Color {
    if is_dir {
        return Color::Blue;
    }
    if path.is_symlink() {
        return Color::Cyan;
    }
    
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = path.metadata() {
            if meta.permissions().mode() & 0o111 != 0 {
                return Color::Green;
            }
        }
    }

    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "svg" | "webp" | "ico" => Color::Magenta,
        "zip" | "tar" | "gz" | "rar" | "7z" | "bz2" | "xz" => Color::Red,
        "rs" | "py" | "js" | "ts" | "c" | "cpp" | "h" | "java" | "go" | "sh" | "toml" | "json" => Color::Yellow,
        _ => Color::Reset,
    }
}

pub fn draw(out: &mut impl Write, app: &App, sidebar_w: u16, mid_h: u16) -> io::Result<()> {
    if !app.sidebar_open { 
        CACHE_HASH.store(u64::MAX, Ordering::Relaxed);
        // 【核心修复】：清空前 2 列，并画出显眼的 ▶ 按钮
        for i in 0..mid_h {
            queue!(out, MoveTo(0, 1 + i), SetBackgroundColor(Color::Reset), Print("  "))?;
        }
        queue!(out, MoveTo(0, 1), SetBackgroundColor(Color::DarkGrey), SetForegroundColor(Color::Green), Print("▶"))?;
        return Ok(()); 
    }
    
    let mut hasher = DefaultHasher::new();
    sidebar_w.hash(&mut hasher);
    mid_h.hash(&mut hasher);
    app.tree.selected.hash(&mut hasher);
    app.tree.scroll_y.hash(&mut hasher);
    for item in &app.tree.items {
        item.name.hash(&mut hasher);
        item.expanded.hash(&mut hasher);
        item.depth.hash(&mut hasher);
        item.is_last.hash(&mut hasher);
    }
    let hash = hasher.finish();
    
    if hash == CACHE_HASH.load(Ordering::Relaxed) {
        return Ok(());
    }
    CACHE_HASH.store(hash, Ordering::Relaxed);

    let bg = Color::Reset;
    queue!(out, SetBackgroundColor(bg))?;
    let blanks = " ".repeat(sidebar_w as usize);
    for i in 0..mid_h {
        queue!(out, MoveTo(0, 1 + i), Print(&blanks))?;
    }

    queue!(out, MoveTo(1, 1), SetForegroundColor(Color::Green), Print("[-]"))?;

    let max_rows = mid_h.saturating_sub(1) as usize;
    let line_fg = Color::DarkGrey;

    for i in 0..max_rows {
        let item_idx = app.tree.scroll_y + i;
        if item_idx >= app.tree.items.len() { break; }
        
        let item = &app.tree.items[item_idx];
        let y = 2 + i as u16;

        let mut prefix = String::new();
        for &is_last_ancestor in &item.ancestor_is_last {
            if is_last_ancestor {
                prefix.push_str("   ");
            } else {
                prefix.push_str("│  ");
            }
        }
        if item.is_last {
            prefix.push_str("└──");
        } else {
            prefix.push_str("├──");
        }

        if item.is_dir {
            if item.expanded { prefix.push_str("▼ "); }
            else { prefix.push_str("▶ "); }
        } else {
            prefix.push_str("  "); 
        }

        let is_sel = item_idx == app.tree.selected;
        let row_bg = if is_sel { Color::DarkGrey } else { bg };
        
        let name_fg = if is_sel { 
            Color::White 
        } else { 
            get_file_color(&item.path, item.is_dir) 
        };

        let max_w = sidebar_w.saturating_sub(2) as usize;
        
        let prefix_disp: String = prefix.chars().take(max_w).collect();
        let prefix_w = prefix_disp.chars().count();
        
        queue!(out, MoveTo(1, y), SetBackgroundColor(row_bg), SetForegroundColor(line_fg), Print(&prefix_disp))?;

        if prefix_w < max_w {
            let remaining_w = max_w - prefix_w;
            let name_disp: String = item.name.chars().take(remaining_w).collect();
            let name_w = name_disp.chars().count();
            
            queue!(out, MoveTo(1 + prefix_w as u16, y), SetBackgroundColor(row_bg), SetForegroundColor(name_fg), Print(&name_disp))?;

            let pad = remaining_w.saturating_sub(name_w);
            if pad > 0 { 
                queue!(out, SetBackgroundColor(row_bg), Print(" ".repeat(pad)))?; 
            }
        }
    }
    Ok(())
}
