use crate::app::App;
use crate::display::CanvasWriter;
use crate::ui::{s_pair, width};

pub fn render(w: &mut CanvasWriter, app: &App, term_w: u16, reg: &mut crate::mouse::MouseRegistry) {
    let pure_bg = s_pair(w, app.theme.ui_topbar_bg_color, app.theme.ui_topbar_bg_color);
    w.fill_rect(0, 0, term_w, 1, pure_bg);

    let title_st = s_pair(w, app.theme.ui_topbar_title_fg_color, app.theme.ui_topbar_bg_color);
    let root_name = app.tree.root.file_name().and_then(|s| s.to_str()).unwrap_or("Workspace");
    let title = format!("{}{}{}", crate::i18n::MSG_TOPBAR_LEFT, root_name, crate::i18n::MSG_TOPBAR_RIGHT);
    w.put_str(0, 0, &title, title_st);

    let tag = app.env.summary();
    let tag_w = width(&tag) as u16;
    if term_w > tag_w + 5 {
        let tag_x = term_w - 3 - tag_w - 1;
        w.put_str_clipped(tag_x, 0, &tag, title_st, term_w - 3);
    }

    if term_w > 3 {
        let close_st = s_pair(w, app.theme.ui_topbar_close_fg_color, app.theme.ui_topbar_close_bg_color);
        reg.add_button(
            crate::mouse::Rect::new(term_w - 3, 0, 3, 1),
            crate::mouse::ButtonAction::TopBarClose,
        );
        w.put_str(term_w - 3, 0, crate::i18n::MSG_TOPBAR_CLOSE.get(), close_st);
    }
}
