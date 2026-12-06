use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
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
        }
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        if self.rows != rows || self.cols != cols {
            self.rows = rows;
            self.cols = cols;
            self.parser.set_size(rows.max(1), cols.max(1));
            let _ = self.master.resize(PtySize {
                rows: rows.max(1), cols: cols.max(1), pixel_width: 0, pixel_height: 0,
            });
        }
    }

    pub fn poll_output(&mut self) -> bool {
        let mut received = false;
        while let Ok(data) = self.rx.try_recv() {
            received = true;
            if data.is_empty() { self.closed = true; break; }
            self.parser.process(&data);
        }
        received
    }

    pub fn write_input(&mut self, event: KeyEvent) {
        if self.closed { return; }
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
            KeyCode::Up => buf.extend_from_slice(b"\x1b[A"),
            KeyCode::Down => buf.extend_from_slice(b"\x1b[B"),
            KeyCode::Right => buf.extend_from_slice(b"\x1b[C"),
            KeyCode::Left => buf.extend_from_slice(b"\x1b[D"),
            KeyCode::Home => buf.extend_from_slice(b"\x1b[H"),
            KeyCode::End => buf.extend_from_slice(b"\x1b[F"),
            KeyCode::Delete => buf.extend_from_slice(b"\x1b[3~"),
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
            let seq = if up { b"\x1b[<64;20;10M" } else { b"\x1b[<65;20;10M" };
            let _ = self.writer.write_all(seq);
            let _ = self.writer.flush();
        }
    }
}
