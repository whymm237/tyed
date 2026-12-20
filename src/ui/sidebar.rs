use crate::app::App;
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Color, Print, SetBackgroundColor, SetForegroundColor};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{self, Write};
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};

static CONTENT_HASH: AtomicU64 = AtomicU64::new(0);
static LAST_MID_H: AtomicU16 = AtomicU16::new(0);
static LAST_SIDEBAR_W: AtomicU16 = AtomicU16::new(0);

pub fn invalidate() {
    CONTENT_HASH.store(u64::MAX, Ordering::Relaxed);
    LAST_MID_H.store(0, Ordering::Relaxed);
    LAST_SIDEBAR_W.store(0, Ordering::Relaxed);
}

pub fn draw(out: &mut impl Write, app: &App, sidebar_w: u16, mid_h: u16) -> io::Result<()> {
    if !app.sidebar_open {
        CONTENT_HASH.store(u64::MAX, Ordering::Relaxed);
        LAST_MID_H.store(0, Ordering::Relaxed);
        LAST_SIDEBAR_W.store(0, Ordering::Relaxed);
        for i in 0..mid_h {
            queue!(
                out, MoveTo(0, 1 + i),
                SetBackgroundColor(Color::Rgb { r: 20, g: 20, b: 25 }),
                Print("  ")
            )?;
        }
        queue!(
            out, MoveTo(0, 1),
            SetBackgroundColor(Color::Rgb { r: 45, g: 45, b: 55 }),
            SetForegroundColor(Color::Green),
            Print("▶ ")
        )?;
        return Ok(());
    }

    // 【fix】：内容 hash 不含 mid_h。只有内容（items/selected/scroll/width）变了才全量重画。
    let mut hasher = DefaultHasher::new();
    sidebar_w.hash(&mut hasher);
    app.tree.selected.hash(&mut hasher);
    app.tree.scroll_y.hash(&mut hasher);
    for item in &app.tree.items {
        item.name.hash(&mut hasher);
        item.expanded.hash(&mut hasher);
        item.depth.hash(&mut hasher);
    }
    let content_hash = hasher.finish();

    let old_content_hash = CONTENT_HASH.load(Ordering::Relaxed);
    let old_mid_h = LAST_MID_H.load(Ordering::Relaxed);
    let old_sidebar_w = LAST_SIDEBAR_W.load(Ordering::Relaxed);

    let content_changed = content_hash != old_content_hash;
    let height_changed = mid_h != old_mid_h;
    let width_changed = sidebar_w != old_sidebar_w;

    if !content_changed && !height_changed && !width_changed {
        return Ok(());
    }

    CONTENT_HASH.store(content_hash, Ordering::Relaxed);
    LAST_MID_H.store(mid_h, Ordering::Relaxed);
    LAST_SIDEBAR_W.store(sidebar_w, Ordering::Relaxed);

    let bg = Color::Rgb { r: 20, g: 20, b: 25 };
    let blanks = " ".repeat(sidebar_w as usize);

    let max_rows = mid_h.saturating_sub(1) as usize;
    let old_max_rows = if old_mid_h > 0 { old_mid_h.saturating_sub(1) as usize } else { 0 };

    // 只有内容或宽度变了才全量清 + 重画 header
    if content_changed || width_changed {
        queue!(out, SetBackgroundColor(bg))?;
        for i in 0..mid_h {
            queue!(out, MoveTo(0, 1 + i), Print(&blanks))?;
        }
        queue!(
            out, MoveTo(1, 1),
            SetBackgroundColor(bg),
            SetForegroundColor(Color::Green),
            Print("[-]")
        )?;
    } else if height_changed && mid_h < old_mid_h {
        // 高度缩小 —— 只清掉不再属于 sidebar 的底部几行
        queue!(out, SetBackgroundColor(bg))?;
        for i in mid_h..old_mid_h {
            queue!(out, MoveTo(0, 1 + i), Print(&blanks))?;
        }
    } else if height_changed && mid_h > old_mid_h {
        // 【fix】：高度增大 —— 清掉新暴露出来的行（从 x=0 开始覆盖），
        // 否则 x=0 列残留终端之前画的字符（截图里那两个 "w"）。
        // item 循环用 MoveTo(1, y) 从 x=1 开始画，x=0 需要在这里清。
        queue!(out, SetBackgroundColor(bg))?;
        for i in old_max_rows..max_rows {
            let y = 2 + i as u16;
            queue!(out, MoveTo(0, y), Print(&blanks))?;
        }
    }
    // 高度增大时不需要清，新增行由下面的 item 循环画上


    let start_row = if content_changed || width_changed {
        0
    } else {
        // 只有高度变了：只画之前没画过的那些行
        old_max_rows
    };

    for i in start_row..max_rows {
        let item_idx = app.tree.scroll_y + i;
        let y = 2 + i as u16;

        if item_idx >= app.tree.items.len() {
            let pad = " ".repeat(sidebar_w.saturating_sub(1) as usize);
            queue!(out, MoveTo(1, y), SetBackgroundColor(bg), Print(&pad))?;
            continue;
        }

        let item = &app.tree.items[item_idx];
        let prefix = if item.is_dir {
            if item.expanded { "▼ " } else { "▶ " }
        } else { "  " };
        let text = format!("{}{}{}", " ".repeat(item.depth * 2), prefix, item.name);
        let disp: String = text.chars().take(sidebar_w.saturating_sub(2) as usize).collect();

        let is_sel = item_idx == app.tree.selected;
        let row_bg = if is_sel { Color::Rgb { r: 38, g: 79, b: 120 } } else { bg };
        let fg = if is_sel { Color::White }
            else if item.is_dir { Color::Rgb { r: 255, g: 215, b: 0 } }
            else { Color::Grey };

        queue!(out, MoveTo(1, y), SetBackgroundColor(row_bg), SetForegroundColor(fg), Print(&disp))?;
        let pad = sidebar_w.saturating_sub(1).saturating_sub(disp.chars().count() as u16) as usize;
        if pad > 0 { queue!(out, SetBackgroundColor(row_bg), Print(" ".repeat(pad)))?; }
    }
    Ok(())
}
