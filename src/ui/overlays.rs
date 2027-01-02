use crate::app::{App, CONTEXT_MENU_ITEMS};
use crate::display::CanvasWriter;
use crate::geometry::{calc_cursor_pos, get_dialog_layout};
use crate::ui::{pad_center, pad_right, s_pair, width};

pub fn render_all(w: &mut CanvasWriter, app: &App, term_w: u16, term_h: u16, _reg: &mut crate::mouse::MouseRegistry) {
    render_toast(w, app, term_w, term_h);
    render_confirm(w, app, term_w, term_h);
    render_input_dialog(w, app, term_w, term_h);
    render_context_menu(w, app, term_w, term_h);
    render_completion(w, app, term_w, term_h);
}

fn render_toast(w: &mut CanvasWriter, app: &App, term_w: u16, term_h: u16) {
    let Some(toast) = &app.toast else { return; };
    let tw = width(&toast.text) as u16 + 4;
    let x = if term_w > tw { (term_w - tw) / 2 } else { 0 };
    let y = if term_h > 3 { (term_h - 3) / 2 } else { 0 };
    let bg = s_pair(w, app.theme.ui_toast_fg_color, app.theme.ui_toast_bg_color);
    w.fill_rect(x, y, tw, 3, bg);
    w.put_str(x + 2, y + 1, &toast.text, bg);
}

fn render_confirm(w: &mut CanvasWriter, app: &App, term_w: u16, term_h: u16) {
    let Some(dialog) = &app.confirm_dialog else { return; };
    let layout = get_dialog_layout(dialog, term_w, term_h);
    let bg = s_pair(w, app.theme.ui_confirm_fg_color, app.theme.ui_confirm_bg_color);
    w.fill_rect(layout.x, layout.y, layout.w, layout.h, bg);

    let msg_w = width(&dialog.message) as u16;
    let msg_x = layout.x + layout.w.saturating_sub(msg_w) / 2;
    w.put_str_clipped(msg_x, layout.y + 2, &dialog.message, bg, layout.x + layout.w);

    let yes_bg_col = if dialog.focus == 0 { app.theme.ui_confirm_yes_bg_color } else { app.theme.ui_confirm_yes_bg_inactive_color };
    let yes_st = s_pair(w, app.theme.ui_confirm_fg_color, yes_bg_col);
    w.put_str(layout.btn_yes_x, layout.btn_y,
              &pad_center(crate::i18n::MSG_CONFIRM_BTN_DISCARD.get(), 13), yes_st);

    let no_bg_col = if dialog.focus == 1 { app.theme.ui_confirm_no_bg_color } else { app.theme.ui_confirm_no_bg_inactive_color };
    let no_st = s_pair(w, app.theme.ui_confirm_fg_color, no_bg_col);
    w.put_str(layout.btn_no_x, layout.btn_y,
              &pad_center(crate::i18n::MSG_CONFIRM_BTN_CANCEL.get(), 13), no_st);
}

fn render_input_dialog(w: &mut CanvasWriter, app: &App, term_w: u16, term_h: u16) {
    let Some(dialog) = &app.input_dialog else { return; };
    let bw = 40u16; let bh = 5u16;
    let bx = if term_w > bw { (term_w - bw) / 2 } else { 0 };
    let by = if term_h > bh { (term_h - bh) / 2 } else { 0 };
    let bg = s_pair(w, app.theme.ui_dialog_fg_color, app.theme.ui_dialog_bg_color);
    w.fill_rect(bx, by, bw, bh, bg);

    let tw = width(&dialog.title) as u16;
    let title_x = bx + bw.saturating_sub(tw) / 2;
    let title_st = s_pair(w, app.theme.ui_dialog_title_fg_color, app.theme.ui_dialog_bg_color);
    w.put_str_clipped(title_x, by + 1, &dialog.title, title_st, bx + bw);

    let p_st = s_pair(w, app.theme.ui_dialog_prompt_fg_color, app.theme.ui_dialog_bg_color);
    w.put_str(bx + 2, by + 2, "> ", p_st);
    let i_st = s_pair(w, app.theme.ui_dialog_input_fg_color, app.theme.ui_dialog_bg_color);
    w.put_str_clipped(bx + 4, by + 2, &dialog.input, i_st, bx + bw - 1);
}

