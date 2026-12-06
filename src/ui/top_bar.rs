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

pub fn draw(out: &mut impl Write, app: &App, term_w: u16) -> io::Result<()> {
    let env_summary = app.env.summary();
    let mut hasher = DefaultHasher::new();
    term_w.hash(&mut hasher);
    app.tree.root.hash(&mut hasher);
    env_summary.hash(&mut hasher);
    let hash = hasher.finish();
    
    if hash == CACHE_HASH.load(Ordering::Relaxed) {
        return Ok(());
    }
    CACHE_HASH.store(hash, Ordering::Relaxed);

    let root_name = app.tree.root.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Workspace");
    
    let title = format!("  TYED >_< {}  ", root_name);

    queue!(out, MoveTo(0, 0), SetBackgroundColor(Color::DarkGrey), Print(" ".repeat(term_w as usize)))?;
    queue!(out, MoveTo(0, 0), SetForegroundColor(Color::Cyan), Print(&title))?;
    
    if term_w > 3 {
        queue!(out, MoveTo(term_w - 3, 0), SetBackgroundColor(Color::Red), SetForegroundColor(Color::Black), Print(" X "))?;
        
        let tag = format!(" {} ", env_summary);
        let tag_w = tag.chars().count() as u16;
        
        if term_w > tag_w + 4 {
            let tag_x = term_w - 3 - tag_w - 1;
            queue!(out, MoveTo(tag_x, 0), SetBackgroundColor(Color::DarkGrey), SetForegroundColor(Color::Green), Print(&tag))?;
        }
    }
    Ok(())
}
