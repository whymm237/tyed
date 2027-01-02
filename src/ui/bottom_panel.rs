use crate::app::{App, BottomTab};
use crate::display::{CanvasWriter, StyleColor};
use crate::ui::{pad_right, s_pair, truncate_width, width};

pub fn render(w: &mut CanvasWriter, app: &App, term_w: u16, term_h: u16, bottom_h: u16, reg: &mut crate::mouse::MouseRegistry) {
    if !app.bottom_open || bottom_h == 0 { return; }
    let by = term_h.saturating_sub(bottom_h);
    let ab_w = crate::app::ACTIVITY_BAR_W;

    // 标题栏整行 → drag handle（绝对坐标）
    reg.add_button(
        crate::mouse::Rect::new(ab_w, by, term_w.saturating_sub(ab_w).saturating_sub(3), 1),
        crate::mouse::ButtonAction::BottomDragHandle,
    );

    // 左侧让位给 activity bar（activity bar 优先级高于 bottom panel）
    w.set_x_offset(ab_w);

    let bg = s_pair(w, app.theme.ui_bottom_bg_color, app.theme.ui_bottom_bg_color);
    w.fill_rect(0, by, term_w, bottom_h, bg);

    render_title(w, app, term_w, by, reg);
    render_content(w, app, term_w, by + 1, bottom_h.saturating_sub(1));

    w.clear_x_offset();
}

fn render_title(w: &mut CanvasWriter, app: &App, term_w: u16, y: u16, reg: &mut crate::mouse::MouseRegistry) {
    let title_fg = s_pair(w, app.theme.ui_bottom_active_tab_fg_color, app.theme.ui_bottom_bg_color);
    let panel_title = match app.bottom_active_tab {
        BottomTab::Console => crate::i18n::PANEL_CONSOLE.get(),
        BottomTab::Problems => crate::i18n::PANEL_PROBLEMS.get(),
        BottomTab::Settings => crate::i18n::PANEL_SETTINGS.get(),
        BottomTab::Git => crate::i18n::PANEL_GIT.get(),
        BottomTab::Debug => crate::i18n::PANEL_DEBUG.get(),
        BottomTab::Plugins => crate::i18n::PANEL_PLUGINS.get(),
        BottomTab::PipInstall => crate::i18n::PANEL_PIPINSTALL.get(),
    };
    w.put_str(0, y, panel_title, title_fg);

    let ab_w = crate::app::ACTIVITY_BAR_W;
    if term_w > 3 + ab_w {
        let hint = s_pair(w, app.theme.ui_bottom_hint_fg_color, app.theme.ui_bottom_bg_color);
        // 相对 x：屏幕实际 x = ab_w + (term_w - 3 - ab_w) = term_w - 3，占 3 列
        let rel_x = term_w - 3 - ab_w;
        w.put_str(rel_x, y, crate::i18n::MSG_BOTTOM_CLOSE_BTN.get(), hint);
        reg.add_button(
            crate::mouse::Rect::new(term_w - 3, y, 3, 1),
            crate::mouse::ButtonAction::BottomClose,
        );
    }
}

fn render_content(w: &mut CanvasWriter, app: &App, term_w: u16, top_y: u16, h: u16) {
    match app.bottom_active_tab {
        BottomTab::Console => render_console(w, app, top_y, term_w, h),
        BottomTab::Settings => {
            match app.settings_mode {
                crate::settings::SettingsMode::List => render_settings_list(w, app, term_w, top_y, h),
                crate::settings::SettingsMode::ThemeEdit => render_theme_edit(w, app, term_w, top_y, h),
            }
        }
        BottomTab::Git => {
            match app.git.mode {
                crate::git_store::GitPanelMode::List => render_git_list(w, app, term_w, top_y, h),
                crate::git_store::GitPanelMode::Wizard => render_git_wizard(w, app, term_w, top_y, h),
                crate::git_store::GitPanelMode::Repos => render_git_repos(w, app, term_w, top_y, h),
            }
        }
        BottomTab::Problems => {
            let st = s_pair(w, app.theme.ui_bottom_hint_fg_color, app.theme.ui_bottom_bg_color);
            w.put_str(2, top_y, crate::i18n::MSG_BOTTOM_NO_PROBLEMS.get(), st);
        }
        BottomTab::Debug | BottomTab::Plugins | BottomTab::PipInstall => {
            let st = s_pair(w, app.theme.ui_bottom_hint_fg_color, app.theme.ui_bottom_bg_color);
            w.put_str(2, top_y, crate::i18n::PANEL_BODY_NOT_IMPLEMENTED.get(), st);
        }
    }
}

