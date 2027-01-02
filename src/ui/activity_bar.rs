use crate::app::{App, BottomTab};
use crate::display::CanvasWriter;

pub struct ActivityItem {
    pub tab: BottomTab,
    pub icon: &'static str,
    pub icon_windows: &'static str,
}

pub static ACTIVITY_ITEMS: &[ActivityItem] = &[
    ActivityItem { tab: BottomTab::Settings,   icon: "[@]", icon_windows: "[@]" },
    ActivityItem { tab: BottomTab::Git,        icon: "<->", icon_windows: "<->" },
    ActivityItem { tab: BottomTab::Debug,      icon: "[>_", icon_windows: "[>_" },
    ActivityItem { tab: BottomTab::Problems,   icon: "[!]", icon_windows: "[!]" },
    ActivityItem { tab: BottomTab::Plugins,    icon: "[+]", icon_windows: "[+]" },
    ActivityItem { tab: BottomTab::PipInstall, icon: "[%]", icon_windows: "[%]" },
    ActivityItem { tab: BottomTab::Console,    icon: "~$:", icon_windows: "C:\\" },
];

pub const ACTIVITY_ITEM_H: u16 = 3;

pub fn calc_start_y(total_h: u16) -> u16 {
    let items_h = ACTIVITY_ITEMS.len() as u16 * ACTIVITY_ITEM_H;
    total_h.saturating_sub(items_h - 1).max(1)
}

fn icon_fg(tab: BottomTab, app: &App) -> crossterm::style::Color {
    match tab {
        BottomTab::Settings   => app.theme.ui_activity_bar_settings_fg_color,
        BottomTab::Git        => app.theme.ui_activity_bar_git_fg_color,
        BottomTab::Debug      => app.theme.ui_activity_bar_debug_fg_color,
        BottomTab::Problems   => app.theme.ui_activity_bar_problems_fg_color,
        BottomTab::Plugins    => app.theme.ui_activity_bar_plugins_fg_color,
        BottomTab::PipInstall => app.theme.ui_activity_bar_pipinstall_fg_color,
        BottomTab::Console    => app.theme.ui_activity_bar_console_fg_color,
    }
}

pub fn render(w: &mut CanvasWriter, app: &App, total_h: u16, reg: &mut crate::mouse::MouseRegistry) {
    let ab_w = crate::app::ACTIVITY_BAR_W;
    let bg = crate::ui::s_pair(w, app.theme.ui_activity_bar_bg_color, app.theme.ui_activity_bar_bg_color);
    w.fill_rect(0, 1, ab_w, total_h, bg);

    let is_windows = app.env.os == "Windows";
    let start_y = calc_start_y(total_h);

    for (i, item) in ACTIVITY_ITEMS.iter().enumerate() {
        let item_y = start_y + i as u16 * ACTIVITY_ITEM_H;
        if item_y + ACTIVITY_ITEM_H - 1 > total_h && item_y > total_h { break; }
        reg.add_button(
            crate::mouse::Rect::new(0, item_y, ab_w, ACTIVITY_ITEM_H),
            crate::mouse::ButtonAction::ActivityTab(item.tab),
        );
        let is_active = app.bottom_open && app.bottom_active_tab == item.tab;
        let item_bg_color = if is_active { app.theme.ui_activity_bar_active_bg_color } else { app.theme.ui_activity_bar_bg_color };
        let item_fg_color = if is_active { app.theme.ui_activity_bar_active_fg_color } else { icon_fg(item.tab, app) };
        let st = crate::ui::s_pair(w, item_fg_color, item_bg_color);
        let bg_st = crate::ui::s_pair(w, item_bg_color, item_bg_color);

        let icon = if is_windows { item.icon_windows } else { item.icon };
        let disp = format!(" {} ", icon);

        for dy in 0..ACTIVITY_ITEM_H {
            let y = item_y + dy;
            if y < 1 || y > total_h { continue; }
            if dy == 1 {
                w.put_str(0, y, &disp, st);
            } else {
                w.fill_rect(0, y, ab_w, 1, bg_st);
            }
        }
    }
}
