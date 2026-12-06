use crate::app::App;
use crate::editor::RenderCacheItem;
use crate::geometry::{calc_editor_view, get_gutter_width};
use crate::highlight::highlight_line;
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::Color;
use crossterm::terminal::{Clear, ClearType};
use crossterm::style::{Print, SetBackgroundColor};
use std::io::{self, Write};

pub fn draw(out: &mut impl Write, app: &App, term_w: u16, term_h: u16) -> io::Result<()> {
    let view = calc_editor_view(app, term_w, term_h);
    if view.w == 0 || view.h == 0 { return Ok(()); }

    if app.tabs.is_empty() {
        queue!(out, MoveTo(view.x, view.y), SetBackgroundColor(Color::Reset))?;
        let blanks = " ".repeat(view.w as usize);
        for i in 0..view.h {
            queue!(out, MoveTo(view.x, view.y + i), Print(&blanks))?;
        }

        let title = "TYED";
        let sub = "A Terminal Editor by Rust";
        let hint = "Press Ctrl+N to create a new file";

        let ty = view.y + view.h / 2 - 2;
        let tx1 = view.x + view.w.saturating_sub(title.len() as u16) / 2;
        let tx2 = view.x + view.w.saturating_sub(sub.len() as u16) / 2;
        let tx3 = view.x + view.w.saturating_sub(hint.len() as u16) / 2;

        queue!(out, MoveTo(tx1, ty), crossterm::style::SetForegroundColor(Color::Cyan), Print(title))?;
        queue!(out, MoveTo(tx2, ty + 2), crossterm::style::SetForegroundColor(Color::DarkGrey), Print(sub))?;
        queue!(out, MoveTo(tx3, ty + 4), crossterm::style::SetForegroundColor(Color::Green), Print(hint))?;
        return Ok(());
    }

    let ed = app.active_ed();
    let gutter_w = get_gutter_width(app); 
    let nw = gutter_w.saturating_sub(2);
    let tw = view.w.saturating_sub(gutter_w) as usize;
    let rows = view.h as usize;

    let mut cache = ed.render_cache.borrow_mut();
    if cache.len() != rows {
        cache.resize(rows, None);
    }

    let is_overlay_active = ed.completion.active || app.context_menu.is_some();
    if is_overlay_active || ed.prev_overlay_active.get() {
        cache.clear();
        cache.resize(rows, None);
    }
    ed.prev_overlay_active.set(is_overlay_active);

    for i in 0..rows {
        let li = ed.scroll_y + i;
        let y = view.y + i as u16;

        if li >= ed.lines.len() {
            queue!(out, MoveTo(view.x, y), SetBackgroundColor(Color::Reset), Clear(ClearType::UntilNewLine))?;
            cache[i] = None;
            continue;
        }

        let line = &ed.lines[li];
        let sel = ed.selection_on_line(li);

        let mut hit = false;
        if let Some(item) = &cache[i] {
            if item.li == li
                && item.line_content == *line
                && item.selection == sel
                && item.scroll_x == ed.scroll_x
                && item.term_w == view.w
                && item.gutter_w == gutter_w
            {
                hit = true;
            }
        }

        if hit { continue; }

        let mut rendered = String::new();
        
        rendered.push_str("\x1b[49m\x1b[90m"); // Reset bg, DarkGrey fg for gutter
        rendered.push_str(&format!("│{:>width$}│", li + 1, width = nw as usize));
        rendered.push_str("\x1b[0m");

        let spans = highlight_line(ed.language, line);
        let mut rendered_w = 0usize;
        let mut current_col = 0usize;
        
        let mut is_leading = true;
        let is_empty_line = line.trim().is_empty();

        for span in spans {
            for ch in span.text.chars() {
                if current_col < ed.scroll_x { 
                    if ch != ' ' { is_leading = false; }
                    current_col += 1; 
                    continue; 
                }
                let cw = if ch.is_ascii() { 1 } else { 2 };
                if rendered_w + cw > tw { break; }

                let is_sel = match sel { Some((s, e)) => current_col >= s && current_col < e, None => false };
                
                if is_sel {
                    rendered.push_str("\x1b[48;5;236m"); // Standard 256 dark grey background
                } else {
                    rendered.push_str("\x1b[49m"); // Reset
                }

                if ch != ' ' {
                    is_leading = false;
                }

                if !is_empty_line && is_leading && ch == ' ' && current_col % 4 == 0 && current_col > 0 {
                    rendered.push_str("\x1b[90m│\x1b[0m"); // DarkGrey guide
                } else {
                    match span.color {
                        Color::Rgb { r, g, b } => rendered.push_str(&format!("\x1b[38;2;{};{};{}m", r, g, b)),
                        Color::Green => rendered.push_str("\x1b[32m"),
                        Color::White => rendered.push_str("\x1b[37m"),
                        Color::Red => rendered.push_str("\x1b[31m"),
                        Color::Magenta => rendered.push_str("\x1b[35m"),
                        Color::Cyan => rendered.push_str("\x1b[36m"),
                        Color::Yellow => rendered.push_str("\x1b[33m"),
                        Color::DarkGrey => rendered.push_str("\x1b[90m"),
                        Color::Reset => rendered.push_str("\x1b[39m"),
                        _ => rendered.push_str("\x1b[39m"),
                    }
                    rendered.push(ch);
                    rendered.push_str("\x1b[0m");
                }
                rendered_w += cw;
                current_col += 1;
            }
        }

        queue!(out, MoveTo(view.x, y), SetBackgroundColor(Color::Reset), Clear(ClearType::UntilNewLine), Print(&rendered))?;

        cache[i] = Some(RenderCacheItem {
            li,
            line_content: line.clone(),
            selection: sel,
            scroll_x: ed.scroll_x,
            term_w: view.w,
            gutter_w,
            rendered,
        });
    }

    Ok(())
}