fn render_console(w: &mut CanvasWriter, app: &App, top_y: u16, term_w: u16, h: u16) {
    // Console 面板用终端默认背景铺满（和 PTY 输出的默认 bg 一致）
    let default_bg = w.style(
        StyleColor::Default,
        StyleColor::Default,
        false, false, false, false,
    );
    w.fill_rect(0, top_y, term_w, h, default_bg);

    if let Some(pty) = &app.pty {
        let screen = pty.parser.screen();
        for row in 0..h {
            let y = top_y + row;
            // style 缓存：相邻同 style 只 intern 一次
            let mut last_key: Option<(StyleColor, StyleColor, bool)> = None;
            let mut last_st: u16 = 0;

            let mut col = 0u16;
            while col < term_w {
                let Some(cell) = screen.cell(row, col) else { col += 1; continue; };
                let contents = cell.contents();
                let fg = StyleColor::from_vt100(cell.fgcolor());
                let bg = StyleColor::from_vt100(cell.bgcolor());
                let bold = cell.bold();

                // 样式是否默认（fg=Default, bg=Default, 无 bold）
                let is_default_style = matches!(fg, StyleColor::Default)
                    && matches!(bg, StyleColor::Default)
                    && !bold;
                // 内容是否纯空白
                let is_blank = contents.trim().is_empty();

                // 关键修复：只跳过「默认样式 + 空白」的 cell。
                // 非默认样式的空格（比如内层 printf "\e[44m   \e[0m" 输出的蓝底空格）
                // 必须画出来，否则显示不出 ANSI 背景色的继承效果。
                if is_default_style && is_blank {
                    col += 1;
                    continue;
                }

                let key = (fg, bg, bold);
                let st = if Some(key) == last_key {
                    last_st
                } else {
                    let s = w.style(fg, bg, bold, false, false, false);
                    last_key = Some(key);
                    last_st = s;
                    s
                };

                if is_blank {
                    // 有样式但没内容 → 用空格画出这个 cell 的颜色
                    w.put_char(col, y, ' ', st);
                    col += 1;
                } else {
                    // 有内容 → 画（宽字符可能占 2 列）
                    let char_w: u16 = contents.chars().map(|c|
                        unicode_width::UnicodeWidthChar::width(c).unwrap_or(1).max(1) as u16
                    ).sum();
                    w.put_str_clipped(col, y, &contents, st, term_w);
                    // 宽字符会占用后续的 continuation cell，跳过
                    col += char_w.max(1);
                }
            }
        }
    
            // 【新增】虚拟光标：Console 有焦点 + 不在 scrollback 时，在 PTY 光标位置画反色块
            if app.focus_bottom
                && app.bottom_active_tab == BottomTab::Console
                && !pty.closed
                && pty.scroll_offset == 0
            {
                let (crow, ccol) = screen.cursor_position();
                if crow < h && ccol < term_w {
                    let cursor_y = top_y + crow;
                    let theme_bg = StyleColor::from_crossterm(app.theme.ui_bg_color);
                    let theme_fg = StyleColor::from_crossterm(app.theme.ui_fg_color);
                    let (fg, bg) = if let Some(cell) = screen.cell(crow, ccol) {
                        match (StyleColor::from_vt100(cell.fgcolor()), StyleColor::from_vt100(cell.bgcolor())) {
                            (StyleColor::Default, StyleColor::Default) => (theme_bg, theme_fg),
                            (StyleColor::Default, b) => (b, theme_fg),
                            (f, StyleColor::Default) => (theme_bg, f),
                            (f, b) => (b, f),
                        }
                    } else {
                        (theme_bg, theme_fg)
                    };
                    let cursor_st = w.style(fg, bg, false, false, false, false);
                    w.put_char(ccol, cursor_y, ' ', cursor_st);
                }
            }
} else {
        let st = s_pair(w, app.theme.ui_bottom_hint_fg_color, app.theme.ui_bottom_bg_color);
        w.put_str(2, top_y, crate::i18n::MSG_BOTTOM_NO_TERMINAL.get(), st);
    }
}

