use crate::app::{App, BottomTab, ConfirmAction, ContextMenu, CONTEXT_MENU_ITEMS, ACTIVITY_BAR_W};
use crate::ui::activity_bar::ACTIVITY_ITEMS;
use crate::editor::Editor;
use crate::geometry::{calc_editor_view, get_gutter_width};
use crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    Editor,
    Sidebar,
    Bottom(BottomTab),
}

fn effective_focus(app: &App) -> Focus {
    if app.bottom_open && app.focus_bottom {
        Focus::Bottom(app.bottom_active_tab)
    } else if !app.focus_bottom && app.sidebar_open && app.focus_sidebar {
        Focus::Sidebar
    } else {
        Focus::Editor
    }
}

/// 键盘事件主入口。只做分发，不包含具体处理逻辑。
///
/// 分发顺序（先匹配先执行）：
/// 1. Ctrl+B 侧栏切换
/// 2. Git Wizard modal（严格拦截，防止键盘落到编辑器）
/// 3. Context menu / Input dialog / Confirm dialog
/// 4. Ctrl 全局快捷键
/// 5. Focus 分发：Editor / Sidebar / Bottom(tab)
pub fn handle_key(app: &mut App, key: KeyEvent, term_w: u16, term_h: u16) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);

    // 【新增】：Console 焦点 + PTY 活跃 → 键盘全透传给 PTY
    //   Alt+Esc        退出 Console 焦点
    //   Alt+PageUp/Dn  滚外层 PTY 历史
    //   其余所有键（含 Ctrl+B/Q/J/S/N/C/V）都进 PTY，让内层应用完整交互
    if app.bottom_open && app.focus_bottom && app.bottom_active_tab == BottomTab::Console && app.pty.is_some() {
        if alt && key.code == KeyCode::Esc {
            app.focus_bottom = false;
            return;
        }
        if alt && matches!(key.code, KeyCode::PageUp) {
            if let Some(pty) = &mut app.pty { pty.scroll_up(10); }
            return;
        }
        if alt && matches!(key.code, KeyCode::PageDown) {
            if let Some(pty) = &mut app.pty { pty.scroll_down(10); }
            return;
        }
        if let Some(pty) = &mut app.pty {
            pty.write_input(key);
        }
        return;
    }

    // 1. Ctrl+B：切换侧栏
    if ctrl && key.code == KeyCode::Char('b') {
        app.sidebar_open = !app.sidebar_open;
        if !app.sidebar_open {
            app.focus_sidebar = false;
        }
        return;
    }

    // 2. Wizard modal：严格拦截
    if app.git.mode == crate::git_store::GitPanelMode::Wizard {
        handle_git_key(app, key, ctrl, term_w);
        return;
    }

    // 3. Modal: 右键菜单
    if app.context_menu.is_some() {
        handle_context_menu_key(app, key);
        return;
    }

    // 4. Modal: 输入对话框
    if app.input_dialog.is_some() {
        handle_input_dialog_key(app, key);
        return;
    }

    // 5. Modal: 确认对话框
    if app.confirm_dialog.is_some() {
        handle_confirm_dialog_key(app, key);
        return;
    }

    // 6. Ctrl 全局快捷键
    if ctrl {
        handle_ctrl_shortcut(app, key, term_w, term_h);
        return;
    }

    // 7. Focus 分发
    match effective_focus(app) {
        Focus::Bottom(tab) => handle_bottom_key(app, tab, key, term_w, term_h),
        Focus::Sidebar => handle_sidebar_key(app, key, term_h),
        Focus::Editor => handle_editor_key(app, key, term_w, term_h),
    }
}

fn handle_context_menu_key(app: &mut App, key: KeyEvent) {
    let total = CONTEXT_MENU_ITEMS.len();
    let mut exec_idx: Option<usize> = None;
    let mut close = false;
    {
        let menu = app.context_menu.as_mut().unwrap();
        match key.code {
            KeyCode::Up => {
                menu.focus = if menu.focus == 0 { total - 1 } else { menu.focus - 1 };
            }
            KeyCode::Down | KeyCode::Tab => {
                menu.focus = (menu.focus + 1) % total;
            }
            KeyCode::Enter => { exec_idx = Some(menu.focus); }
            _ => { close = true; }
        }
    }
    if let Some(idx) = exec_idx {
        app.execute_context_menu(idx);
    } else if close {
        app.context_menu = None;
    }
}

fn handle_input_dialog_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Enter => { app.dispatch_input_dialog(); }
        KeyCode::Esc => { app.input_dialog = None; }
        KeyCode::Char(c) => {
            if let Some(dialog) = app.input_dialog.as_mut() {
                dialog.input.push(c);
            }
        }
        KeyCode::Backspace => {
            if let Some(dialog) = app.input_dialog.as_mut() {
                dialog.input.pop();
            }
        }
        KeyCode::Tab => {
            let current_input = app.input_dialog.as_ref().unwrap().input.clone();
            let base_dir = app.input_dialog.as_ref().unwrap().base_dir.clone();
            if let Some(completed) = app.complete_filename(&base_dir, &current_input) {
                if let Some(dialog) = app.input_dialog.as_mut() {
                    dialog.input = completed;
                }
            }
        }
        _ => {}
    }
}

fn handle_confirm_dialog_key(app: &mut App, key: KeyEvent) {
    let dialog = app.confirm_dialog.as_mut().unwrap();
    match key.code {
        KeyCode::Left | KeyCode::Right | KeyCode::Tab => {
            dialog.focus = if dialog.focus == 0 { 1 } else { 0 };
        }
        KeyCode::Enter => {
            let dialog = app.confirm_dialog.take().unwrap();
            if dialog.focus == 0 {
                match dialog.action {
                    ConfirmAction::CloseTab(idx) => app.close_tab(idx),
                    ConfirmAction::Quit => {
                        app.should_quit = true;
                    }
                    ConfirmAction::Delete(path) => app.exec_delete(path),
                    ConfirmAction::GitDelete(idx) => {
                        app.git.delete_account(idx);
                        app.show_toast(crate::i18n::GIT_TOAST_DELETED);
                    }
                }
            }
        }
        KeyCode::Esc => { app.confirm_dialog = None; }
        _ => {}
    }
}

fn handle_ctrl_shortcut(app: &mut App, key: KeyEvent, term_w: u16, term_h: u16) {
    match key.code {
        KeyCode::Char('q') => app.request_quit(),
        KeyCode::Char('n') => {
            app.tabs.push(Editor::new());
            app.active_tab = app.tabs.len() - 1;
        }
        KeyCode::Char('c') => {
            if !app.tabs.is_empty() {
                if let Some(copied) = app.active_ed().copy_selection() {
                    app.clipboard = copied;
                    app.show_toast(crate::i18n::MSG_TOAST_COPIED);
                }
            }
        }
        KeyCode::Char('v') => {
            if !app.tabs.is_empty() {
                let txt = app.clipboard.clone();
                if !txt.is_empty() {
                    app.active_ed_mut().paste_text(&txt);
                }
            }
        }
        KeyCode::Char('j') => {
            app.bottom_open = !app.bottom_open;
            if app.bottom_open {
                app.bottom_active_tab = BottomTab::Console;
                if app.pty.is_none() {
                    app.pty = Some(crate::pty_panel::PtyPanel::new(
                        app.bottom_h.saturating_sub(1),
                        term_w.saturating_sub(crate::app::ACTIVITY_BAR_W),
                    ));
                }
                app.focus_bottom = true;
            } else {
                app.focus_bottom = false;
            }
        }
        KeyCode::Char('s') | KeyCode::Char('S') => {
            if !app.tabs.is_empty() {
                let force_save_as = key.modifiers.contains(KeyModifiers::SHIFT)
                    || matches!(key.code, KeyCode::Char('S'))
                    || app.active_ed().path.is_none();
                if force_save_as {
                    app.open_save_as_dialog();
                } else {
                    match app.active_ed_mut().save() {
                        Ok(()) => app.show_toast(crate::i18n::MSG_TOAST_SAVED),
                        Err(e) => app.show_toast(
                            crate::i18n::MSG_TOAST_FAILED_SAVE
                                .replace("{}", e.to_string().as_str()),
                        ),
                    }
                }
            }
        }
        KeyCode::Home => {
            if !app.tabs.is_empty() {
                let view = calc_editor_view(app, term_w, term_h);
                let view_h = view.h as usize;
                let view_w = view.w.saturating_sub(get_gutter_width(app)) as usize;
                let ed = app.active_ed_mut();
                ed.move_file_start();
                ed.ensure_cursor_visible(view_h, view_w);
            }
        }
        KeyCode::End => {
            if !app.tabs.is_empty() {
                let view = calc_editor_view(app, term_w, term_h);
                let view_h = view.h as usize;
                let view_w = view.w.saturating_sub(get_gutter_width(app)) as usize;
                let ed = app.active_ed_mut();
                ed.move_file_end();
                ed.ensure_cursor_visible(view_h, view_w);
            }
        }
        _ => {}
    }
}

