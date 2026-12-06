use crate::app::{App, BottomTab, ConfirmAction, ContextMenu, InputDialog};
use crate::editor::Editor;
use crate::geometry::{calc_editor_view, get_gutter_width};
use crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use std::time::Instant;

pub fn handle_key(app: &mut App, key: KeyEvent, term_w: u16, term_h: u16) {
    app.toast = None;

    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    if ctrl && key.code == KeyCode::Char('b') {
        app.sidebar_open = !app.sidebar_open;
        return;
    }

    if let Some(menu) = app.context_menu.as_mut() {
        match key.code {
            KeyCode::Up | KeyCode::Down | KeyCode::Tab => {
                menu.focus = if menu.focus == 0 { 1 } else { 0 };
            }
            KeyCode::Enter => {
                let menu = app.context_menu.take().unwrap();
                let title = if menu.focus == 0 { "Create New File" } else { "Create New Folder" };
                app.input_dialog = Some(InputDialog {
                    title: title.to_string(),
                    input: String::new(),
                    is_dir: menu.focus == 1,
                    base_dir: menu.base_dir,
                });
            }
            KeyCode::Esc => { app.context_menu = None; }
            _ => { app.context_menu = None; }
        }
        return;
    }

    if app.input_dialog.is_some() {
        match key.code {
            KeyCode::Enter => { app.execute_create(); }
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
        return;
    }

    if app.confirm_dialog.is_some() {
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
                        ConfirmAction::Quit => app.should_quit = true,
                    }
                }
            }
            KeyCode::Esc => { app.confirm_dialog = None; }
            _ => {}
        }
        return;
    }

    if ctrl {
        match key.code {
            KeyCode::Char('q') => app.request_quit(),
            KeyCode::Char('c') => {
                if !app.tabs.is_empty() {
                    if let Some(copied) = app.active_ed().copy_selection() {
                        app.clipboard = copied;
                        app.show_toast("Copied to clipboard");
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
                    app.bottom_active_tab = BottomTab::Terminal; 
                    if app.pty.is_none() {
                        app.pty = Some(crate::pty_panel::PtyPanel::new(app.bottom_h.saturating_sub(1), term_w));
                    }
                    app.focus_bottom = true;
                } else {
                    app.focus_bottom = false;
                }
            }
            KeyCode::Char('s') => {
                if !app.tabs.is_empty() {
                    match app.active_ed_mut().save() {
                        Ok(()) => app.show_toast("Saved! ✅"),
                        Err(e) => app.show_toast(format!("Save failed: {}", e)),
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
                return;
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
                return;
            }
            _ => {}
        }
        return;
    }

    if app.bottom_open && app.bottom_active_tab == BottomTab::Terminal && app.focus_bottom {
        if let Some(pty) = &mut app.pty {
            if key.code == KeyCode::Esc {
                app.focus_bottom = false;
                return;
            }
            pty.write_input(key);
            return;
        }
    }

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

    let view = calc_editor_view(app, term_w, term_h);
    let view_h = view.h as usize;
    let view_w = view.w.saturating_sub(get_gutter_width(app)) as usize;
    let ed = app.active_ed_mut();

    match key.code {
        KeyCode::Tab => { ed.indent(); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::BackTab => { ed.unindent(); ed.ensure_cursor_visible(view_h, view_w); }
        KeyCode::Char(c) => { 
            ed.selection_anchor = None; // Force clear before typing
            ed.insert_char(c); 
            ed.ensure_cursor_visible(view_h, view_w); 
        }
        KeyCode::Enter => { 
            ed.selection_anchor = None; // Force clear before new line
            ed.insert_newline(); 
            ed.ensure_cursor_visible(view_h, view_w); 
        }
        KeyCode::Backspace => { 
            ed.backspace(); 
            ed.ensure_cursor_visible(view_h, view_w); 
        }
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
    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) || matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
        app.toast = None;
    }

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
                        ConfirmAction::Quit => app.should_quit = true,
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
    let sb = if app.sidebar_open { app.sidebar_w } else { 2 };
    let bottom_boundary = term_h.saturating_sub(if app.bottom_open { app.bottom_h } else { 0 });
    let view = calc_editor_view(app, term_w, term_h);
    let gw = get_gutter_width(app);

    let mut changed = false;

    match mouse.kind {
        MouseEventKind::Down(MouseButton::Right) => {
            if app.sidebar_open && mx < app.sidebar_w && my >= 2 && my < bottom_boundary {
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
                        is_dir: node.is_dir,
                        focus: 0,
                    });
                }
            }
            return true;
        }
        MouseEventKind::Down(MouseButton::Left) => {
            if !app.sidebar_open && mx <= 2 && my > 0 && my < bottom_boundary {
                app.sidebar_open = true;
                return true;
            }

            if let Some(menu) = app.context_menu.as_ref() {
                let menu_w = 18;
                let menu_h = 4;
                let mut x = menu.x;
                let mut y = menu.y;
                if x + menu_w > term_w { x = term_w.saturating_sub(menu_w); }
                if y + menu_h > term_h { y = term_h.saturating_sub(menu_h); }
                
                if mx >= x && mx < x + menu_w && my >= y + 1 && my < y + 3 {
                    let focus = if my == y + 1 { 0 } else { 1 };
                    let menu_data = app.context_menu.take().unwrap();
                    let title = if focus == 0 { "Create New File" } else { "Create New Folder" };
                    app.input_dialog = Some(InputDialog {
                        title: title.to_string(),
                        input: String::new(),
                        is_dir: focus == 1,
                        base_dir: menu_data.base_dir,
                    });
                    return true;
                } else {
                    app.context_menu = None;
                    return true;
                }
            }

            app.drag_start_time = None;

            if app.bottom_open && my == bottom_boundary && mx >= term_w.saturating_sub(6) {
                app.dragging_h = true;
                return true;
            }

            if app.sidebar_open && mx >= app.sidebar_w.saturating_sub(1) && mx <= app.sidebar_w + 1 && my > 0 && my < bottom_boundary {
                app.dragging_v = true;
                return true;
            }

            if app.bottom_open && my >= bottom_boundary {
                app.focus_bottom = true;
                if my == bottom_boundary {
                    let x = mouse.column;
                    if x < 12 { 
                        app.bottom_active_tab = BottomTab::Terminal; 
                        if app.pty.is_none() {
                            app.pty = Some(crate::pty_panel::PtyPanel::new(app.bottom_h.saturating_sub(1), term_w));
                        }
                    }
                    else if x >= 12 && x < 24 { app.bottom_active_tab = BottomTab::Problems; }
                    else if x >= 24 && x < 36 { app.bottom_active_tab = BottomTab::Output; }
                }
                return true;
            } else {
                app.focus_bottom = false;
            }

            if my == 0 && mx >= term_w.saturating_sub(3) && mx < term_w {
                app.request_quit();
                return true;
            }
            
            if app.sidebar_open && my == 1 && mx >= 1 && mx <= 3 {
                app.sidebar_open = false;
                return true;
            }
            
            if my == 1 && mx >= sb {
                let mut x = sb;
                for (i, tab) in app.tabs.iter().enumerate() {
                    let name = tab.path.as_ref()
                        .and_then(|p| p.file_name()).and_then(|s| s.to_str())
                        .unwrap_or("Untitled");
                    let mod_char = if tab.modified { "*" } else { " " };
                    let close_char = if i == app.active_tab { "×" } else { " " };
                    let disp = format!(" {} {} {} ", name, mod_char, close_char);
                    let w = disp.chars().count() as u16;
                    if mx >= x && mx < x + w {
                        if i == app.active_tab && mx == x + w - 2 {
                            app.request_close_tab(i);
                        } else {
                            app.active_tab = i;
                            app.tabs[i].render_cache.borrow_mut().clear();
                            app.tabs[i].selection_anchor = None;
                        }
                        return true;
                    }
                    x += w;
                }
                return false;
            }
            
            if app.sidebar_open && mx < app.sidebar_w && my >= 2 && my < bottom_boundary {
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
                                app.tabs[idx].selection_anchor = None;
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
            if app.dragging_v {
                let new_w = mx.clamp(15, term_w / 2);
                if new_w != app.sidebar_w { app.sidebar_w = new_w; changed = true; }
            } else if app.dragging_h {
                let new_h = term_h.saturating_sub(my).clamp(3, term_h / 2);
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
            let was_dragging = app.dragging_v || app.dragging_h;
            app.dragging_v = false;
            app.dragging_h = false;
            app.drag_start_time = None;
            if was_dragging { changed = true; }
        }
        MouseEventKind::ScrollUp => {
            if app.sidebar_open && mx < app.sidebar_w && my >= 2 && my < bottom_boundary {
                app.tree.scroll_up(3);
                changed = true;
            } else if app.bottom_open && my >= bottom_boundary {
                if let Some(pty) = &mut app.pty {
                    pty.send_mouse_scroll(true);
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
            if app.sidebar_open && mx < app.sidebar_w && my >= 2 && my < bottom_boundary {
                let view_h = bottom_boundary.saturating_sub(2) as usize;
                app.tree.scroll_down(3, view_h);
                changed = true;
            } else if app.bottom_open && my >= bottom_boundary {
                if let Some(pty) = &mut app.pty {
                    pty.send_mouse_scroll(false);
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
