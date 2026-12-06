use crate::editor::Editor;
use crate::file_tree::FileTree;
use crate::pty_panel::PtyPanel;
use crate::env::RunEnv;
use crossterm::event::Event;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

pub enum AppEvent {
    Input(Event),
    ToastExpire(u64),
}

pub struct Toast {
    pub text: String,
    pub id: u64,
}

pub enum ConfirmAction {
    CloseTab(usize),
    Quit,
}

pub struct ConfirmDialog {
    pub message: String,
    pub action: ConfirmAction,
    pub focus: usize,
}

pub struct InputDialog {
    pub title: String,
    pub input: String,
    pub is_dir: bool,
    pub base_dir: PathBuf,
}

pub struct ContextMenu {
    pub x: u16,
    pub y: u16,
    pub base_dir: PathBuf,
    pub is_dir: bool,
    pub focus: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BottomTab {
    Terminal,
    Problems,
    Output,
}

pub struct App {
    pub should_quit: bool,
    pub sidebar_w: u16,
    pub bottom_h: u16,
    pub sidebar_open: bool,
    pub bottom_open: bool,
    pub dragging_v: bool,
    pub dragging_h: bool,

    pub tabs: Vec<Editor>,
    pub active_tab: usize,

    pub tree: FileTree,
    pub toast: Option<Toast>,
    pub toast_seq: u64,
    pub confirm_dialog: Option<ConfirmDialog>,
    pub input_dialog: Option<InputDialog>,
    pub context_menu: Option<ContextMenu>,
    pub tx: Sender<AppEvent>,

    pub last_click_time: Option<std::time::Instant>,
    pub last_click_idx: Option<usize>,

    pub bottom_active_tab: BottomTab,
    pub pty: Option<PtyPanel>,
    pub focus_bottom: bool,

    pub is_touch_mode: bool,
    pub drag_start_time: Option<std::time::Instant>,
    pub drag_start_y: u16,
    pub drag_initial_scroll_y: usize,

    pub clipboard: String,
    
    // 双击/三击追踪
    pub editor_click_count: usize,
    pub last_editor_click_time: Option<std::time::Instant>,
    
    // 运行环境
    pub env: RunEnv,
}

impl App {
    pub fn new(tx: Sender<AppEvent>, arg_path: Option<PathBuf>) -> Self {
        let mut tree_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut tabs = Vec::new();

        if let Some(p) = arg_path {
            let abs = if p.is_absolute() { p } else { std::env::current_dir().unwrap().join(p) };
            if abs.is_dir() {
                tree_root = abs;
            } else {
                if let Some(parent) = abs.parent() { tree_root = parent.to_path_buf(); }
                let mut ed = Editor::new();
                if ed.load(abs).is_ok() { tabs.push(ed); }
            }
        }

        let env = RunEnv::detect();
        let is_touch_mode = env.is_touch_env;

        Self {
            should_quit: false,
            sidebar_w: 25,
            bottom_h: 10,
            sidebar_open: true,
            bottom_open: false,
            dragging_v: false,
            dragging_h: false,
            tabs,
            active_tab: 0,
            tree: FileTree::new(tree_root),
            toast: None,
            toast_seq: 0,
            confirm_dialog: None,
            input_dialog: None,
            context_menu: None,
            tx,
            last_click_time: None,
            last_click_idx: None,
            bottom_active_tab: BottomTab::Terminal,
            pty: None,
            focus_bottom: false,
            is_touch_mode,
            drag_start_time: None,
            drag_start_y: 0,
            drag_initial_scroll_y: 0,
            clipboard: String::new(),
            editor_click_count: 0,
            last_editor_click_time: None,
            env,
        }
    }

    pub fn active_ed(&self) -> &Editor { &self.tabs[self.active_tab] }
    pub fn active_ed_mut(&mut self) -> &mut Editor { &mut self.tabs[self.active_tab] }

    pub fn show_toast(&mut self, text: impl Into<String>) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toast = Some(Toast { text: text.into(), id });
        let tx = self.tx.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(2000));
            let _ = tx.send(AppEvent::ToastExpire(id));
        });
    }

    pub fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() { return; }
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            self.active_tab = 0;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if idx < self.active_tab {
            self.active_tab -= 1;
        }
    }

    pub fn request_close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() { return; }
        let name = self.tabs[idx].path.as_ref()
            .and_then(|p| p.file_name()).and_then(|s| s.to_str())
            .unwrap_or("Untitled");
        if self.tabs[idx].modified {
            self.confirm_dialog = Some(ConfirmDialog {
                message: format!("File '{}' has unsaved changes. Discard?", name),
                action: ConfirmAction::CloseTab(idx),
                focus: 1,
            });
        } else {
            self.close_tab(idx);
        }
    }

    pub fn request_quit(&mut self) {
        if self.tabs.iter().any(|t| t.modified) {
            self.confirm_dialog = Some(ConfirmDialog {
                message: "Some files have unsaved changes. Quit anyway?".to_string(),
                action: ConfirmAction::Quit,
                focus: 1,
            });
        } else {
            self.should_quit = true;
        }
    }

    pub fn execute_create(&mut self) {
        if let Some(dialog) = self.input_dialog.take() {
            let filename = dialog.input.trim();
            if filename.is_empty() { return; }
            
            let path = dialog.base_dir.join(filename);
            if path.exists() {
                self.show_toast(format!("{} already exists!", if dialog.is_dir { "Directory" } else { "File" }));
                return;
            }

            let success = if dialog.is_dir {
                std::fs::create_dir(&path).is_ok()
            } else {
                std::fs::write(&path, "").is_ok()
            };

            if success {
                self.tree.rebuild();
                if dialog.is_dir {
                    self.show_toast("Directory created! 📁");
                } else {
                    let mut ed = Editor::new();
                    if ed.load(path).is_ok() {
                        self.tabs.push(ed);
                        self.active_tab = self.tabs.len() - 1;
                        self.show_toast("File created! 📄");
                    }
                }
            } else {
                self.show_toast(format!("Failed to create {}!", if dialog.is_dir { "dir" } else { "file" }));
            }
        }
    }

    pub fn complete_filename(&self, base_dir: &Path, current_input: &str) -> Option<String> {
        let mut path = base_dir.to_path_buf();
        let mut prefix = current_input.to_string();
        
        if let Some(last_slash) = current_input.rfind('/') {
            let dir_part = &current_input[..=last_slash];
            path = base_dir.join(dir_part);
            prefix = current_input[last_slash+1..].to_string();
        }
        
        if let Ok(entries) = std::fs::read_dir(&path) {
            let mut matches = Vec::new();
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with(&prefix) {
                    matches.push(name);
                }
            }
            
            if matches.len() == 1 {
                let m = &matches[0];
                let is_dir = path.join(m).is_dir();
                return Some(if let Some(last_slash) = current_input.rfind('/') {
                    format!("{}{}{}", &current_input[..=last_slash], m, if is_dir { "/" } else { "" })
                } else {
                    format!("{}{}", m, if is_dir { "/" } else { "" })
                });
            } else if matches.len() > 1 {
                let mut lcp = matches[0].clone();
                for m in &matches[1..] {
                    lcp = lcp.chars().zip(m.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a).collect();
                }
                if lcp.len() > prefix.len() {
                    return Some(if let Some(last_slash) = current_input.rfind('/') {
                        format!("{}{}", &current_input[..=last_slash], lcp)
                    } else {
                        lcp
                    });
                }
            }
        }
        None
    }
}
