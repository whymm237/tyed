use crate::app::App;
use crate::display::CanvasWriter;

pub fn render(w: &mut CanvasWriter, app: &App, x_off: u16, sidebar_w: u16, mid_h: u16, reg: &mut crate::mouse::MouseRegistry) {
    let bg = crate::ui::s_pair(w, app.theme.ui_sidebar_bg_color, app.theme.ui_sidebar_bg_color);
    w.fill_rect(x_off, 1, sidebar_w, mid_h, bg);

    if !app.sidebar_open {
        let btn = crate::ui::s_pair(w, app.theme.ui_sidebar_button_fg_color, app.theme.ui_activity_bar_active_bg_color);
        reg.add_button(
            crate::mouse::Rect::new(x_off, 1, 2, mid_h),
            crate::mouse::ButtonAction::SidebarExpand,
        );
        w.put_str(x_off, 1, "▶ ", btn);
        return;
    }

    let collapse = crate::ui::s_pair(w, app.theme.ui_sidebar_button_fg_color, app.theme.ui_sidebar_bg_color);
    reg.add_button(
        crate::mouse::Rect::new(x_off + 1, 1, 3, 1),
        crate::mouse::ButtonAction::SidebarCollapse,
    );
    w.put_str(x_off + 1, 1, crate::i18n::MSG_SIDEBAR_COLLAPSE.get(), collapse);

    let max_rows = mid_h.saturating_sub(1) as usize;
    for i in 0..max_rows {
        let item_idx = app.tree.scroll_y + i;
        if item_idx >= app.tree.items.len() { break; }
        let item = &app.tree.items[item_idx];
        let y = 2 + i as u16;
        reg.add_button(
            crate::mouse::Rect::new(x_off, y, sidebar_w, 1),
            crate::mouse::ButtonAction::SidebarRow(item_idx),
        );
        let is_sel = item_idx == app.tree.selected;

        let row_bg = if is_sel { app.theme.ui_sidebar_selected_bg_color } else { app.theme.ui_sidebar_bg_color };
        let fg = if is_sel { app.theme.ui_sidebar_selected_fg_color }
            else if item.is_dir { app.theme.ui_sidebar_dir_fg_color }
            else { app.theme.ui_sidebar_file_fg_color };

        let bg_st = crate::ui::s_pair(w, row_bg, row_bg);
        w.fill_rect(x_off, y, sidebar_w, 1, bg_st);

        let prefix = if item.is_dir {
            if item.expanded { crate::i18n::MSG_SIDEBAR_DIR_OPEN.get() }
            else { crate::i18n::MSG_SIDEBAR_DIR_CLOSED.get() }
        } else { "  " };
        let text = format!("{}{}{}", " ".repeat(item.depth * 2), prefix, item.name);
        let disp = crate::ui::truncate_width(&text, sidebar_w.saturating_sub(2) as usize);
        let st = crate::ui::s_pair(w, fg, row_bg);
        w.put_str_clipped(x_off + 1, y, &disp, st, x_off + sidebar_w);
    }
}
