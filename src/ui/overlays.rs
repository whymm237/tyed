use crate::app::{App, CONTEXT_MENU_ITEMS};
use crate::geometry::{calc_cursor_pos, get_dialog_layout};
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor};
use std::io::{self, Write};

pub fn draw_toast(out: &mut impl Write, app: &App, term_w: u16, term_h: u16) -> io::Result<()> {
    let Some(toast) = &app.toast else { return Ok(()); };
    let w = toast.text.chars().count() as u16 + 4;
    let h = 3;
    let x = if term_w > w { (term_w - w) / 2 } else { 0 };
    let y = if term_h > h { (term_h - h) / 2 } else { 0 };

    queue!(out, SetBackgroundColor(Color::Rgb { r: 45, g: 55, b: 75 }), SetForegroundColor(Color::White))?;
    for i in 0..h {
        queue!(out, MoveTo(x, y + i), Print(" ".repeat(w as usize)))?;
    }
    queue!(out, MoveTo(x + 2, y + 1), Print(&toast.text))?;
    Ok(())
}

pub fn draw_confirm(out: &mut impl Write, app: &App, term_w: u16, term_h: u16) -> io::Result<()> {
    let Some(dialog) = &app.confirm_dialog else { return Ok(()); };
    let layout = get_dialog_layout(dialog, term_w, term_h);

    queue!(out, SetBackgroundColor(Color::Rgb { r: 50, g: 30, b: 40 }), SetForegroundColor(Color::White))?;
    for i in 0..layout.h {
        queue!(out, MoveTo(layout.x, layout.y + i), Print(" ".repeat(layout.w as usize)))?;
    }

    let msg_len = dialog.message.chars().count() as u16;
    let msg_x = layout.x + layout.w.saturating_sub(msg_len) / 2;
    queue!(out, MoveTo(msg_x, layout.y + 2), Print(&dialog.message))?;

    let yes_bg = if dialog.focus == 0 { Color::Rgb { r: 200, g: 60, b: 60 } } else { Color::Rgb { r: 80, g: 60, b: 60 } };
    queue!(out, MoveTo(layout.btn_yes_x, layout.btn_y), SetBackgroundColor(yes_bg),
        Print(format!("{:^13}", "[ Discard ]")))?;

    let no_bg = if dialog.focus == 1 { Color::Rgb { r: 60, g: 200, b: 60 } } else { Color::Rgb { r: 60, g: 80, b: 60 } };
    queue!(out, MoveTo(layout.btn_no_x, layout.btn_y), SetBackgroundColor(no_bg),
        Print(format!("{:^13}", "[ Cancel ]")))?;
    Ok(())
}

pub fn draw_input_dialog(out: &mut impl Write, app: &App, term_w: u16, term_h: u16) -> io::Result<()> {
    let Some(dialog) = &app.input_dialog else { return Ok(()); };
    let box_w = 40u16;
    let box_h = 5u16;
    let bx = if term_w > box_w { (term_w - box_w) / 2 } else { 0 };
    let by = if term_h > box_h { (term_h - box_h) / 2 } else { 0 };

    queue!(out, SetBackgroundColor(Color::Rgb { r: 30, g: 40, b: 60 }), SetForegroundColor(Color::White))?;
    for i in 0..box_h {
        queue!(out, MoveTo(bx, by + i), Print(" ".repeat(box_w as usize)))?;
    }

    let title_x = bx + (box_w.saturating_sub(dialog.title.chars().count() as u16)) / 2;
    queue!(out, MoveTo(title_x, by + 1), SetForegroundColor(Color::Yellow), Print(&dialog.title))?;

    queue!(out, MoveTo(bx + 2, by + 2), SetForegroundColor(Color::Green), Print("> "))?;
    queue!(out, MoveTo(bx + 4, by + 2), SetForegroundColor(Color::White), Print(&dialog.input))?;
    Ok(())
}

// 【扩展】：8 项右键菜单
pub fn draw_context_menu(out: &mut impl Write, app: &App, term_w: u16, term_h: u16) -> io::Result<()> {
    let Some(menu) = &app.context_menu else { return Ok(()); };
    
    let menu_w = 20u16;
    let item_count = CONTEXT_MENU_ITEMS.len() as u16;
    let menu_h = item_count + 2;
    let mut x = menu.x;
    let mut y = menu.y;
    
    if x + menu_w > term_w { x = term_w.saturating_sub(menu_w); }
    if y + menu_h > term_h { y = term_h.saturating_sub(menu_h); }

    // 画底色
    queue!(out, SetBackgroundColor(Color::Rgb { r: 35, g: 35, b: 40 }), SetForegroundColor(Color::White))?;
    for i in 0..menu_h {
        queue!(out, MoveTo(x, y + i), Print(" ".repeat(menu_w as usize)))?;
    }

    // 逐项绘制
    for (i, label) in CONTEXT_MENU_ITEMS.iter().enumerate() {
        let focused = i == menu.focus;
        let fg = if focused { Color::Rgb { r: 255, g: 200, b: 100 } } else { Color::Grey };
        let bg = if focused { Color::Rgb { r: 60, g: 60, b: 70 } } else { Color::Rgb { r: 35, g: 35, b: 40 } };
        // 最后一项 Move 加分隔线效果（前面空一列）
        let text = format!(" {:<17}", label);
        queue!(out, MoveTo(x + 1, y + 1 + i as u16), SetBackgroundColor(bg), SetForegroundColor(fg), Print(text))?;
    }

    Ok(())
}

pub fn draw_completion(out: &mut impl Write, app: &App, term_w: u16, term_h: u16) -> io::Result<()> {
    if app.tabs.is_empty() { return Ok(()); }

    let ed = app.active_ed();
    if !ed.completion.active || ed.completion.words.is_empty() { return Ok(()); }

    let Some((cx, cy)) = calc_cursor_pos(app, term_w, term_h) else { return Ok(()); };

    let max_h = 10;
    let visible_h = ed.completion.words.len().min(max_h);
    
    let max_w = ed.completion.words.iter().map(|w| w.chars().count()).max().unwrap_or(10) as u16;
    let pop_w = max_w + 4;
    let pop_h = visible_h as u16 + 2;
    
    let px = if cx + pop_w > term_w { term_w.saturating_sub(pop_w) } else { cx };
    let py = if cy + pop_h > term_h { cy.saturating_sub(pop_h) } else { cy + 1 };

    queue!(out, SetBackgroundColor(Color::Rgb { r: 30, g: 40, b: 60 }), SetForegroundColor(Color::White))?;
    for i in 0..pop_h {
        queue!(out, MoveTo(px, py + i), Print(" ".repeat(pop_w as usize)))?;
    }

    let start_idx = ed.completion.scroll_y;
    let end_idx = (start_idx + visible_h).min(ed.completion.words.len());

    for (i, word) in ed.completion.words[start_idx..end_idx].iter().enumerate() {
        let actual_idx = start_idx + i;
        let iy = py + 1 + i as u16;
        let bg = if actual_idx == ed.completion.idx { Color::Rgb { r: 60, g: 100, b: 150 } } else { Color::Rgb { r: 30, g: 40, b: 60 } };
        queue!(out, MoveTo(px + 2, iy), SetBackgroundColor(bg), Print(format!("{:<width$}", word, width = (pop_w - 4) as usize)))?;
    }

    queue!(out, ResetColor)?;
    Ok(())
}
