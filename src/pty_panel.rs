use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver};
use std::thread;

pub struct PtyPanel {
    pub parser: vt100::Parser,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    rx: Receiver<Vec<u8>>,
    pub rows: u16,
    pub cols: u16,
    pub closed: bool,
    pub scroll_offset: usize,
}

impl PtyPanel {
    pub fn new(rows: u16, cols: u16) -> Self {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("Failed to open PTY");

        let shell = std::env::var("SHELL").unwrap_or_else(|_| "bash".to_string());
        let mut cmd = CommandBuilder::new(shell);
        cmd.env("TERM", "xterm-256color");
        // 【新增】嵌套检测：给这个 shell 的 TYED_DEPTH 加 1
        // （外层 tyed 启动时没有 TYED_DEPTH，spawn 的 shell 得到 1；
        //  如果用户在这个 shell 里再跑 tyed，就会检测到 TYED_DEPTH=1 → 拒绝）
        let parent_depth: u32 = std::env::var("TYED_DEPTH")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        cmd.env("TYED_DEPTH", format!("{}", parent_depth + 1));

        let _child = pair.slave.spawn_command(cmd).expect("Failed to spawn shell");
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().expect("Failed to clone reader");
        let writer = pair.master.take_writer().expect("Failed to take writer");
        let master = pair.master;

        let (tx, rx) = channel();

        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => { let _ = tx.send(Vec::new()); break; }
                    Ok(n) => { if tx.send(buf[..n].to_vec()).is_err() { break; } }
                    Err(_) => { let _ = tx.send(Vec::new()); break; }
                }
            }
        });

        Self {
            parser: vt100::Parser::new(rows.max(1), cols.max(1), 1000),
            writer,
            master,
            rx,
            rows,
            cols,
            closed: false,
            scroll_offset: 0,
        }
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        if self.rows != rows || self.cols != cols {
            let saved_offset = self.scroll_offset;
            // 【fix】：resize 前先把 scrollback 重置为 0，避免 set_size 内部或
            // 后续 cell 访问因为 scrollback_offset 超过新网格行数而下溢 panic
            if self.scroll_offset > 0 {
                self.parser.screen_mut().set_scrollback(0);
            }
            self.rows = rows;
            self.cols = cols;
            self.parser.screen_mut().set_size(rows.max(1), cols.max(1));
            let _ = self.master.resize(PtySize {
                rows: rows.max(1), cols: cols.max(1), pixel_width: 0, pixel_height: 0,
            });
            // 恢复 scrollback（如果新尺寸下能安全恢复）
            if saved_offset > 0 {
                if self.try_set_scrollback(saved_offset) {
                    self.scroll_offset = self.parser.screen().scrollback();
                } else {
                    self.scroll_offset = 0;
                }
            }
        }
    }

    pub fn poll_output(&mut self) -> bool {
        let mut received = false;
        while let Ok(data) = self.rx.try_recv() {
            received = true;
            if data.is_empty() { self.closed = true; break; }
            self.parser.process(&data);
        }
        if received && self.scroll_offset > 0 {
            if !self.probe_visible() {
                self.scroll_offset = 0;
                self.parser.screen_mut().set_scrollback(0);
                } else {
                self.scroll_offset = self.parser.screen().scrollback();
            }
        }
        received
    }

    pub fn write_input(&mut self, event: KeyEvent) {
        if self.closed { return; }
        if self.scroll_offset > 0 {
            self.scroll_offset = 0;
            self.parser.screen_mut().set_scrollback(0);
        }
        let mut buf = Vec::new();
        match event.code {
            KeyCode::Char(c) => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    let c = c.to_ascii_lowercase();
                    if c >= 'a' && c <= 'z' { buf.push((c as u8) - b'a' + 1); }
                    else if c == '[' { buf.push(0x1b); }
                    else if c == ']' { buf.push(0x1d); }
                } else {
                    let mut bytes = [0; 4];
                    buf.extend_from_slice(c.encode_utf8(&mut bytes).as_bytes());
                }
            }
            KeyCode::Enter => buf.push(b'\r'),
            KeyCode::Backspace => buf.push(0x7f),
            KeyCode::Tab => buf.push(b'\t'),
            KeyCode::Esc => buf.push(0x1b),
            KeyCode::Up => buf.extend_from_slice(crate::i18n::CTL_UP.as_bytes()),
            KeyCode::Down => buf.extend_from_slice(crate::i18n::CTL_DOWN.as_bytes()),
            KeyCode::Right => buf.extend_from_slice(crate::i18n::CTL_RIGHT.as_bytes()),
            KeyCode::Left => buf.extend_from_slice(crate::i18n::CTL_LEFT.as_bytes()),
            KeyCode::Home => buf.extend_from_slice(crate::i18n::CTL_HOME.as_bytes()),
            KeyCode::End => buf.extend_from_slice(crate::i18n::CTL_END.as_bytes()),
            KeyCode::Delete => buf.extend_from_slice(crate::i18n::CTL_DELETE.as_bytes()),
            _ => {}
        }
        if !buf.is_empty() {
            let _ = self.writer.write_all(&buf);
            let _ = self.writer.flush();
        }
    }

    pub fn send_mouse_scroll(&mut self, up: bool) {
        if self.closed { return; }
        if self.parser.screen().mouse_protocol_mode() != vt100::MouseProtocolMode::None {
            let seq = if up { crate::i18n::CTL_MOUSE_UP.as_bytes() } else { crate::i18n::CTL_MOUSE_DOWN.as_bytes() };
            let _ = self.writer.write_all(seq);
            let _ = self.writer.flush();
        }
    }

    /// 转发鼠标事件给 PTY（内层应用启用鼠标追踪时用）。
    /// col/row 是 PTY 面板内坐标（0-based），会转成 1-based 发给内层。
    pub fn send_mouse_event(&mut self, kind: MouseEventKind, col: u16, row: u16) {
        if self.closed { return; }
        if self.parser.screen().mouse_protocol_mode() == vt100::MouseProtocolMode::None { return; }
        let (btn_code, is_release) = match kind {
            MouseEventKind::Down(MouseButton::Left) => (0u16, false),
            MouseEventKind::Down(MouseButton::Middle) => (1, false),
            MouseEventKind::Down(MouseButton::Right) => (2, false),
            MouseEventKind::Up(_) => (3, true),
            MouseEventKind::Drag(MouseButton::Left) => (32, false),
            MouseEventKind::Drag(MouseButton::Middle) => (33, false),
            MouseEventKind::Drag(MouseButton::Right) => (34, false),
            MouseEventKind::Moved => (35, false),
            MouseEventKind::ScrollUp => (64, false),
            MouseEventKind::ScrollDown => (65, false),
            MouseEventKind::ScrollLeft => (66, false),
            MouseEventKind::ScrollRight => (67, false),
        };
        let suffix = if is_release { 'm' } else { 'M' };
        let seq = format!("\x1b[<{};{};{}{}", btn_code, col + 1, row + 1, suffix);
        let _ = self.writer.write_all(seq.as_bytes());
        let _ = self.writer.flush();
    }

    pub fn scroll_up(&mut self, n: usize) {
        let current = self.parser.screen().scrollback();
        let target = current.saturating_add(n);
        if self.try_set_scrollback(target) {
            let actual = self.parser.screen().scrollback();
            if actual != current {
                self.scroll_offset = actual;
                }
        }
    }

    pub fn scroll_down(&mut self, n: usize) {
        let current = self.parser.screen().scrollback();
        let target = current.saturating_sub(n);
        if self.try_set_scrollback(target) {
            let actual = self.parser.screen().scrollback();
            if actual != current {
                self.scroll_offset = actual;
                }
        }
    }

    pub fn is_mouse_captured(&self) -> bool {
        self.parser.screen().mouse_protocol_mode() != vt100::MouseProtocolMode::None
    }

    fn try_set_scrollback(&mut self, target: usize) -> bool {
        let prev = self.parser.screen().scrollback();
        if target == prev { return true; }
        self.parser.screen_mut().set_scrollback(target);
        if self.probe_visible() {
            true
        } else {
            self.parser.screen_mut().set_scrollback(prev);
            false
        }
    }

    // 【fix】：要求 cell(0,0) 返回 Some（有实际内容），而不是只看"没 panic"。
    // 这样空白 offset（visible_rows == 0）不会被当成合法位置接受。
    fn probe_visible(&self) -> bool {
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let safe = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.parser.screen().cell(0, 0).is_some()
        })).unwrap_or(false);
        std::panic::set_hook(prev_hook);
        safe
    }
}