fn render_context_menu(w: &mut CanvasWriter, app: &App, term_w: u16, term_h: u16) {
    let Some(menu) = &app.context_menu else { return; };
    let mw = 20u16;
    let ih = CONTEXT_MENU_ITEMS.len() as u16;
    let mh = ih + 2;
    let mut x = menu.x; let mut y = menu.y;
    if x + mw > term_w { x = term_w.saturating_sub(mw); }
    if y + mh > term_h { y = term_h.saturating_sub(mh); }

    let bg = s_pair(w, app.theme.ui_menu_fg_color, app.theme.ui_menu_bg_color);
    w.fill_rect(x, y, mw, mh, bg);

    for (i, label) in CONTEXT_MENU_ITEMS.iter().enumerate() {
        let focused = i == menu.focus;
        let fg_col = if focused { app.theme.ui_menu_focused_fg_color } else { app.theme.ui_menu_fg_color };
        let bg_col = if focused { app.theme.ui_menu_focused_bg_color } else { app.theme.ui_menu_bg_color };
        let st = s_pair(w, fg_col, bg_col);
        let text = format!(" {}", pad_right(label.as_ref(), 18));
        w.put_str_clipped(x + 1, y + 1 + i as u16, &text, st, x + mw);
    }
}

fn render_completion(w: &mut CanvasWriter, app: &App, term_w: u16, term_h: u16) {
    if app.tabs.is_empty() { return; }
    let ed = app.active_ed();
    if !ed.completion.active || ed.completion.items.is_empty() { return; }

    let Some((cx, cy)) = calc_cursor_pos(app, term_w, term_h) else { return; };

    let max_h = 10usize;
    let vis_h = ed.completion.items.len().min(max_h);
    let max_w = ed.completion.items.iter().map(|it| {
        let mut w = width(&it.text);
        if !it.detail.is_empty() { w += 2 + width(&it.detail); }
        w
    }).max().unwrap_or(10) as u16;
    let pw = max_w + 4;
    let ph = vis_h as u16 + 2;
    let px = if cx + pw > term_w { term_w.saturating_sub(pw) } else { cx };
    let py = if cy + ph > term_h { cy.saturating_sub(ph) } else { cy + 1 };

    let bg = s_pair(w, app.theme.ui_completion_fg_color, app.theme.ui_completion_bg_color);
    w.fill_rect(px, py, pw, ph, bg);

    let start = ed.completion.scroll_y;
    let end = (start + vis_h).min(ed.completion.items.len());
    for (i, item) in ed.completion.items[start..end].iter().enumerate() {
        let actual = start + i;
        let iy = py + 1 + i as u16;
        let selected = actual == ed.completion.idx;
        let row_bg = if selected { app.theme.ui_completion_selected_bg_color } else { app.theme.ui_completion_bg_color };
        let st = s_pair(w, app.theme.ui_completion_fg_color, row_bg);
        let inner_w = pw - 4;

        if item.detail.is_empty() {
            let padded = pad_right(&item.text, inner_w as usize);
            w.put_str_clipped(px + 2, iy, &padded, st, px + pw);
        } else {
            let tw = width(&item.text) as u16;
            let dw = width(&item.detail) as u16;
            let pad = inner_w.saturating_sub(tw + 2 + dw);
            w.put_str_clipped(px + 2, iy, &item.text, st, px + pw);
            let det_st = s_pair(w, app.theme.ui_completion_detail_fg_color, row_bg);
            w.put_str_clipped(px + 2 + tw, iy, &format!("  {}", item.detail), det_st, px + pw);
            if pad > 0 {
                let pad_st = s_pair(w, app.theme.ui_completion_fg_color, row_bg);
                w.put_str_clipped(px + 2 + tw + 2 + dw, iy, &" ".repeat(pad as usize), pad_st, px + pw);
            }
        }
    }
}