fn handle_bottom_key(app: &mut App, tab: BottomTab, key: KeyEvent, term_w: u16, term_h: u16) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match tab {
        BottomTab::Git => handle_git_key(app, key, ctrl, term_w),
        BottomTab::Settings => handle_settings(app, key, ctrl),
        BottomTab::Console => handle_console_key(app, key),
        _ => {}
    }
    let _ = term_h;
}

fn handle_console_key(app: &mut App, key: KeyEvent) {
    if key.code == KeyCode::Esc {
        app.focus_bottom = false;
        return;
    }
    if key.code == KeyCode::PageUp {
        if let Some(pty) = &mut app.pty { pty.scroll_up(10); }
        return;
    }
    if key.code == KeyCode::PageDown {
        if let Some(pty) = &mut app.pty { pty.scroll_down(10); }
        return;
    }
    if let Some(pty) = &mut app.pty {
        pty.write_input(key);
    }
}

fn handle_editor_key(app: &mut App, key: KeyEvent, term_w: u16, term_h: u16) {
    if app.tabs.is_empty() {
        if key.code == KeyCode::Char('n') {
            app.tabs.push(Editor::new());
            app.active_tab = 0;
        }
        return;
    }

    if app.active_ed().completion.active {
        let ed = app.active_ed_mut();
        match key.code {
            KeyCode::Up => { ed.completion.prev(10); return; }
            KeyCode::Down => { ed.completion.next(10); return; }
            KeyCode::Enter | KeyCode::Tab => { ed.commit_completion(); return; }
            KeyCode::Esc => { ed.completion.close(); return; }
            _ => { ed.completion.close(); }
        }
    }

    if app.active_ed().snippet.is_some() {
        match key.code {
            KeyCode::Tab => { app.active_ed_mut().advance_snippet(); return; }
            KeyCode::Esc => { app.active_ed_mut().cancel_snippet(); return; }
            KeyCode::Enter => {
                let is_rename = app.active_ed().snippet.as_ref().map_or(false, |s| s.is_rename);
                if is_rename {
                    app.active_ed_mut().confirm_snippet();
                } else {
                    app.active_ed_mut().advance_snippet();
                }
                return;
            }
            _ => {}
        }
    }

    if key.code == KeyCode::F(2) {
        if !app.tabs.is_empty() {
            app.active_ed_mut().start_rename();
        }
        return;
    }

    let view = calc_editor_view(app, term_w, term_h);
    let view_h = view.h as usize;
    let view_w = view.w.saturating_sub(get_gutter_width(app)) as usize;
    let tab_width = app.settings.tab_width as usize;
    let auto_indent = app.settings.auto_indent;
    let auto_pair = app.settings.auto_pair;
    let ed = app.active_ed_mut();

    match key.code {
        KeyCode::Tab => { ed.indent(tab_width); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::BackTab => { ed.unindent(tab_width); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Char(c) => { ed.insert_char(c, auto_pair); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Enter => { ed.insert_newline(auto_indent, tab_width); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Backspace => { ed.backspace(); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Left => { ed.selection_anchor = None; ed.move_left(); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Right => { ed.selection_anchor = None; ed.move_right(); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Up => { ed.selection_anchor = None; ed.move_up(); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Down => { ed.selection_anchor = None; ed.move_down(); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Home => { ed.selection_anchor = None; ed.move_home(); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::End => { ed.selection_anchor = None; ed.move_end(); ed.ensure_cursor_visible(view_h, view_w); }
        _ => {}
    }
}

pub fn handle_mouse(app: &mut App, mouse: MouseEvent, term_w: u16, term_h: u16) -> bool {
    if app.input_dialog.is_some() { return false; }

    if app.confirm_dialog.is_some() {
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
            let dialog = app.confirm_dialog.as_ref().unwrap();
            let layout = crate::geometry::get_dialog_layout(dialog, term_w, term_h);
            if mouse.row == layout.btn_y {
                if mouse.column >= layout.btn_yes_x && mouse.column < layout.btn_yes_x + layout.btn_w {
                    let dialog = app.confirm_dialog.take().unwrap();
                    match dialog.action {
                        ConfirmAction::CloseTab(idx) => app.close_tab(idx),
                        ConfirmAction::Quit => {
                            app.should_quit = true;
                        }
                        ConfirmAction::Delete(path) => app.exec_delete(path),
                        ConfirmAction::GitDelete(idx) => {
                            app.git.delete_account(idx);
                            app.show_toast(crate::i18n::GIT_TOAST_DELETED);
                        }
                    }
                    return true;
                } else if mouse.column >= layout.btn_no_x && mouse.column < layout.btn_no_x + layout.btn_w {
                    app.confirm_dialog = None;
                    return true;
                }
            }
        }
        return false;
    }

    let mx = mouse.column;
    let my = mouse.row;
    let ab = ACTIVITY_BAR_W;
    let sb = if app.sidebar_open { app.sidebar_w } else { 0 };
    let tab_start_x = ab + (if app.sidebar_open { app.sidebar_w } else { 2 });
    let bottom_boundary = term_h.saturating_sub(if app.bottom_open { app.bottom_h } else { 0 });
    let view = calc_editor_view(app, term_w, term_h);
    let gw = get_gutter_width(app);

    // 【新增】：Console 鼠标追踪活跃时，鼠标事件转发给 PTY
    // （内层应用启用 mouse tracking 后，鼠标点击/拖动/滚轮都归内层处理）
    if app.bottom_open && my >= bottom_boundary && app.bottom_active_tab == BottomTab::Console && mx >= ab {
        let tracking = app.pty.as_ref().map_or(false, |p| p.is_mouse_captured());
        if tracking {
            app.focus_bottom = true;
            app.focus_sidebar = false;
            if my > bottom_boundary {
                if let Some(pty) = &mut app.pty {
                    let pty_col = mx.saturating_sub(ab);
                    let pty_row = my - bottom_boundary - 1;
                    pty.send_mouse_event(mouse.kind, pty_col, pty_row);
                }
            }
            return true;
        }
    }

    let mut changed = false;

    match mouse.kind {
        MouseEventKind::Down(MouseButton::Right) => {
            if app.sidebar_open && mx >= ab && mx < ab + sb && my >= 2 && my < bottom_boundary {
                app.focus_sidebar = true;
                let rel_y = (my - 2) as usize;
                let item_idx = rel_y + app.tree.scroll_y;
                
                if item_idx < app.tree.items.len() {
                    let node = app.tree.items[item_idx].clone();
                    app.tree.selected = item_idx;
                    
                    let base_dir = if node.is_dir {
                        node.path.clone()
                    } else if let Some(parent) = node.path.parent() {
                        parent.to_path_buf()
                    } else {
                        app.tree.root.clone()
                    };
                    
                    app.context_menu = Some(ContextMenu {
                        x: mx,
                        y: my,
                        base_dir,
                        target: node.path,
                        is_dir: node.is_dir,
                        focus: 0,
                    });
                }
            }
            return true;
        }
        MouseEventKind::Down(MouseButton::Left) => {
            // 【新】：优先处理 Git 面板的按钮和行点击（绕开之前可能没打上的 patch）
            if app.bottom_open && app.bottom_active_tab == BottomTab::Git && my >= bottom_boundary {
                if handle_git_mouse(app, mx.saturating_sub(ab), my, bottom_boundary) {
                    return true;
                }
            }

            // 【活动栏点击】：每个图标占 3 行区块（上 1 + 图标 + 下 1）
            if mx < ab && my >= 1 && my < term_h {
                // activity bar 优先级高于 bottom panel，一直到底部
                let act_total_h = term_h.saturating_sub(1);
                let start_y = crate::ui::activity_bar::calc_start_y(act_total_h);
                let item_h = crate::ui::activity_bar::ACTIVITY_ITEM_H;
                let count = ACTIVITY_ITEMS.len() as u16;
                let total_h = count * item_h;
                if my >= start_y && my < start_y + total_h {
                    let idx = ((my - start_y) / item_h) as usize;
                    if idx < ACTIVITY_ITEMS.len() {
                        let tab = ACTIVITY_ITEMS[idx].tab;
                        app.activate_bottom_tab(tab, term_w);
                        return true;
                    }
                }
                return false;
            }

            // 【侧栏展开】
            if !app.sidebar_open && mx >= ab && mx < ab + 2 && my > 0 && my < bottom_boundary {
                app.sidebar_open = true;
                return true;
            }

            if let Some(menu) = app.context_menu.as_ref() {
                let menu_w = 20u16;
                let item_count = CONTEXT_MENU_ITEMS.len() as u16;
                let menu_h = item_count + 2;
                let mut x = menu.x;
                let mut y = menu.y;
                if x + menu_w > term_w { x = term_w.saturating_sub(menu_w); }
                if y + menu_h > term_h { y = term_h.saturating_sub(menu_h); }
                
                if mx >= x && mx < x + menu_w && my >= y + 1 && my < y + 1 + item_count {
                    let focus = (my - y - 1) as usize;
                    app.execute_context_menu(focus);
                    return true;
                } else {
                    app.context_menu = None;
                    return true;
                }
            }

            app.drag_start_time = None;

            if app.bottom_open && my == bottom_boundary && mx >= ab {
                app.dragging_h = true;
                return true;
            }

            if app.sidebar_open && mx >= ab + sb.saturating_sub(1) && mx <= ab + sb + 1 && my > 0 && my < bottom_boundary {
                app.dragging_v = true;
                return true;
            }

            if app.bottom_open && my >= bottom_boundary {
                app.focus_bottom = true;
                if my > bottom_boundary && app.bottom_active_tab == BottomTab::Settings {
                    app.dragging_settings = true;
                    app.drag_start_y = my;
                    app.drag_start_time = Some(Instant::now());
                    match app.settings_mode {
                        crate::settings::SettingsMode::List => {
                            app.drag_initial_scroll_y = app.settings_scroll;
                            let visual_row = (my - bottom_boundary - 1) as usize;
                            if let Some(idx) = settings_visual_to_item(app, visual_row) {
                                app.settings_focus = idx;
                                ensure_settings_focus_visible(app);
                                if mx >= ab + 24 {
                                    if let Some(item) = crate::settings::SETTINGS_ITEMS.get(idx) {
                                        if item.is_command() {
                                            enter_theme_edit(app);
                                            app.settings_edit = None;
                                            app.drag_initial_scroll_y = app.settings_editor.as_ref().map_or(0, |e| e.scroll_y);
                                        }
 else if item.bool_value(&app.settings).is_some() {
                                        item.step(&mut app.settings, true);
                                        app.settings.save();
                                        app.settings_edit = None;
                                    } else {
                                            let initial = item.initial_edit(&app.settings);
                                            let cursor = initial.chars().count();
                                            app.settings_edit = Some(crate::settings::SettingsEdit {
                                                item: *item,
                                                buffer: initial,
                                                cursor,
                                            });
                                        }
                                    }
                                } else {
                                    app.settings_edit = None;
                                }
                            }
                        }
                        crate::settings::SettingsMode::ThemeEdit => {
                            app.drag_initial_scroll_y = app.settings_editor.as_ref().map_or(0, |e| e.scroll_y);
                            if let Some(editor) = app.settings_editor.as_mut() {
                                let visual_row = (my - bottom_boundary - 1) as usize;
                                let target_row = editor.scroll_y + visual_row;
                                if target_row < editor.lines.len() {
                                    let max_col = editor.line_char_len(target_row);
                                    let target_col = (mx.saturating_sub(ab + 4) as usize).min(max_col);
                                    editor.cursor_row = target_row;
                                    editor.cursor_col = target_col;
                                    editor.selection_anchor = Some((target_row, target_col));
                                    editor.preferred_col = None;
                                }
                            }
                        }
                    }
                }
                return true;
            } else {
                app.focus_bottom = false;
            }

            if my == 0 && mx >= term_w.saturating_sub(3) && mx < term_w {
                app.request_quit();
                return true;
            }
            
            if app.sidebar_open && my == 1 && mx >= ab + 1 && mx <= ab + 3 {
                app.sidebar_open = false;
                return true;
            }
            
            if my == 1 && mx >= tab_start_x {
                app.focus_sidebar = false;
                let mut x = tab_start_x;
                for (i, tab) in app.tabs.iter().enumerate() {
                    let name = tab.path.as_ref()
                        .and_then(|p| p.file_name()).and_then(|s| s.to_str())
                        .unwrap_or(crate::i18n::MSG_UNTITLED.as_ref());
                    let mod_char = if tab.modified { "*" } else { " " };
                    let close_char = if i == app.active_tab { "×" } else { " " };
                    let disp = format!(" {} {} {} ", name, mod_char, close_char);
                    let w = crate::ui::width(&disp) as u16;
                    if mx >= x && mx < x + w {
                        if i == app.active_tab && mx == x + w - 2 {
                            app.request_close_tab(i);
                        } else {
                            app.active_tab = i;
                            app.tabs[i].render_cache.borrow_mut().clear();
                        }
                        return true;
                    }
                    x += w;
                }
                return false;
            }
            
            if app.sidebar_open && mx >= ab && mx < ab + sb && my >= 2 && my < bottom_boundary {
                let rel_y = (my - 2) as usize;
                let item_idx = rel_y + app.tree.scroll_y;
                
                if item_idx < app.tree.items.len() {
                    let node = app.tree.items[item_idx].clone();
                    
                    if node.is_dir {
                        app.tree.selected = item_idx;
                        app.tree.toggle_dir();
                    } else {
                        let now = Instant::now();
                        let is_double_click = app.last_click_idx == Some(item_idx)
                            && app.last_click_time.map_or(false, |t| now.duration_since(t).as_millis() < 400);

                        if is_double_click {
                            let path = node.path;
                            if let Some(idx) = app.tabs.iter().position(|t| t.path.as_ref() == Some(&path)) {
                                app.active_tab = idx;
                                app.tabs[idx].render_cache.borrow_mut().clear();
                            } else {
                                let mut ed = Editor::new();
                                if ed.load(path).is_ok() {
                                    app.tabs.push(ed);
                                    app.active_tab = app.tabs.len() - 1;
                                }
                            }
                            app.last_click_idx = None;
                        } else {
                            app.tree.selected = item_idx;
                            app.tree.ensure_selected_visible(bottom_boundary.saturating_sub(2) as usize);
                            app.last_click_time = Some(now);
                            app.last_click_idx = Some(item_idx);
                        }
                    }
                }
                return true;
            }

            if !app.tabs.is_empty() && mx >= view.x && mx < view.x + view.w && my >= view.y && my < view.y + view.h {
                app.focus_sidebar = false;
                if let Some((row, col)) = mouse_to_text_pos(app, mx, my, term_w, term_h) {
                    let now = Instant::now();
                    let is_multi = app.last_editor_click_time.map_or(false, |t| now.duration_since(t).as_millis() < 400);
                    
                    if is_multi {
                        app.editor_click_count += 1;
                    } else {
                        app.editor_click_count = 1;
                    }
                    app.last_editor_click_time = Some(now);

                    let is_touch = app.is_touch_mode;
                    if is_touch && app.editor_click_count == 1 {
                        let initial_scroll = app.active_ed().scroll_y;
                        app.drag_start_time = Some(Instant::now());
                        app.drag_start_y = my;
                        app.drag_initial_scroll_y = initial_scroll;
                    }

                    let click_count = app.editor_click_count;
                    if click_count >= 3 {
                        app.editor_click_count = 0;
                    }

                    let ed = app.active_ed_mut();
                    match click_count {
                        2 => ed.select_word(row, col),
                        3 => ed.select_line(row),
                        _ => {
                            ed.set_cursor(row, col);
                            if is_touch {
                                ed.selection_anchor = None;
                            } else {
                                ed.selection_anchor = Some((row, col));
                            }
                        }
                    }
                    changed = true;
                }
            }
        }
        MouseEventKind::Drag(MouseButton::Left) => {
            if app.dragging_settings {
                match app.settings_mode {
                    crate::settings::SettingsMode::List => {
                        let dy = my as i32 - app.drag_start_y as i32;
                        let scroll_delta = -(dy / 2);
                        if scroll_delta != 0 {
                            let view_h = app.bottom_h.saturating_sub(1) as usize;
                            let total_rows = settings_total_rows();
                            let max_scroll = total_rows.saturating_sub(view_h);
                            let new_scroll = (app.drag_initial_scroll_y as i32 + scroll_delta)
                                .clamp(0, max_scroll as i32) as usize;
                            if new_scroll != app.settings_scroll {
                                app.settings_scroll = new_scroll;
                                app.settings_edit = None;
                                changed = true;
                            }
                        }
                    }
                    crate::settings::SettingsMode::ThemeEdit => {
                        let mut handled_scroll = false;
                        if app.is_touch_mode {
                            if let Some(t0) = app.drag_start_time {
                                let elapsed = t0.elapsed().as_millis();
                                if elapsed < 400 {
                                    let dy = my as i32 - app.drag_start_y as i32;
                                    let scroll_delta = -(dy / 2);
                                    if scroll_delta != 0 {
                                        if let Some(editor) = app.settings_editor.as_mut() {
                                            let content_h = app.bottom_h.saturating_sub(1) as usize;
                                            let max_scroll = editor.lines.len().saturating_sub(content_h);
                                            let new_scroll = (app.drag_initial_scroll_y as i32 + scroll_delta)
                                                .clamp(0, max_scroll as i32) as usize;
                                            editor.set_scroll_y(new_scroll, content_h);
                                            editor.selection_anchor = None;
                                            changed = true;
                                        }
                                    }
                                    handled_scroll = true;
                                } else {
                                    app.drag_start_time = None;
                                }
                            }
                        }
                        if !handled_scroll {
                            if let Some(editor) = app.settings_editor.as_mut() {
                                let content_h = app.bottom_h.saturating_sub(1) as usize;
                                let visual_row = if my <= bottom_boundary {
                                    0
                                } else {
                                    ((my - bottom_boundary - 1) as usize).min(content_h.saturating_sub(1))
                                };
                                let target_row = (editor.scroll_y + visual_row).min(editor.lines.len().saturating_sub(1));
                                let max_col = editor.line_char_len(target_row);
                                let target_col = (mx.saturating_sub(4) as usize).min(max_col);
                                if editor.cursor_row != target_row || editor.cursor_col != target_col {
                                    editor.cursor_row = target_row;
                                    editor.cursor_col = target_col;
                                    editor.preferred_col = None;
                                    changed = true;
                                }
                            }
                        }
                    }
                }
                return changed;
            }

            if app.dragging_v {
                let new_w = mx.clamp(15, term_w / 2);
                if new_w != app.sidebar_w { app.sidebar_w = new_w; changed = true; }
            } else if app.dragging_h {
                let new_h = term_h.saturating_sub(my).clamp(3, term_h.saturating_sub(2));
                if new_h != app.bottom_h { 
                    app.bottom_h = new_h; 
                    if let Some(pty) = &mut app.pty {
                        pty.resize(new_h.saturating_sub(1), term_w);
                    }
                    changed = true; 
                }
            } else if !app.tabs.is_empty() {
                if app.is_touch_mode && app.drag_start_time.is_some() {
                    let elapsed = app.drag_start_time.unwrap().elapsed().as_millis();
                    if elapsed < 400 {
                        let dy = my as i32 - app.drag_start_y as i32;
                        let scroll_delta = -(dy / 2);
                        let view_h = view.h as usize;
                        let new_scroll = (app.drag_initial_scroll_y as i32 + scroll_delta).max(0) as usize;
                        app.active_ed_mut().set_scroll_y(new_scroll, view_h);
                        return true;
                    } else {
                        app.drag_start_time = None;
                        let ed = app.active_ed_mut();
                        if ed.selection_anchor.is_none() {
                            ed.selection_anchor = Some((ed.cursor_row, ed.cursor_col));
                        }
                    }
                }
                
                if app.active_ed().selection_anchor.is_some() {
                    let text_start_x = view.x + gw;
                    if mx >= text_start_x {
                        if let Some((row, col)) = mouse_to_text_pos(app, mx, my, term_w, term_h) {
                            let ed = app.active_ed_mut();
                            if ed.cursor_row != row || ed.cursor_col != col {
                                ed.set_cursor(row, col);
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
        MouseEventKind::Up(MouseButton::Left) => {
            let was_dragging = app.dragging_v || app.dragging_h || app.dragging_settings;
            app.dragging_v = false;
            app.dragging_h = false;
            app.dragging_settings = false;
            app.drag_start_time = None;
            if was_dragging { changed = true; }
        }
        MouseEventKind::ScrollUp => {
            // Settings 列表滚轮
            if app.bottom_open && app.bottom_active_tab == BottomTab::Settings && my >= bottom_boundary {
                match app.settings_mode {
                    crate::settings::SettingsMode::List => {
                        let view_h = app.bottom_h.saturating_sub(1) as usize;
                        let total_rows = settings_total_rows();
                        let max_scroll = total_rows.saturating_sub(view_h);
                        app.settings_scroll = app.settings_scroll.saturating_sub(3).min(max_scroll);
                    }
                    crate::settings::SettingsMode::ThemeEdit => {
                        if let Some(editor) = app.settings_editor.as_mut() {
                            let content_h = app.bottom_h.saturating_sub(1) as usize;
                            if content_h > 0 {
                                editor.scroll_up(3, content_h);
                            }
                        }
                    }
                }
                return true;
            }
            if app.sidebar_open && mx >= ab && mx < ab + sb && my >= 2 && my < bottom_boundary {
                app.tree.scroll_up(3);
                changed = true;
            } else if app.bottom_open && my >= bottom_boundary {
                // 【新行为】：应用抓鼠标就发事件（vim/tmux 自己滚），否则本地滚动看历史
                if let Some(pty) = &mut app.pty {
                    if pty.is_mouse_captured() {
                        pty.send_mouse_scroll(true);
                    } else {
                        pty.scroll_up(3);
                    }
                }
                changed = true;
            } else if !app.tabs.is_empty() && mx >= sb && my < bottom_boundary {
                let view_h = view.h as usize;
                let ed = app.active_ed_mut();
                ed.selection_anchor = None;
                ed.scroll_up(3, view_h);
                changed = true;
            }
        }
        MouseEventKind::ScrollDown => {
            if app.sidebar_open && mx >= ab && mx < ab + sb && my >= 2 && my < bottom_boundary {
                let view_h = bottom_boundary.saturating_sub(2) as usize;
                app.tree.scroll_down(3, view_h);
                changed = true;
            } else if app.bottom_open && my >= bottom_boundary {
                if let Some(pty) = &mut app.pty {
                    if pty.is_mouse_captured() {
                        pty.send_mouse_scroll(false);
                    } else {
                        pty.scroll_down(3);
                    }
                }
                changed = true;
            } else if !app.tabs.is_empty() && mx >= sb && my < bottom_boundary {
                let view_h = view.h as usize;
                let ed = app.active_ed_mut();
                ed.selection_anchor = None;
                ed.scroll_down(3, view_h);
                changed = true;
            }
        }
        _ => { return false; }
    }
    changed
}

fn mouse_to_text_pos(app: &App, mx: u16, my: u16, term_w: u16, term_h: u16) -> Option<(usize, usize)> {
    if app.tabs.is_empty() { return None; }
    let view = calc_editor_view(app, term_w, term_h);
    if view.w == 0 || view.h == 0 { return None; }

    let ed = app.active_ed();
    let gw = get_gutter_width(app);
    let text_start_x = view.x + gw;

    let rel_y = if my < view.y { 0 }
        else if my >= view.y + view.h { (view.h - 1) as usize }
        else { (my - view.y) as usize };

    let target_row = (ed.scroll_y + rel_y).min(ed.lines.len().saturating_sub(1));

    let mut target_col = 0;
    if mx >= text_start_x {
        let rel_x = (mx - text_start_x) as usize;
        target_col = ed.scroll_x + rel_x;
        let max_col = ed.line_char_len(target_row);
        if target_col > max_col { target_col = max_col; }
    }
    Some((target_row, target_col))
}








fn handle_settings(app: &mut App, key: KeyEvent, ctrl: bool) {
    match app.settings_mode {
        crate::settings::SettingsMode::List => handle_settings_list(app, key),
        crate::settings::SettingsMode::ThemeEdit => handle_theme_edit(app, key, ctrl),
    }
}

fn handle_settings_list(app: &mut App, key: KeyEvent) {
    // inline 编辑优先
    if app.settings_edit.is_some() {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let mut submit: Option<(crate::settings::SettingsItem, String)> = None;
        let mut cancel = false;
        {
            let edit = app.settings_edit.as_mut().unwrap();
            match key.code {
                KeyCode::Enter => submit = Some((edit.item, edit.buffer.clone())),
                KeyCode::Esc => cancel = true,
                KeyCode::Backspace => {
                    if edit.cursor > 0 {
                        let mut chars: Vec<char> = edit.buffer.chars().collect();
                        chars.remove(edit.cursor - 1);
                        edit.buffer = chars.into_iter().collect();
                        edit.cursor -= 1;
                    }
                }
                KeyCode::Delete => {
                    let mut chars: Vec<char> = edit.buffer.chars().collect();
                    if edit.cursor < chars.len() {
                        chars.remove(edit.cursor);
                        edit.buffer = chars.into_iter().collect();
                    }
                }
                KeyCode::Left => { if edit.cursor > 0 { edit.cursor -= 1; } }
                KeyCode::Right => {
                    let len = edit.buffer.chars().count();
                    if edit.cursor < len { edit.cursor += 1; }
                }
                KeyCode::Home => edit.cursor = 0,
                KeyCode::End => edit.cursor = edit.buffer.chars().count(),
                KeyCode::Char(c) if !ctrl && !c.is_control() => {
                    let mut chars: Vec<char> = edit.buffer.chars().collect();
                    chars.insert(edit.cursor, c);
                    edit.buffer = chars.into_iter().collect();
                    edit.cursor += 1;
                }
                _ => {}
            }
        }
        if let Some((item, raw)) = submit {
            match app.settings.try_set(item, &raw) {
                Ok(()) => {
                    if item == crate::settings::SettingsItem::Language
                        && app.settings.language == 1
                        && !app.caps.wide_chars
                    {
                        app.settings.language = 0;
                        app.settings_edit = None;
                        app.show_toast(crate::i18n::MSG_ERR_NO_UNICODE);
                    } else {
                        app.settings_edit = None;
                        app.settings.save();
                        crate::i18n::set_lang(app.settings.language);
                        if item == crate::settings::SettingsItem::Theme {
                            app.theme = crate::theme::RuntimeTheme::load(&app.caps);
                            app.redraw_all = true;
                        }
                        app.show_toast(
                            crate::i18n::MSG_TOAST_SETTING_APPLIED
                                .replace("{}", item.label().as_ref())
                                .replace("{}", raw.trim()),
                        );
                    }
                }
                Err(msg) => {
                    app.show_toast(crate::i18n::MSG_TOAST_INVALID_VALUE.replace("{}", &msg));
                }
            }
        } else if cancel {
            app.settings_edit = None;
        }
        return;
    }

    // 导航模式
    let items = crate::settings::SETTINGS_ITEMS;
    match key.code {
        KeyCode::Esc => { app.focus_bottom = false; return; }
        KeyCode::Up => {
            if app.settings_focus > 0 {
                app.settings_focus -= 1;
                ensure_settings_focus_visible(app);
            }
        }
        KeyCode::Down => {
            if app.settings_focus + 1 < items.len() {
                app.settings_focus += 1;
                ensure_settings_focus_visible(app);
            }
        }
        KeyCode::Enter => {
            if let Some(item) = items.get(app.settings_focus) {
                if item.is_command() {
                    enter_theme_edit(app);
                } else if item.bool_value(&app.settings).is_some() {
                    // bool 项：Enter 直接 toggle，不进编辑
                    item.step(&mut app.settings, true);
                    app.settings.save();
                } else {
                    let initial = item.initial_edit(&app.settings);
                    let cursor = initial.chars().count();
                    app.settings_edit = Some(crate::settings::SettingsEdit {
                        item: *item,
                        buffer: initial,
                        cursor,
                    });
                }
            }
        }
        KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') => {
            let forward = matches!(key.code, KeyCode::Right | KeyCode::Char(' '));
            if let Some(item) = items.get(app.settings_focus) {
                if item.is_command() { return; }
                if *item == crate::settings::SettingsItem::Language {
                    if !app.caps.wide_chars {
                        app.show_toast(crate::i18n::MSG_ERR_NO_UNICODE);
                        return;
                    }
                    item.step(&mut app.settings, forward);
                    app.settings.save();
                    crate::i18n::set_lang(app.settings.language);
                    return;
                }
                item.step(&mut app.settings, forward);
                app.settings.save();
                if *item == crate::settings::SettingsItem::Theme {
                    app.theme = crate::theme::RuntimeTheme::load(&app.caps);
                    app.redraw_all = true;
                }
            }
        }
        _ => {}
    }
}

fn handle_theme_edit(app: &mut App, key: KeyEvent, ctrl: bool) {
    if ctrl && matches!(key.code, KeyCode::Char('s')) {
        save_settings_theme(app);
        return;
    }
    if key.code == KeyCode::Esc {
        app.settings_mode = crate::settings::SettingsMode::List;
        ensure_settings_focus_visible(app);
        return;
    }
    let Some(editor) = app.settings_editor.as_mut() else { return; };
    match key.code {
        KeyCode::Char(c) => { editor.insert_char(c, false); editor.completion.close(); }
        KeyCode::Enter => { editor.insert_newline(false, 4); editor.completion.close(); }
        KeyCode::Backspace => { editor.backspace(); editor.completion.close(); }
        KeyCode::Tab => editor.indent(4),
        KeyCode::BackTab => editor.unindent(4),
        KeyCode::Left => editor.move_left(),
        KeyCode::Right => editor.move_right(),
        KeyCode::Up => editor.move_up(),
        KeyCode::Down => editor.move_down(),
        KeyCode::Home => editor.move_home(),
        KeyCode::End => editor.move_end(),
        _ => {}
    }
    let content_h = app.bottom_h.saturating_sub(1) as usize;
    if content_h > 0 {
        editor.ensure_cursor_visible(content_h, 80);
    }
}

fn save_settings_theme(app: &mut App) {
    let content = match &app.settings_editor {
        Some(ed) => ed.lines.join("\n"),
        None => return,
    };
    if let Err(e) = std::fs::write(crate::paths::theme_custom_txt(), &content) {
        app.show_toast(format!("Save failed: {}", e));
        return;
    }
    crate::theme::save_selection("custom");
    app.theme = crate::theme::RuntimeTheme::load(&app.caps);
    if let Some(editor) = app.settings_editor.as_mut() {
        editor.modified = false;
    }
    app.settings_mode = crate::settings::SettingsMode::List;
    ensure_settings_focus_visible(app);
    app.redraw_all = true;
    app.show_toast(crate::i18n::MSG_TOAST_SAVED);
}

fn enter_theme_edit(app: &mut App) {
    let current = crate::theme::load_selection();
    if current != "custom" {
        let src_path = crate::theme::theme_path(&current);
        if let Ok(content) = std::fs::read_to_string(&src_path) {
            let _ = std::fs::write(crate::paths::theme_custom_txt(), &content);
        }
        crate::theme::save_selection("custom");
        app.theme = crate::theme::RuntimeTheme::load(&app.caps);
        app.redraw_all = true;
    }
    let mut editor = Editor::new();
    let _ = editor.load(crate::paths::theme_custom_txt());
    app.settings_editor = Some(editor);
    app.settings_mode = crate::settings::SettingsMode::ThemeEdit;
}


fn ensure_settings_focus_visible(app: &mut App) {
    let view_h = app.bottom_h.saturating_sub(1) as usize;
    if view_h == 0 { return; }
    let mut row = 0usize;
    let mut last_cat: Option<crate::settings::SettingsCategory> = None;
    let mut cur_cat_row = 0usize;
    let mut focus_row = 0usize;
    let mut focus_cat_row = 0usize;
    for (i, item) in crate::settings::SETTINGS_ITEMS.iter().enumerate() {
        let cat = item.category();
        if last_cat != Some(cat) {
            cur_cat_row = row;
            row += 1;
            last_cat = Some(cat);
        }
        if i == app.settings_focus {
            focus_row = row;
            focus_cat_row = cur_cat_row;
            break;
        }
        row += 2;
    }
    let block_h = focus_row - focus_cat_row + 1;
    if block_h <= view_h {
        let min_scroll = focus_row.saturating_sub(view_h - 1);
        let max_scroll = focus_cat_row;
        if min_scroll <= max_scroll {
            if app.settings_scroll < min_scroll { app.settings_scroll = min_scroll; }
            else if app.settings_scroll > max_scroll { app.settings_scroll = max_scroll; }
        } else {
            app.settings_scroll = min_scroll;
        }
    } else {
        if focus_row < app.settings_scroll { app.settings_scroll = focus_row; }
        else if focus_row >= app.settings_scroll + view_h {
            app.settings_scroll = focus_row + 1 - view_h;
        }
    }
}


fn settings_visual_to_item(app: &App, visual_row: usize) -> Option<usize> {
    let view_h = app.bottom_h.saturating_sub(1) as usize;
    if view_h == 0 || visual_row >= view_h { return None; }

    let total_rows = settings_total_rows();
    let max_scroll = total_rows.saturating_sub(view_h);
    let scroll = app.settings_scroll.min(max_scroll);

    let logical_row = scroll + visual_row;
    let mut cur_row = 0usize;
    let mut last_cat: Option<crate::settings::SettingsCategory> = None;
    for (i, item) in crate::settings::SETTINGS_ITEMS.iter().enumerate() {
        let cat = item.category();
        if last_cat != Some(cat) {
            if cur_row == logical_row { return None; }
            cur_row += 1;
            last_cat = Some(cat);
        }
        if cur_row == logical_row || cur_row + 1 == logical_row { return Some(i); }
        cur_row += 2;
    }
    None
}


fn settings_total_rows() -> usize {
    let mut row = 0usize;
    let mut last_cat: Option<crate::settings::SettingsCategory> = None;
    for item in crate::settings::SETTINGS_ITEMS.iter() {
        let cat = item.category();
        if last_cat != Some(cat) { row += 1; last_cat = Some(cat); }
        row += 2;
    }
    row
}




fn handle_git_key(app: &mut App, key: KeyEvent, ctrl: bool, term_w: u16) {
    let _ = (ctrl, term_w);
    match app.git.mode {
        crate::git_store::GitPanelMode::List => {
            let count = app.git.accounts.len();
            match key.code {
                KeyCode::Esc => { app.focus_bottom = false; }
                KeyCode::Up => {
                    if app.git.selected > 0 { app.git.selected -= 1; }
                }
                KeyCode::Down => {
                    if app.git.selected + 1 < count { app.git.selected += 1; }
                }
                KeyCode::Enter => {
                    if count > 0 { app.git.start_wizard_edit(); }
                    else { app.git.start_wizard_new(); }
                }
                KeyCode::Char(' ') => {
                    if count > 0 {
                        app.git.activate_selected();
                        app.show_toast(crate::i18n::GIT_TOAST_ACTIVATED);
                    }
                }
                KeyCode::Char('d') => {
                    if count > 0 {
                        let name = app.git.accounts.get(app.git.selected).map(|a| a.name.clone()).unwrap_or_default();
                        app.confirm_dialog = Some(crate::app::ConfirmDialog {
                            message: crate::i18n::GIT_CONFIRM_DELETE.get().replace("{}", &name),
                            action: crate::app::ConfirmAction::GitDelete(app.git.selected),
                            focus: 1,
                        });
                    }
                }
                KeyCode::Char('n') => { app.git.start_wizard_new(); }
                KeyCode::Char('r') => { start_fetch_repos(app); }
                _ => {}
            }
        }
        crate::git_store::GitPanelMode::Wizard => {
            if app.git.wizard.is_some() {
                match key.code {
                    KeyCode::Esc => { app.git.wizard_cancel(); }
                    KeyCode::Enter => {
                        match app.git.wizard_advance() {
                            Ok(()) => {
                                if app.git.mode == crate::git_store::GitPanelMode::List {
                                    app.show_toast(crate::i18n::GIT_TOAST_SAVED);
                                }
                            }
                            Err(_) => app.show_toast(crate::i18n::GIT_TOAST_NEED_NAME),
                        }
                    }
                    KeyCode::Tab => { let _ = app.git.wizard_advance(); }
                    KeyCode::BackTab => { app.git.wizard_back(); }
                    KeyCode::Char(' ') if app.git.wizard.as_ref().map_or(false, |w| w.is_choice()) => {
                        app.git.wizard_toggle_choice();
                    }
                    KeyCode::Backspace => {
                        if let Some(w) = app.git.wizard.as_mut() {
                            if !w.is_choice() && w.cursor > 0 {
                                let mut chars: Vec<char> = w.buffer.chars().collect();
                                chars.remove(w.cursor - 1);
                                w.buffer = chars.into_iter().collect();
                                w.cursor -= 1;
                            }
                        }
                    }
                    KeyCode::Delete => {
                        if let Some(w) = app.git.wizard.as_mut() {
                            if !w.is_choice() {
                                let mut chars: Vec<char> = w.buffer.chars().collect();
                                if w.cursor < chars.len() {
                                    chars.remove(w.cursor);
                                    w.buffer = chars.into_iter().collect();
                                }
                            }
                        }
                    }
                    KeyCode::Left => {
                        if let Some(w) = app.git.wizard.as_mut() {
                            if w.cursor > 0 { w.cursor -= 1; }
                        }
                    }
                    KeyCode::Right => {
                        if let Some(w) = app.git.wizard.as_mut() {
                            let len = w.buffer.chars().count();
                            if w.cursor < len { w.cursor += 1; }
                        }
                    }
                    KeyCode::Char(c) if !ctrl && !c.is_control() => {
                        if let Some(w) = app.git.wizard.as_mut() {
                            if !w.is_choice() {
                                let mut chars: Vec<char> = w.buffer.chars().collect();
                                chars.insert(w.cursor, c);
                                w.buffer = chars.into_iter().collect();
                                w.cursor += 1;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        crate::git_store::GitPanelMode::Repos => {
            let count = app.git.repos.len();
            match key.code {
                KeyCode::Esc => { app.git.mode = crate::git_store::GitPanelMode::List; }
                KeyCode::Up => {
                    if app.git.repo_selected > 0 { app.git.repo_selected -= 1; }
                }
                KeyCode::Down => {
                    if app.git.repo_selected + 1 < count { app.git.repo_selected += 1; }
                }
                KeyCode::Enter | KeyCode::Char('c') => {
                    if count > 0 { clone_selected_repo(app); }
                }
                KeyCode::Char('p') => { git_pull_push(app, false); }
                KeyCode::Char('u') => { git_pull_push(app, true); }
                _ => {}
            }
        }
    }
}



fn handle_git_mouse(app: &mut App, mx: u16, my: u16, bottom_boundary: u16) -> bool {
    app.focus_bottom = true;
    app.focus_sidebar = false;

    let btn_y = bottom_boundary + app.bottom_h - 1;
    match app.git.mode {
        crate::git_store::GitPanelMode::List => {
            if my == btn_y {
                if mx >= 2 && mx < 12 {
                    app.git.start_wizard_new();
                } else if mx >= 14 && mx < 24 {
                    app.git.start_wizard_edit();
                } else if mx >= 26 && mx < 36 {
                    if app.git.selected < app.git.accounts.len() {
                        let name = app.git.accounts.get(app.git.selected).map(|a| a.name.clone()).unwrap_or_default();
                        app.confirm_dialog = Some(crate::app::ConfirmDialog {
                            message: crate::i18n::GIT_CONFIRM_DELETE.get().replace("{}", &name),
                            action: crate::app::ConfirmAction::GitDelete(app.git.selected),
                            focus: 1,
                        });
                    }
                } else if mx >= 38 && mx < 48 {
                    app.git.activate_selected();
                    app.show_toast(crate::i18n::GIT_TOAST_ACTIVATED);
                } else if mx >= 33 && mx < 41 {
                    start_fetch_repos(app);
                }
            } else if my > bottom_boundary && my < btn_y {
                let visual_row = (my - bottom_boundary - 1) as usize;
                let idx = app.git.scroll + visual_row;
                if idx < app.git.accounts.len() {
                    app.git.selected = idx;
                }
            }
        }
        crate::git_store::GitPanelMode::Repos => {
            if my == btn_y {
                if mx >= 1 && mx < 10 { clone_selected_repo(app); }
                else if mx >= 11 && mx < 19 { git_pull_push(app, false); }
                else if mx >= 20 && mx < 28 { git_pull_push(app, true); }
                else if mx >= 29 && mx < 37 { app.git.mode = crate::git_store::GitPanelMode::List; }
            } else if my > bottom_boundary && my < btn_y {
                let visual = (my - bottom_boundary - 1) as usize;
                let idx = app.git.repo_scroll + visual;
                if idx < app.git.repos.len() { app.git.repo_selected = idx; }
            }
        }
        crate::git_store::GitPanelMode::Wizard => {
            if app.git.wizard.as_ref().map_or(false, |w| w.is_choice()) {
                let choice_y = bottom_boundary + 3 + 2;
                if my == choice_y {
                    let ssh_label = crate::i18n::GIT_AUTH_SSH.get();
                    let tok_label = crate::i18n::GIT_AUTH_TOKEN.get();
                    let ssh_end = 4 + crate::ui::width(ssh_label) as u16 + 2;
                    let tok_end = ssh_end + crate::ui::width(tok_label) as u16 + 2;
                    if mx >= 4 && mx < ssh_end {
                        if let Some(w) = app.git.wizard.as_mut() {
                            w.kind = crate::git_store::GitAuthKind::SshKey;
                        }
                    } else if mx >= ssh_end && mx < tok_end {
                        if let Some(w) = app.git.wizard.as_mut() {
                            w.kind = crate::git_store::GitAuthKind::Token;
                        }
                    }
                }
            }
            if my == btn_y {
                if mx >= 2 && mx < 12 {
                    app.git.wizard_back();
                } else if mx >= 14 && mx < 24 {
                    match app.git.wizard_advance() {
                        Ok(()) => {
                            if app.git.mode == crate::git_store::GitPanelMode::List {
                                app.show_toast(crate::i18n::GIT_TOAST_SAVED);
                            }
                        }
                        Err(_) => app.show_toast(crate::i18n::GIT_TOAST_NEED_NAME),
                    }
                } else if mx >= 26 && mx < 36 {
                    app.git.wizard_cancel();
                }
            }
        }
    }
    true
}

fn handle_sidebar_key(app: &mut App, key: KeyEvent, term_h: u16) {
    let bottom_h = if app.bottom_open { app.bottom_h } else { 0 };
    let mid_h = term_h.saturating_sub(1).saturating_sub(bottom_h);
    let view_h = mid_h.saturating_sub(1) as usize;

    match key.code {
        KeyCode::Esc => {
            app.focus_sidebar = false;
        }
        KeyCode::Up => {
            if app.tree.selected > 0 {
                app.tree.selected -= 1;
                app.tree.ensure_selected_visible(view_h);
            }
        }
        KeyCode::Down => {
            if app.tree.selected + 1 < app.tree.items.len() {
                app.tree.selected += 1;
                app.tree.ensure_selected_visible(view_h);
            }
        }
        KeyCode::Right => {
            if let Some(node) = app.tree.items.get(app.tree.selected) {
                if node.is_dir && !node.expanded {
                    app.tree.toggle_dir();
                }
            }
        }
        KeyCode::Left => {
            let snap = app.tree.items.get(app.tree.selected).map(|n| (n.is_dir, n.expanded));
            match snap {
                Some((true, true)) => { app.tree.toggle_dir(); }
                _ => {
                    let cur = app.tree.selected;
                    if cur > 0 {
                        let cur_depth = app.tree.items[cur].depth;
                        for i in (0..cur).rev() {
                            if app.tree.items[i].depth < cur_depth {
                                app.tree.selected = i;
                                app.tree.ensure_selected_visible(view_h);
                                break;
                            }
                        }
                    }
                }
            }
        }
        KeyCode::Enter => {
            if let Some(node) = app.tree.items.get(app.tree.selected).cloned() {
                if node.is_dir {
                    app.tree.toggle_dir();
                } else {
                    open_file_from_tree(app, node.path);
                }
            }
        }
        _ => {}
    }
}

fn open_file_from_tree(app: &mut App, path: std::path::PathBuf) {
    if let Some(idx) = app.tabs.iter().position(|t| t.path.as_ref() == Some(&path)) {
        app.active_tab = idx;
        app.tabs[idx].render_cache.borrow_mut().clear();
    } else {
        let mut ed = crate::editor::Editor::new();
        if ed.load(path).is_ok() {
            app.tabs.push(ed);
            app.active_tab = app.tabs.len() - 1;
        }
    }
}

fn start_fetch_repos(app: &mut App) {
    let Some(acc) = app.git.active_account().cloned() else {
        app.show_toast("No active Git account");
        return;
    };
    if acc.kind != crate::git_store::GitAuthKind::Token {
        app.show_toast("SSH Key mode cannot list remote repos; use Personal Token");
        return;
    }
    app.git.mode = crate::git_store::GitPanelMode::Repos;
    app.git.repos_loading = true;
    app.git.repos_error = None;
    app.git.repos.clear();
    app.focus_bottom = true;

    let tx = app.tx.clone();
    std::thread::spawn(move || {
        let res = fetch_repos_curl(&acc);
        let _ = tx.send(crate::app::AppEvent::GitReposLoaded(res));
    });
}

fn fetch_repos_curl(acc: &crate::git_store::GitAccount) -> Result<Vec<crate::git_store::RepoInfo>, String> {
    let host = acc.host.to_lowercase();
    let (api, auth_header) = if host.contains("github") {
        ("https://api.github.com/user/repos?per_page=100&sort=updated".to_string(),
         format!("Authorization: token {}", acc.secret))
    } else if host.contains("gitee") {
        (format!("https://gitee.com/api/v5/user/repos?access_token={}&per_page=100", acc.secret),
         String::new())
    } else if host.contains("gitlab") {
        ("https://gitlab.com/api/v4/projects?membership=true&per_page=100".to_string(),
         format!("PRIVATE-TOKEN: {}", acc.secret))
    } else {
        return Err(format!("Unsupported host for API listing: {}", acc.host));
    };

    let mut cmd = std::process::Command::new("curl");
    cmd.arg("-fsSL");
    if !auth_header.is_empty() {
        cmd.arg("-H").arg(&auth_header);
    }
    cmd.arg("-H").arg("User-Agent: tyed");
    cmd.arg(&api);

    let output = cmd.output().map_err(|e| format!("failed to run curl: {}", e))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("HTTP/curl error: {}", err));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let repos = parse_repos_json(&text);
    Ok(repos)
}

fn parse_repos_json(text: &str) -> Vec<crate::git_store::RepoInfo> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let start = i;
            let mut depth = 0;
            let mut in_str = false;
            let mut esc = false;
            let mut j = i;
            while j < bytes.len() {
                let c = bytes[j];
                if in_str {
                    if esc { esc = false; }
                    else if c == b'\\' { esc = true; }
                    else if c == b'"' { in_str = false; }
                } else {
                    if c == b'"' { in_str = true; }
                    else if c == b'{' { depth += 1; }
                    else if c == b'}' {
                        depth -= 1;
                        if depth == 0 { j += 1; break; }
                    }
                }
                j += 1;
            }
            let obj = &text[start..j.min(text.len())];
            if obj.contains("clone_url") || obj.contains("http_url_to_repo") || obj.contains("html_url") {
                let name = json_str(obj, "full_name")
                    .or_else(|| json_str(obj, "path_with_namespace"))
                    .or_else(|| json_str(obj, "name"))
                    .unwrap_or_default();
                let mut url = json_str(obj, "clone_url")
                    .or_else(|| json_str(obj, "http_url_to_repo"))
                    .or_else(|| json_str(obj, "html_url"))
                    .unwrap_or_default();
                if !url.is_empty() && !url.ends_with(".git") && url.starts_with("http") {
                    url.push_str(".git");
                }
                let private = obj.contains("\"private\":true")
                    || obj.contains("\"private\": true")
                    || obj.contains("\"visibility\":\"private\"")
                    || obj.contains("\"visibility\": \"private\"");
                if !name.is_empty() && !url.is_empty() {
                    out.push(crate::git_store::RepoInfo { name, url, private });
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn json_str(obj: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":", key);
    let idx = obj.find(&needle)?;
    let rest = obj[idx + needle.len()..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() { out.push(n); }
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn clone_selected_repo(app: &mut App) {
    let Some(repo) = app.git.repos.get(app.git.repo_selected).cloned() else { return; };
    let Some(acc) = app.git.active_account().cloned() else { return; };
    let dest = app.tree.root.join(&repo.name);
    if dest.exists() {
        app.show_toast(format!("Local folder already exists: {}", repo.name));
        return;
    }
    let url = if acc.kind == crate::git_store::GitAuthKind::Token {
        inject_token(&repo.url, &acc.username, &acc.secret)
    } else { repo.url.clone() };
    let mut cmd = std::process::Command::new("git");
    cmd.current_dir(&app.tree.root);
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.arg("clone").arg(&url).arg(&dest);
    match cmd.output() {
        Ok(o) if o.status.success() => {
            app.tree.rebuild();
            app.show_toast(format!("Cloned: {}", repo.name));
        }
        Ok(o) => {
            let e = String::from_utf8_lossy(&o.stderr);
            app.show_toast(format!("Clone failed: {}", e.lines().last().unwrap_or("error")));
        }
        Err(e) => app.show_toast(format!("Clone failed: {}", e)),
    }
}

fn git_pull_push(app: &mut App, push: bool) {
    let Some(repo) = app.git.repos.get(app.git.repo_selected).cloned() else { return; };
    let Some(acc) = app.git.active_account().cloned() else { return; };
    let dir = app.tree.root.join(&repo.name);
    let work_dir = if dir.exists() { dir } else { app.tree.root.clone() };
    let url = if acc.kind == crate::git_store::GitAuthKind::Token {
        inject_token(&repo.url, &acc.username, &acc.secret)
    } else { repo.url.clone() };
    let mut cmd = std::process::Command::new("git");
    cmd.current_dir(&work_dir);
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    if push {
        cmd.arg("push").arg(&url).arg("HEAD");
    } else {
        cmd.arg("pull").arg(&url);
    }
    match cmd.output() {
        Ok(o) if o.status.success() => app.show_toast(if push { "Pushed!" } else { "Pulled!" }),
        Ok(o) => app.show_toast(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("git error").to_string()),
        Err(e) => app.show_toast(format!("git error: {}", e)),
    }
    app.tree.rebuild();
}

fn inject_token(url: &str, user: &str, token: &str) -> String {
    if let Some(rest) = url.strip_prefix("https://") {
        let u = if user.is_empty() { "oauth2" } else { user };
        format!("https://{}:{}@{}", u, token, rest)
    } else { url.to_string() }
}


pub fn handle_mouse_with_registry(
    app: &mut App,
    ev: crate::mouse::AppMouseEvent,
    term_w: u16,
    term_h: u16,
    reg: &crate::mouse::MouseRegistry,
) -> bool {
    use crate::mouse::*;

    // Modal 优先：dialog / menu 打开时，registry 的按钮不生效
    if app.confirm_dialog.is_some() || app.input_dialog.is_some() || app.context_menu.is_some() {
        return false;
    }

    // 【新】拖动状态处理（Termux 兼容）
    // 老的 handle_mouse 只在 Drag(Left) 里处理拖动，但 Termux 触摸屏产生的是
    // Moved / Scroll 而不是 Drag。这里接收所有"移动类"事件（Drag / Move），
    // 直到 Up(Left) 才算拖动结束。
    if app.dragging_h || app.dragging_v {
        if ev.is_left_up() {
            app.dragging_h = false;
            app.dragging_v = false;
        } else if matches!(ev.action, AppMouseAction::Drag(_) | AppMouseAction::Move) {
            if app.dragging_h {
                let new_h = term_h.saturating_sub(ev.y).clamp(3, term_h.saturating_sub(2));
                if new_h != app.bottom_h {
                    app.bottom_h = new_h;
                    if let Some(pty) = &mut app.pty {
                        pty.resize(
                            new_h.saturating_sub(1),
                            term_w.saturating_sub(crate::app::ACTIVITY_BAR_W),
                        );
                    }
                }
            } else if app.dragging_v {
                let new_w = ev.x.clamp(15, term_w / 2);
                if new_w != app.sidebar_w {
                    app.sidebar_w = new_w;
                }
            }
        }
        return true;
    }

    // dragging_settings 让老的 handle_mouse 处理
    if app.dragging_settings {
        return false;
    }

    // 查表
    match reg.hit(ev.x, ev.y) {
        Hit::Button(action) => {
            // 【Termux 友好】Scroll 在 BottomDragHandle 上直接调高度
            // 不需要先 Down 再 Drag（Termux 触摸屏不容易产生 Drag 事件）
            if matches!(action, ButtonAction::BottomDragHandle) {
                if ev.is_scroll_up() {
                    let new_h = app.bottom_h.saturating_sub(2).max(3);
                    if new_h != app.bottom_h {
                        app.bottom_h = new_h;
                        if let Some(pty) = &mut app.pty {
                            pty.resize(
                                new_h.saturating_sub(1),
                                term_w.saturating_sub(crate::app::ACTIVITY_BAR_W),
                            );
                        }
                    }
                    return true;
                }
                if ev.is_scroll_down() {
                    let new_h = (app.bottom_h + 2).min(term_h.saturating_sub(2));
                    if new_h != app.bottom_h {
                        app.bottom_h = new_h;
                        if let Some(pty) = &mut app.pty {
                            pty.resize(
                                new_h.saturating_sub(1),
                                term_w.saturating_sub(crate::app::ACTIVITY_BAR_W),
                            );
                        }
                    }
                    return true;
                }
            }
            if ev.is_left_down() || ev.is_right_down() {
                return dispatch_button(app, action, ev, term_w, term_h);
            }
            false
        }
        Hit::Area(_) | Hit::None => false,
    }
}

fn dispatch_button(
    app: &mut App,
    action: crate::mouse::ButtonAction,
    ev: crate::mouse::AppMouseEvent,
    term_w: u16,
    term_h: u16,
) -> bool {
    use crate::mouse::ButtonAction as BA;
    let _ = (ev, term_h);
    match action {
        BA::ActivityTab(tab) => {
            app.activate_bottom_tab(tab, term_w);
            true
        }
        BA::TabSelect(idx) => {
            if idx < app.tabs.len() {
                app.active_tab = idx;
                app.tabs[idx].render_cache.borrow_mut().clear();
            }
            true
        }
        BA::TabClose(idx) => {
            app.request_close_tab(idx);
            true
        }
        BA::TopBarClose => {
            app.request_quit();
            true
        }
        BA::SidebarCollapse => {
            app.sidebar_open = false;
            app.focus_sidebar = false;
            true
        }
        BA::SidebarExpand => {
            app.sidebar_open = true;
            true
        }
        BA::SidebarRow(idx) => {
            if let Some(node) = app.tree.items.get(idx).cloned() {
                if node.is_dir {
                    app.tree.selected = idx;
                    app.tree.toggle_dir();
                } else {
                    let now = std::time::Instant::now();
                    let is_double = app.last_click_idx == Some(idx)
                        && app.last_click_time.map_or(false, |t| now.duration_since(t).as_millis() < 400);
                    if is_double {
                        if let Some(existing) = app.tabs.iter().position(|t| t.path.as_ref() == Some(&node.path)) {
                            app.active_tab = existing;
                            app.tabs[existing].render_cache.borrow_mut().clear();
                        } else {
                            let mut ed = Editor::new();
                            if ed.load(node.path).is_ok() {
                                app.tabs.push(ed);
                                app.active_tab = app.tabs.len() - 1;
                            }
                        }
                        app.last_click_idx = None;
                    } else {
                        app.tree.selected = idx;
                        let bottom_h = if app.bottom_open { app.bottom_h } else { 0 };
                        let mid_h = term_h.saturating_sub(1).saturating_sub(bottom_h);
                        app.tree.ensure_selected_visible(mid_h.saturating_sub(2) as usize);
                        app.last_click_time = Some(now);
                        app.last_click_idx = Some(idx);
                    }
                }
            }
            true
        }
        BA::BottomDragHandle => {
            app.dragging_h = true;
            app.focus_bottom = true;
            app.focus_sidebar = false;
            true
        }
        BA::BottomClose => {
            app.bottom_open = false;
            app.focus_bottom = false;
            true
        }
        // 未实现分发的按钮（Settings / Git / 其他）→ 走老的 handle_mouse
        _ => false,
    }
}