fn render_settings_list(w: &mut CanvasWriter, app: &App, term_w: u16, top_y: u16, h: u16) {
    let view_h = h as usize;
    let total_rows = {
        let mut row = 0usize;
        let mut last_cat: Option<crate::settings::SettingsCategory> = None;
        for item in crate::settings::SETTINGS_ITEMS.iter() {
            if last_cat != Some(item.category()) { row += 1; last_cat = Some(item.category()); }
            row += 2;
        }
        row
    };
    let max_scroll = total_rows.saturating_sub(view_h);
    let scroll = app.settings_scroll.min(max_scroll);

    let base_bg = app.theme.ui_bottom_bg_color;
    let base_fg = app.theme.ui_fg_color;
    let dim_fg = app.theme.ui_bottom_hint_fg_color;
    let focus_bg = app.theme.ui_activity_bar_active_bg_color;
    let focus_fg = app.theme.ui_activity_bar_active_fg_color;
    let value_fg = crossterm::style::Color::Yellow;

    let mut logical_row = 0usize;
    let mut last_cat: Option<crate::settings::SettingsCategory> = None;

    for (i, item) in crate::settings::SETTINGS_ITEMS.iter().enumerate() {
        // 分类标题
        if last_cat != Some(item.category()) {
            if logical_row >= scroll && logical_row < scroll + view_h {
                let y = top_y + (logical_row - scroll) as u16;
                let st = s_pair(w, dim_fg, base_bg);
                w.put_str_clipped(4, y, item.category().label().get(), st, term_w);
            }
            logical_row += 1;
            last_cat = Some(item.category());
        }
        // 设置项行
        if logical_row >= scroll && logical_row < scroll + view_h {
            let y = top_y + (logical_row - scroll) as u16;
            let focused = i == app.settings_focus;
            let editing = app.settings_edit.as_ref().map_or(false, |e| e.item == *item);
            let is_cmd = item.is_command();
            let bg = if focused || editing { focus_bg } else { base_bg };
            let fg = if focused || editing { focus_fg } else { base_fg };

            let bg_st = s_pair(w, bg, bg);
            w.fill_rect(0, y, term_w, 1, bg_st);

            let icon_color = if focused || editing { focus_fg } else { app.theme.ui_activity_bar_settings_fg_color };
            let ic_st = s_pair(w, icon_color, bg);
            w.put_str(4, y, item.icon(), ic_st);

            let label = item.label();
            let padded = pad_right(label.as_ref(), 20);
            let lbl_st = s_pair(w, fg, bg);
            w.put_str_clipped(6, y, &padded, lbl_st, term_w);

            if is_cmd {
                let hint = crate::i18n::MSG_SET_EDIT_THEME_HINT.get();
                let val_st = s_pair(w, value_fg, bg);
                w.put_str_clipped(26, y, hint, val_st, term_w);
            } else if editing {
                let edit = app.settings_edit.as_ref().unwrap();
                let chars: Vec<char> = edit.buffer.chars().collect();
                let cur = edit.cursor.min(chars.len());
                let val_st = s_pair(w, value_fg, bg);
                let rev_st = s_pair(w, bg, value_fg);

                w.put_char(26, y, '[', val_st);
                let mut x = 27u16;
                for (ci, c) in chars.iter().enumerate() {
                    if x >= term_w { break; }
                    if ci == cur {
                        w.put_char(x, y, *c, rev_st);
                    } else {
                        w.put_char(x, y, *c, val_st);
                    }
                    x += app.caps.char_width(*c) as u16;
                }
                if cur == chars.len() && x < term_w {
                    w.put_char(x, y, ' ', rev_st);
                    x += 1;
                }
                if x < term_w { w.put_char(x, y, ']', val_st); }
            } else {
                if let Some(bool_val) = item.bool_value(&app.settings) {
                    let written = render_switch(w, 26, y, bool_val, app);
                    if focused {
                        let arrow_x = 26 + written + 2;
                        if arrow_x + 3 < term_w {
                            let arrow_st = s_pair(w, dim_fg, bg);
                            w.put_str(arrow_x, y, "◀ ▶", arrow_st);
                        }
                    }
                } else {
                    let val = item.value_str(&app.settings);
                    let val_disp = truncate_width(&val, 18);
                    let val_st = s_pair(w, value_fg, bg);
                    w.put_str_clipped(26, y, &val_disp, val_st, term_w);
                    if focused {
                        let arrow_x = 26 + width(&val_disp) as u16 + 2;
                        if arrow_x + 3 < term_w {
                            let arrow_st = s_pair(w, dim_fg, bg);
                            w.put_str(arrow_x, y, "◀ ▶", arrow_st);
                        }
                    }
                }
            }
        }
        logical_row += 2;  // item + spacer
        if logical_row >= scroll + view_h { break; }
    }
}

