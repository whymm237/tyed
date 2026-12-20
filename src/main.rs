mod app;
mod editor;
mod file_tree;
mod env;
mod geometry;
mod highlight;
mod input;
mod pty_panel;
mod ui;

use app::{App, AppEvent};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
    execute, queue,
    terminal::{
        self, disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use std::io::{self, stdout, Write};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::thread;

#[derive(PartialEq, Clone, Copy)]
enum DirtyTarget {
    All,
    EditorOnly,
    BottomOnly,
    None,
}

struct RawTerminal;
impl RawTerminal {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        execute!(stdout(), EnterAlternateScreen, EnableMouseCapture, Hide)?;
        Ok(RawTerminal)
    }
}
impl Drop for RawTerminal {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture, Show);
    }
}

fn main() -> io::Result<()> {
    // 【新增】：panic hook —— 保证 panic 时先恢复终端再打印消息
    // 否则 alt screen 会把 panic 信息盖住，看起来就是"闪退"看不到原因
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture, Show);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true).append(true)
            .open("/tmp/tyed-panic.log")
        {
            let _ = writeln!(f, "PANIC: {}", info);
            let _ = writeln!(f, "{}", std::backtrace::Backtrace::force_capture());
        }
        default_hook(info);
    }));

    let _guard = RawTerminal::enter()?;
    let mut out = stdout();

    let (tx, rx) = channel();

    let tx_input = tx.clone();
    thread::spawn(move || loop {
        if let Ok(ev) = event::read() {
            if tx_input.send(AppEvent::Input(ev)).is_err() { break; }
        }
    });

    let arg_path = std::env::args().nth(1).map(PathBuf::from);
    let mut app = App::new(tx, arg_path);

    let mut dirty = DirtyTarget::All;
    let mut last_has_dialog = false;
    let mut last_has_toast = false;
    let mut last_has_confirm = false;
    let mut last_has_context = false;

    loop {
        let (tw, th) = terminal::size()?;

        let has_dialog = app.input_dialog.is_some();
        if has_dialog != last_has_dialog {
            last_has_dialog = has_dialog;
            if !app.tabs.is_empty() {
                app.active_ed().render_cache.borrow_mut().clear();
            }
            ui::invalidate_all();
            dirty = DirtyTarget::All;
        }

        let has_toast = app.toast.is_some();
        if has_toast != last_has_toast {
            last_has_toast = has_toast;
            if !app.tabs.is_empty() {
                app.active_ed().render_cache.borrow_mut().clear();
            }
            ui::invalidate_all();
            dirty = DirtyTarget::All;
        }

        let has_confirm = app.confirm_dialog.is_some();
        if has_confirm != last_has_confirm {
            last_has_confirm = has_confirm;
            if !app.tabs.is_empty() {
                app.active_ed().render_cache.borrow_mut().clear();
            }
            ui::invalidate_all();
            dirty = DirtyTarget::All;
        }

        let has_context = app.context_menu.is_some();
        if has_context != last_has_context {
            last_has_context = has_context;
            if !app.tabs.is_empty() {
                app.active_ed().render_cache.borrow_mut().clear();
            }
            ui::invalidate_all();
            dirty = DirtyTarget::All;
        }

        if let Some(pty) = &mut app.pty {
            if pty.poll_output() {
                if dirty != DirtyTarget::All {
                    dirty = DirtyTarget::BottomOnly;
                }
            }
        }

        if dirty != DirtyTarget::None {
            queue!(out, Hide)?;

            if dirty == DirtyTarget::All {
                ui::draw_static(&mut out, &app, (tw, th))?;
                ui::draw_editor(&mut out, &app, tw, th)?;
                ui::draw_bottom_and_overlays(&mut out, &app, tw, th)?;
            } else if dirty == DirtyTarget::EditorOnly {
                ui::draw_editor(&mut out, &app, tw, th)?;
            } else if dirty == DirtyTarget::BottomOnly {
                ui::draw_bottom_and_overlays(&mut out, &app, tw, th)?;
            }

            let hide_cursor = if app.confirm_dialog.is_some() || app.context_menu.is_some() {
                true
            } else if app.input_dialog.is_some() {
                false
            } else if app.focus_bottom && app.bottom_open && app.bottom_active_tab == crate::app::BottomTab::Terminal {
                false
            } else if app.tabs.is_empty() {
                true
            } else {
                app.active_ed().completion.active
            };

            if hide_cursor {
                queue!(out, Hide)?;
            } else if let Some((cx, cy)) = geometry::calc_cursor_pos(&app, tw, th) {
                queue!(out, MoveTo(cx, cy), Show)?;
            } else {
                queue!(out, Hide)?;
            }

            out.flush()?;
            dirty = DirtyTarget::None;
        }

        match rx.recv_timeout(std::time::Duration::from_millis(16)) {
            Ok(AppEvent::Input(Event::Key(key))) if key.kind == KeyEventKind::Press => {
                let prev_bottom = app.bottom_open;
                let prev_sidebar = app.sidebar_open;

                input::handle_key(&mut app, key, tw, th);

                if app.bottom_open != prev_bottom || app.sidebar_open != prev_sidebar {
                    dirty = DirtyTarget::All;
                } else if app.focus_bottom && app.bottom_open && app.bottom_active_tab == crate::app::BottomTab::Terminal {
                    dirty = DirtyTarget::BottomOnly;
                } else {
                    dirty = DirtyTarget::EditorOnly;
                }

                if app.input_dialog.is_some() || app.confirm_dialog.is_some() || app.context_menu.is_some() {
                    dirty = DirtyTarget::All;
                }
            }
            Ok(AppEvent::Input(Event::Mouse(mouse))) => {
                if input::handle_mouse(&mut app, mouse, tw, th) {
                    dirty = DirtyTarget::All;
                }
            }
            Ok(AppEvent::Input(Event::Resize(_, _))) => {
                execute!(out, Clear(ClearType::All))?;
                if let Some(pty) = &mut app.pty {
                    pty.resize(app.bottom_h.saturating_sub(1), tw);
                }
                ui::invalidate_all();
                dirty = DirtyTarget::All;
            }
            Ok(AppEvent::ToastExpire(id)) => {
                if let Some(t) = &app.toast {
                    if t.id == id {
                        app.toast = None;
                        dirty = DirtyTarget::All;
                    }
                }
            }
            _ => {}
        }
        if app.should_quit {
            break;
        }
    }
    Ok(())
}
