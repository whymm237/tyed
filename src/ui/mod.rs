pub mod activity_bar;
pub mod bottom_panel;
pub mod editor_view;
pub mod overlays;
pub mod sidebar;
pub mod tab_bar;
pub mod top_bar;

use crate::app::App;
use crate::display::{CanvasWriter, StyleColor};

/// char/str 显示宽度（CJK 占 2）
pub fn width(s: &str) -> usize { unicode_width::UnicodeWidthStr::width(s) }

pub fn truncate_width(s: &str, max_w: usize) -> String {
    let mut out = String::new();
    let mut w = 0;
    for ch in s.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1);
        if w + cw > max_w { break; }
        out.push(ch); w += cw;
    }
    out
}
pub fn pad_right(s: &str, target: usize) -> String {
    let w = width(s);
    if w >= target { truncate_width(s, target) } else { format!("{}{}", s, " ".repeat(target - w)) }
}
pub fn pad_center(s: &str, target: usize) -> String {
    let w = width(s);
    if w >= target { truncate_width(s, target) }
    else {
        let left = (target - w) / 2;
        format!("{}{}{}", " ".repeat(left), s, " ".repeat(target - w - left))
    }
}

/// 三色快捷：纯 fg、纯 bg、fg+bg、加粗、反色（模拟光标）
pub fn sc(c: crossterm::style::Color) -> StyleColor { StyleColor::from_crossterm(c) }
pub fn s_fg(w: &mut CanvasWriter, fg: crossterm::style::Color) -> u16 {
    w.style(sc(fg), StyleColor::Default, false, false, false, false)
}
pub fn s_bg(w: &mut CanvasWriter, bg: crossterm::style::Color) -> u16 {
    w.style(StyleColor::Default, sc(bg), false, false, false, false)
}
pub fn s_pair(w: &mut CanvasWriter, fg: crossterm::style::Color, bg: crossterm::style::Color) -> u16 {
    w.style(sc(fg), sc(bg), false, false, false, false)
}
pub fn s_bold(w: &mut CanvasWriter, fg: crossterm::style::Color, bg: crossterm::style::Color) -> u16 {
    w.style(sc(fg), sc(bg), true, false, false, false)
}
pub fn s_reverse(w: &mut CanvasWriter, fg: crossterm::style::Color, bg: crossterm::style::Color) -> u16 {
    w.style(sc(fg), sc(bg), false, false, false, true)
}

/// 全屏渲染入口：7 分区按"低优先级先画、高优先级后画"的顺序绘制。
/// 优先级（低→高）：editor → tab_bar → sidebar → bottom → activity_bar → top_bar
pub fn render_frame(w: &mut CanvasWriter, app: &App, term_w: u16, term_h: u16, reg: &mut crate::mouse::MouseRegistry) {
    let ab = crate::app::ACTIVITY_BAR_W;
    let sb = if app.sidebar_open { app.sidebar_w } else { 0 };
    let bh = if app.bottom_open { app.bottom_h } else { 0 };
    let mid_h = term_h.saturating_sub(1).saturating_sub(bh);
    let tab_start_x = ab + (if app.sidebar_open { app.sidebar_w } else { 2 });

    // 1) editor 区域（最低优先级）
    let ev = crate::geometry::calc_editor_view(app, term_w, term_h);
    editor_view::render(w, app, ev, reg);

    // 2) tab_bar
    tab_bar::render(w, app, term_w, tab_start_x, reg);

    // 3) sidebar
    sidebar::render(w, app, ab, sb, mid_h, reg);

    // 4) bottom panel
    bottom_panel::render(w, app, term_w, term_h, bh, reg);

    // 5) activity bar
    activity_bar::render(w, app, term_h.saturating_sub(1), reg);

    // 6) top bar（最高优先级）
    top_bar::render(w, app, term_w, reg);

    // 7) overlays（在所有面板之上）
    overlays::render_all(w, app, term_w, term_h, reg);
}