fn render_theme_edit(w: &mut CanvasWriter, app: &App, term_w: u16, top_y: u16, h: u16) {
    let Some(editor) = &app.settings_editor else { return; };
    let gutter_st = s_pair(w, app.theme.ui_gutter_fg_color, app.theme.ui_bg_color);
    let text_st = s_pair(w, app.theme.ui_fg_color, app.theme.ui_bg_color);
    let bg_st = s_pair(w, app.theme.ui_bg_color, app.theme.ui_bg_color);
    let rev_st = s_pair(w, app.theme.ui_bg_color, app.theme.ui_fg_color);

    for i in 0..h as usize {
        let li = editor.scroll_y + i;
        let y = top_y + i as u16;
        w.fill_rect(0, y, term_w, 1, bg_st);
        if li >= editor.lines.len() { continue; }
        let num = format!("{:>3} ", li + 1);
        w.put_str(0, y, &num, gutter_st);
        let disp = truncate_width(&editor.lines[li], term_w.saturating_sub(4) as usize);

        let mut x = 4u16;
        let cursor_col = editor.cursor_col;
        let is_cursor_line = li == editor.cursor_row;
        for (ci, ch) in disp.chars().enumerate() {
            if x >= term_w { break; }
            let st = if is_cursor_line && ci == cursor_col { rev_st } else { text_st };
            w.put_char(x, y, ch, st);
            x += app.caps.char_width(ch) as u16;
        }
        if is_cursor_line && cursor_col >= disp.chars().count() && x < term_w {
            w.put_char(x, y, ' ', rev_st);
        }
    }
}

fn render_git_list(w: &mut CanvasWriter, app: &App, term_w: u16, top_y: u16, h: u16) {
    let view_h = h.saturating_sub(1) as usize;
    let max_scroll = app.git.accounts.len().saturating_sub(view_h);
    let scroll = app.git.scroll.min(max_scroll);

    let base_bg = app.theme.ui_bottom_bg_color;
    let base_fg = app.theme.ui_fg_color;
    let dim_fg = app.theme.ui_bottom_hint_fg_color;
    let focus_bg = app.theme.ui_activity_bar_active_bg_color;
    let focus_fg = app.theme.ui_activity_bar_active_fg_color;

    if app.git.accounts.is_empty() {
        let st = s_pair(w, dim_fg, base_bg);
        w.put_str(2, top_y, crate::i18n::GIT_EMPTY.get(), st);
    } else {
        for i in scroll..(scroll + view_h).min(app.git.accounts.len()) {
            let acc = &app.git.accounts[i];
            let y = top_y + (i - scroll) as u16;
            let focused = i == app.git.selected;
            let active = i == app.git.active;
            let bg = if focused { focus_bg } else { base_bg };
            let fg = if focused { focus_fg } else { base_fg };
            let bg_st = s_pair(w, bg, bg);
            w.fill_rect(0, y, term_w, 1, bg_st);
            let mark = if active { "*" } else { " " };
            let line = format!("{} {:<12} {:<14} {:<12} {}", mark, acc.name, acc.host, acc.username, acc.kind.label().get());
            let st = s_pair(w, fg, bg);
            let disp = truncate_width(&line, term_w.saturating_sub(2) as usize);
            w.put_str_clipped(2, y, &disp, st, term_w);
        }
    }

    let btn_y = top_y + h - 1;
    let btn_st = s_pair(w, focus_fg, focus_bg);
    let buttons = [(" New ", 1u16, 8u16), (" Edit ", 9, 16), (" Del ", 17, 24), (" Act ", 25, 32), (" Repos ", 33, 41)];
    for (label, x1, x2) in buttons.iter() {
        let bw = (*x2 - *x1) as usize;
        let txt = format!("{:^bw$}", label, bw = bw);
        w.put_str_clipped(*x1, btn_y, &txt, btn_st, *x2);
    }
}

