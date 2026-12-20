pub mod bottom_panel;
pub mod editor_view;
pub mod overlays;
pub mod sidebar;
pub mod tab_bar;
pub mod top_bar;

use crate::app::App;
use std::io::{self, Write};

pub fn draw_static(out: &mut impl Write, app: &App, (term_w, term_h): (u16, u16)) -> io::Result<()> {
    let sidebar_w = if app.sidebar_open { app.sidebar_w } else { 0 };
    let bottom_h = if app.bottom_open { app.bottom_h } else { 0 };
    let mid_h = term_h.saturating_sub(1).saturating_sub(bottom_h);
    // 【bug 2 修复】：侧边栏关闭时给 ▶ 留出 2 列，tab_bar 从 x=2 开始
    let tab_start_x = if app.sidebar_open { app.sidebar_w } else { 2 };

    top_bar::draw(out, app, term_w)?;
    sidebar::draw(out, app, sidebar_w, mid_h)?;
    tab_bar::draw(out, app, term_w, tab_start_x)?;
    Ok(())
}

pub fn draw_editor(out: &mut impl Write, app: &App, term_w: u16, term_h: u16) -> io::Result<()> {
    editor_view::draw(out, app, term_w, term_h)?;
    overlays::draw_completion(out, app, term_w, term_h)?;
    Ok(())
}

pub fn draw_bottom_and_overlays(out: &mut impl Write, app: &App, term_w: u16, term_h: u16) -> io::Result<()> {
    let bottom_h = if app.bottom_open { app.bottom_h } else { 0 };
    bottom_panel::draw(out, app, term_w, term_h, bottom_h)?;
    
    overlays::draw_toast(out, app, term_w, term_h)?;
    overlays::draw_confirm(out, app, term_w, term_h)?;
    overlays::draw_input_dialog(out, app, term_w, term_h)?;
    overlays::draw_context_menu(out, app, term_w, term_h)?;
    Ok(())
}

pub fn invalidate_all() {
    top_bar::invalidate();
    sidebar::invalidate();
    tab_bar::invalidate();
    bottom_panel::invalidate();
}
