use crate::app::{App, BottomTab, ConfirmDialog, ACTIVITY_BAR_W};

pub fn get_gutter_width(app: &App) -> u16 {
    if app.tabs.is_empty() || !app.settings.line_numbers { return 0; }
    (app.active_ed().lines.len().max(1).to_string().len() + 2) as u16
}

pub struct EditorView {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

pub fn calc_editor_view(app: &App, term_w: u16, term_h: u16) -> EditorView {
    let ab = ACTIVITY_BAR_W;
    let sb = if app.sidebar_open { app.sidebar_w } else { 0 };
    let bh = if app.bottom_open { app.bottom_h } else { 0 };
    let mid_h = term_h.saturating_sub(1).saturating_sub(bh);
    EditorView {
        x: ab + sb,
        y: 2,
        w: term_w.saturating_sub(ab + sb),
        h: mid_h.saturating_sub(1),
    }
}

fn get_str_width(s: &str) -> u16 {
    s.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

pub fn calc_cursor_pos(app: &App, term_w: u16, term_h: u16) -> Option<(u16, u16)> {
    if app.confirm_dialog.is_some() { return None; }

    if let Some(dialog) = &app.input_dialog {
        let box_w = 40u16;
        let box_h = 5u16;
        let bx = if term_w > box_w { (term_w - box_w) / 2 } else { 0 };
        let by = if term_h > box_h { (term_h - box_h) / 2 } else { 0 };
        let text_w = get_str_width(&dialog.input);
        return Some((bx + 4 + text_w, by + 2));
    }

    // Settings 面板光标
    if app.focus_bottom && app.bottom_open && app.bottom_active_tab == BottomTab::Settings {
        if app.settings_mode == crate::settings::SettingsMode::ThemeEdit {
            if let Some(editor) = &app.settings_editor {
                let by = term_h.saturating_sub(app.bottom_h);
                let content_h = app.bottom_h.saturating_sub(1);
                let rel_row = editor.cursor_row.saturating_sub(editor.scroll_y);
                let rel_col = editor.cursor_col.saturating_sub(editor.scroll_x);
                if (rel_row as u16) < content_h {
                    return Some((4 + rel_col as u16, by + 1 + rel_row as u16));
                }
            }
        }
        return None;
    }

    if app.focus_bottom && app.bottom_open && app.bottom_active_tab == BottomTab::Console {
        if let Some(pty) = &app.pty {
            // 【新行为】：滚动查看历史时隐藏光标
            if pty.scroll_offset > 0 {
                return None;
            }
            let by = term_h.saturating_sub(app.bottom_h);
            let (crow, ccol) = pty.parser.screen().cursor_position();
            if !pty.closed && crow < app.bottom_h.saturating_sub(1) && ccol < term_w {
                return Some((ccol, by + 1 + crow));
            }
        }
        return None;
    }

    if app.tabs.is_empty() { return None; }

    let view = calc_editor_view(app, term_w, term_h);
    if view.w == 0 || view.h == 0 { return None; }

    let ed = app.active_ed();
    let gw = get_gutter_width(app);
    let text_w = view.w.saturating_sub(gw) as usize;
    let rows = view.h as usize;

    if ed.cursor_row < ed.scroll_y
        || ed.cursor_row >= ed.scroll_y + rows
        || ed.cursor_col < ed.scroll_x
        || ed.cursor_col >= ed.scroll_x + text_w
    {
        return None;
    }

    let rel_col = ed.cursor_col - ed.scroll_x;
    let rel_row = ed.cursor_row - ed.scroll_y;
    Some((view.x + gw + rel_col as u16, view.y + rel_row as u16))
}

pub struct DialogLayout {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub btn_yes_x: u16,
    pub btn_no_x: u16,
    pub btn_y: u16,
    pub btn_w: u16,
}

pub fn get_dialog_layout(dialog: &ConfirmDialog, term_w: u16, term_h: u16) -> DialogLayout {
    let msg_len = unicode_width::UnicodeWidthStr::width(dialog.message.as_str()) as u16;
    let btn_w = 13;
    let gap = 4;
    let total_btn_w = btn_w * 2 + gap;
    let box_w = (msg_len + 6).max(total_btn_w + 6).max(40);
    let box_h = 6;

    let bx = if term_w > box_w { (term_w - box_w) / 2 } else { 0 };
    let by = if term_h > box_h { (term_h - box_h) / 2 } else { 0 };

    let btn_y = by + 4;
    let btn_yes_x = bx + (box_w - total_btn_w) / 2;
    let btn_no_x = btn_yes_x + btn_w + gap;

    DialogLayout { x: bx, y: by, w: box_w, h: box_h, btn_yes_x, btn_no_x, btn_y, btn_w }
}