fn render_git_wizard(w: &mut CanvasWriter, app: &App, term_w: u16, top_y: u16, h: u16) {
    let Some(wiz) = &app.git.wizard else { return; };
    let total = crate::git_store::GitWizard::total();
    let step = wiz.step + 1;
    let focus_bg = app.theme.ui_activity_bar_active_bg_color;
    let focus_fg = app.theme.ui_activity_bar_active_fg_color;
    let base_bg = app.theme.ui_bottom_bg_color;
    let dim_fg = app.theme.ui_bottom_hint_fg_color;
    let value_fg = crossterm::style::Color::Yellow;

    let prog = format!(" Step {}/{} — {}", step, total, wiz.label().get());
    let prog_st = s_pair(w, focus_fg, focus_bg);
    let pb_st = s_pair(w, focus_bg, focus_bg);
    w.fill_rect(0, top_y, term_w, 1, pb_st);
    w.put_str_clipped(2, top_y, &prog, prog_st, term_w);

    let card_y = top_y + 2;
    let q = format!("  {}: ", wiz.label().get());
    let q_st = s_pair(w, dim_fg, base_bg);
    w.put_str_clipped(2, card_y, &q, q_st, term_w);

    if wiz.is_choice() {
        let ssh_label = crate::i18n::GIT_AUTH_SSH.get();
        let tok_label = crate::i18n::GIT_AUTH_TOKEN.get();
        let ssh_bg = if wiz.kind == crate::git_store::GitAuthKind::SshKey { focus_bg } else { base_bg };
        let tok_bg = if wiz.kind == crate::git_store::GitAuthKind::Token { focus_bg } else { base_bg };
        let ssh_st = s_pair(w, focus_fg, ssh_bg);
        let tok_st = s_pair(w, focus_fg, tok_bg);
        w.put_str(4, card_y + 2, &format!(" {} ", ssh_label), ssh_st);
        let ssh_w = 4 + width(ssh_label) as u16 + 2;
        w.put_str(ssh_w, card_y + 2, &format!(" {} ", tok_label), tok_st);
    } else {
        let chars: Vec<char> = wiz.buffer.chars().collect();
        let cur = wiz.cursor.min(chars.len());
        let val_st = s_pair(w, value_fg, base_bg);
        let rev_st = s_pair(w, base_bg, value_fg);
        w.put_char(4, card_y + 2, '[', val_st);
        let mut x = 5u16;
        for (ci, c) in chars.iter().enumerate() {
            let st = if ci == cur { rev_st } else { val_st };
            let show = if wiz.step == 5 && ci != cur { '*' } else { *c };
            w.put_char(x, card_y + 2, show, st);
            x += 1;
        }
        if cur == chars.len() {
            w.put_char(x, card_y + 2, ' ', rev_st);
            x += 1;
        }
        w.put_char(x, card_y + 2, ']', val_st);
    }

    let btn_y = top_y + h - 1;
    let btn_st = s_pair(w, focus_fg, focus_bg);
    let back = if wiz.step > 0 { " Back " } else { " Cancel " };
    for (label, x1, x2) in [(back, 2u16, 12u16), (" Next ", 14, 24), (" Cancel ", 26, 36)].iter() {
        let bw = (*x2 - *x1) as usize;
        let txt = format!("{:^bw$}", label, bw = bw);
        w.put_str_clipped(*x1, btn_y, &txt, btn_st, *x2);
    }
}

