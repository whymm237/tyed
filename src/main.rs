mod app;
mod display;
mod paths;
mod editor;
mod file_tree;
mod env;
mod geometry;
mod highlight;
mod i18n;
mod mouse;
mod input;
mod pty_panel;
mod settings;
mod git_store;
mod terminal_caps;
mod theme;
mod theme_io;
mod ui;

use app::{App, AppEvent};
use crossterm::{
    cursor::{Hide, Show},
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
    execute,
    terminal::{
        self, disable_raw_mode, enable_raw_mode, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use std::io::{self, stdout};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::thread;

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
        let mut out = stdout();
        let _ = theme::reset_cursor_osc(&mut out);
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture, Show);
    }
}

fn main() -> io::Result<()> {

    // 【新增】嵌套检测：如果在 tyed 的 Console PTY 里启动 tyed → 拒绝 + 整活
    // （pty_panel.rs 会给 shell 的 TYED_DEPTH 加 1，所以外层 tyed 正常启动时
    //  这个环境变量不存在；只有在内层 shell 里运行时才会被设置）
    if let Ok(depth_str) = std::env::var("TYED_DEPTH") {
        if std::env::var("TYED_FORCE_NEST").is_err() {
            let depth: u32 = depth_str.parse().unwrap_or(1);
            print_nesting_ban(depth);
            return Ok(());
        }
    }
    // panic hook：先恢复终端再打印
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
    theme::emit_cursor_osc(&app.theme, &mut out)?;

    let (tw0, th0) = terminal::size()?;
    let mut display = display::Display::new(tw0, th0);
    let mut registry = mouse::MouseRegistry::new();

    loop {
        let (tw, th) = terminal::size()?;
        if display.curr.w != tw || display.curr.h != th {
            display.resize(tw, th);
        }

        // 【fix】：同步 PTY 尺寸（让内层应用收到 SIGWINCH）
        // bottom 打开时 pty 尺寸跟随 (bottom_h - 1, tw)；
        // bottom 关闭时不动 pty（内层看不到变化，不该收到 SIGWINCH）。
        if app.bottom_open {
            let desired_rows = app.bottom_h.saturating_sub(1).max(1);
            // Console 只显示在 activity bar 右侧，PTY 宽度也相应减小
            let desired_cols = tw.saturating_sub(crate::app::ACTIVITY_BAR_W);
            if let Some(pty) = &mut app.pty {
                if pty.rows != desired_rows || pty.cols != desired_cols {
                    pty.resize(desired_rows, desired_cols);
                }
            }
        }

        if let Some(pty) = &mut app.pty {
            pty.poll_output();
        }

        // 渲染一整帧到 canvas（不中途 flush）
        // 每帧重建 registry：各 render 函数边画边注册按钮坐标
        registry.clear();
        {
            let mut w = display.writer();
            w.clear();
            ui::render_frame(&mut w, &app, tw, th, &mut registry);
        }
        // 一次 flush = 一次 write_all（内部做 cell diff）
        display.flush(&mut out)?;

        // 等事件
        match rx.recv_timeout(std::time::Duration::from_millis(16)) {
            Ok(AppEvent::Input(Event::Key(key))) if key.kind == KeyEventKind::Press => {
                let prev_lang = i18n::get_lang();
                input::handle_key(&mut app, key, tw, th);
                if i18n::get_lang() != prev_lang {
                    for tab in &app.tabs {
                        tab.render_cache.borrow_mut().clear();
                    }
                }
            }
            Ok(AppEvent::Input(Event::Mouse(mouse))) => {
                let ev = mouse::AppMouseEvent::from_crossterm(mouse);
                if !input::handle_mouse_with_registry(&mut app, ev, tw, th, &registry) {
                    input::handle_mouse(&mut app, mouse, tw, th);
                }
            }
            Ok(AppEvent::Input(Event::Resize(_, _))) => { /* 下一帧自动适配 */ }
            Ok(AppEvent::ToastExpire(id)) => {
                if let Some(t) = &app.toast {
                    if t.id == id { app.toast = None; }
                }
            }
            Ok(AppEvent::GitReposLoaded(res)) => {
                app.git.repos_loading = false;
                match res {
                    Ok(repos) => {
                        app.git.repos = repos;
                        app.git.repos_error = None;
                        app.git.repo_selected = 0;
                        app.git.repo_scroll = 0;
                    }
                    Err(e) => { app.git.repos_error = Some(e); }
                }
            }
            _ => {}
        }
        if app.should_quit { break; }
    }
    Ok(())
}


fn print_nesting_ban(depth: u32) {
    let quips: &[&str] = &[
        "检测到俄罗斯套娃攻击，防御机制已启动。",
        "tyed 不接受自恋，请勿自我指涉。",
        "宇宙厌恶无穷递归，tyed 也是。",
        "此界面禁止 tyed 入内，违者罚款 50 比特。",
        "别套了，我的递归警告灯已经亮了。",
        "先生，这里已经有一个 tyed 了。",
        "无限递归：这不安全，也不优雅。",
        "tyed 已拒绝运行：请先离开 tyed。",
        "航天器不能自己发射自己。",
        "冷静一点，你的编辑器已经在里面了。",
        "别内卷了，外面还有一大片没有 tyed 的旷野。",
        "有人在 meta 层面上踩了自己的脚。",
    ];
    let idx = (depth as usize * 7 + std::process::id() as usize) % quips.len();
    println!();
    println!("  ⚠ 检测到嵌套启动（递归深度 {}）— 已中止", depth);
    println!("  {}", quips[idx]);
    println!();
    println!("  · 调试需要强制嵌套: TYED_FORCE_NEST=1 cargo run");
    println!("  · 想回外层: 在 Console 焦点里按 Alt+Esc，再 Ctrl+Q 关闭外层");
    println!();
}
