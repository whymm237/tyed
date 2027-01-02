use crate::app::App;
use crate::display::CanvasWriter;
use crate::ui::{s_pair, width};

pub fn render(w: &mut CanvasWriter, app: &App, term_w: u16, tab_start_x: u16, reg: &mut crate::mouse::MouseRegistry) {
    let bg = s_pair(w, app.theme.ui_bottom_inactive_tab_bg_color, app.theme.ui_bottom_inactive_tab_bg_color);
    w.fill_rect(tab_start_x, 1, term_w.saturating_sub(tab_start_x), 1, bg);

    let mut x = tab_start_x;
    for (i, tab) in app.tabs.iter().enumerate() {
        let is_active = i == app.active_tab;
        let st = if is_active {
            s_pair(w, app.theme.ui_bottom_active_tab_fg_color, app.theme.ui_bottom_active_tab_bg_color)
        } else {
            s_pair(w, app.theme.ui_bottom_inactive_tab_fg_color, app.theme.ui_bottom_inactive_tab_bg_color)
        };
        let name = tab.path.as_ref()
            .and_then(|p| p.file_name()).and_then(|s| s.to_str())
            .unwrap_or(crate::i18n::MSG_UNTITLED.get());
        let mod_char = if tab.modified { "*" } else { " " };
        let close_char = if is_active { "×" } else { " " };
        let disp = format!(" {} {} {} ", name, mod_char, close_char);
        let w_tab = width(&disp) as u16;
        if x + w_tab > term_w { break; }
        reg.add_button(
            crate::mouse::Rect::new(x, 1, w_tab, 1),
            crate::mouse::ButtonAction::TabSelect(i),
        );
        if is_active && w_tab >= 2 {
            reg.add_button(
                crate::mouse::Rect::new(x + w_tab - 2, 1, 2, 1),
                crate::mouse::ButtonAction::TabClose(i),
            );
        }
        w.put_str(x, 1, &disp, st);
        x += w_tab;
    }
}