fn render_git_repos(w: &mut CanvasWriter, app: &App, term_w: u16, top_y: u16, h: u16) {
    let view_h = h.saturating_sub(1) as usize;
    let base_bg = app.theme.ui_bottom_bg_color;
    let base_fg = app.theme.ui_fg_color;
    let dim_fg = app.theme.ui_bottom_hint_fg_color;
    let focus_bg = app.theme.ui_activity_bar_active_bg_color;
    let focus_fg = app.theme.ui_activity_bar_active_fg_color;

    if app.git.repos_loading {
        let st = s_pair(w, dim_fg, base_bg);
        w.put_str(2, top_y, "Loading repositories...", st);
    } else if let Some(err) = &app.git.repos_error {
        let st = s_pair(w, crossterm::style::Color::Red, base_bg);
        let disp = truncate_width(err, term_w.saturating_sub(4) as usize);
        w.put_str(2, top_y, &disp, st);
    } else if app.git.repos.is_empty() {
        let st = s_pair(w, dim_fg, base_bg);
        w.put_str(2, top_y, "No repositories found.", st);
    } else {
        let max_scroll = app.git.repos.len().saturating_sub(view_h);
        let scroll = app.git.repo_scroll.min(max_scroll);
        for i in scroll..(scroll + view_h).min(app.git.repos.len()) {
            let repo = &app.git.repos[i];
            let y = top_y + (i - scroll) as u16;
            let focused = i == app.git.repo_selected;
            let bg = if focused { focus_bg } else { base_bg };
            let fg = if focused { focus_fg } else { base_fg };
            let bg_st = s_pair(w, bg, bg);
            w.fill_rect(0, y, term_w, 1, bg_st);
            let vis = if repo.private { "private" } else { "public" };
            let line = format!(" {:<22} {:<8} {}", repo.name, vis, repo.url);
            let st = s_pair(w, fg, bg);
            let disp = truncate_width(&line, term_w as usize);
            w.put_str(0, y, &disp, st);
        }
    }

    let btn_y = top_y + h - 1;
    let btn_st = s_pair(w, focus_fg, focus_bg);
    for (label, x1, x2) in [(" Clone ", 1u16, 10u16), (" Pull ", 11, 19), (" Push ", 20, 28), (" Back ", 29, 37)].iter() {
        let bw = (*x2 - *x1) as usize;
        let txt = format!("{:^bw$}", label, bw = bw);
        w.put_str_clipped(*x1, btn_y, &txt, btn_st, *x2);
    }
}


/// 4 列宽的图形开关：
/// 关闭 → 左 2 列反色 + 右 2 列红
/// 开启 → 左 2 列绿 + 右 2 列反色
/// 用 `█` 画块，宽度用 `app.caps.char_width` 测量（适配歧义宽度终端）
fn render_switch(w: &mut CanvasWriter, x: u16, y: u16, on: bool, app: &App) -> u16 {
    let inverse = app.theme.ui_fg_color;         // 主题反色：用 fg 色当块背景
    let green = app.theme.ui_confirm_no_bg_color;  // 绿
    let red = app.theme.ui_confirm_yes_bg_color;   // 红

    let (left_bg, right_bg) = if on {
        (green, inverse)
    } else {
        (inverse, red)
    };

    let block_w = app.caps.char_width('█') as u16;
    if block_w == 0 { return 0; }

    let mut x_cur = x;
    let mut left_cols = 0u16;
    while left_cols < 2 {
        let st = s_pair(w, left_bg, left_bg);
        w.put_char(x_cur, y, '█', st);
        x_cur += block_w;
        left_cols += block_w;
    }
    let mut right_cols = 0u16;
    while right_cols < 2 {
        let st = s_pair(w, right_bg, right_bg);
        w.put_char(x_cur, y, '█', st);
        x_cur += block_w;
        right_cols += block_w;
    }
    x_cur - x
}
