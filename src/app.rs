use crate::env::RunEnv;
use crate::terminal_caps::TermCaps;
use crate::settings::Settings;
use crate::theme::RuntimeTheme;
use crate::editor::Editor;
use crate::file_tree::FileTree;
use crate::pty_panel::PtyPanel;
use crossterm::event::Event;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

pub enum AppEvent {
    Input(Event),
    ToastExpire(u64),
    GitReposLoaded(Result<Vec<crate::git_store::RepoInfo>, String>),
}

pub struct Toast {
    pub text: String,
    pub id: u64,
}

pub enum ConfirmAction {
    CloseTab(usize),
    Quit,
    Delete(PathBuf),
    GitDelete(usize),
}

pub struct ConfirmDialog {
    pub message: String,
    pub action: ConfirmAction,
    pub focus: usize,
}

pub enum InputDialogKind {
    Create { is_dir: bool },
    SaveAs,
    Rename(PathBuf),
    Move(PathBuf),
}

pub struct InputDialog {
    pub title: String,
    pub input: String,
    pub base_dir: PathBuf,
    pub kind: InputDialogKind,
}

#[derive(Clone)]
pub enum FileClipboard {
    Cut(PathBuf),
    Copy(PathBuf),
}

pub struct ContextMenu {
    pub x: u16,
    pub y: u16,
    pub base_dir: PathBuf,
    pub target: PathBuf,
    pub is_dir: bool,
    pub focus: usize,
}

pub static CONTEXT_MENU_ITEMS: [crate::i18n::Msg; 8] = [
    crate::i18n::MSG_CTX_NEW_FILE,
    crate::i18n::MSG_CTX_NEW_FOLDER,
    crate::i18n::MSG_CTX_RENAME,
    crate::i18n::MSG_CTX_DELETE,
    crate::i18n::MSG_CTX_CUT,
    crate::i18n::MSG_CTX_COPY,
    crate::i18n::MSG_CTX_PASTE,
    crate::i18n::MSG_CTX_MOVE,
];

pub const ACTIVITY_BAR_W: u16 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    Console,
    Problems,
    Settings,
    Git,
    Debug,
    Plugins,
    PipInstall,
}

pub struct App {
    pub should_quit: bool,
    pub sidebar_w: u16,
    pub bottom_h: u16,
    pub sidebar_open: bool,
    pub bottom_open: bool,
    pub dragging_v: bool,
    pub dragging_h: bool,
    pub dragging_settings: bool,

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
    pub focus_sidebar: bool,

    pub is_touch_mode: bool,
    pub drag_start_time: Option<std::time::Instant>,
    pub drag_start_y: u16,
    pub drag_initial_scroll_y: usize,

    pub clipboard: String,
    pub file_clipboard: Option<FileClipboard>,
    pub env: RunEnv,
    pub settings: Settings,
    pub git: crate::git_store::GitStore,
    pub settings_focus: usize,
    pub settings_edit: Option<crate::settings::SettingsEdit>,
    pub settings_editor: Option<Editor>,
    pub settings_mode: crate::settings::SettingsMode,
    pub settings_scroll: usize,
    pub redraw_all: bool,
    pub caps: TermCaps,
    pub theme: RuntimeTheme,

    pub editor_click_count: usize,
    pub last_editor_click_time: Option<std::time::Instant>,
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

        let caps = TermCaps::detect();
        let mut settings = Settings::load();
        if !caps.wide_chars {
            settings.language = 0;
        }
        crate::i18n::set_lang(settings.language);
        let theme = RuntimeTheme::load(&caps);
        let is_touch_mode = std::env::var("TERMUX_VERSION").is_ok() 
            || std::env::var("TYED_TOUCH_MODE").map_or(false, |v| v == "1" || v.to_lowercase() == "true")
            || std::env::var("WT_SESSION").is_ok();

        Self {
            should_quit: false,
            sidebar_w: 25,
            bottom_h: 20,
            sidebar_open: true,
            bottom_open: false,
            dragging_v: false,
            dragging_h: false,
            dragging_settings: false,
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
            bottom_active_tab: BottomTab::Console,
            pty: None,
            focus_bottom: false,
            focus_sidebar: false,
            is_touch_mode,
            drag_start_time: None,
            drag_start_y: 0,
            drag_initial_scroll_y: 0,
            clipboard: String::new(),
            file_clipboard: None,
            env: RunEnv::detect(),
            settings,
            git: crate::git_store::GitStore::load(),
            settings_focus: 0,
            settings_edit: None,
            settings_editor: None,
            settings_mode: crate::settings::SettingsMode::List,
            settings_scroll: 0,
            redraw_all: false,
            caps,
            theme,
            editor_click_count: 0,
            last_editor_click_time: None,
        }
    }

    pub fn activate_bottom_tab(&mut self, tab: BottomTab, term_w: u16) {
        self.bottom_open = true;
        self.bottom_active_tab = tab;
        self.focus_bottom = true;
        self.focus_sidebar = false;
        if tab == BottomTab::Console && self.pty.is_none() {
            self.pty = Some(crate::pty_panel::PtyPanel::new(
                self.bottom_h.saturating_sub(1),
                term_w.saturating_sub(ACTIVITY_BAR_W),
            ));
        }
        if tab == BottomTab::Settings {
            self.settings_mode = crate::settings::SettingsMode::List;
            self.settings_edit = None;
        }
    }

    pub fn active_ed(&self) -> &Editor { &self.tabs[self.active_tab] }
    pub fn active_ed_mut(&mut self) -> &mut Editor { &mut self.tabs[self.active_tab] }

    pub fn show_toast(&mut self, text: impl Into<String>) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toast = Some(Toast { text: text.into(), id });
        let tx = self.tx.clone();
        let toast_ms = self.settings.toast_ms;
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(toast_ms));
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
            .unwrap_or(crate::i18n::MSG_UNTITLED.as_ref());
        if self.tabs[idx].modified {
            self.confirm_dialog = Some(ConfirmDialog {
                message: crate::i18n::MSG_CONFIRM_FILE_UNSAVED.replace("{}", name),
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
                message: crate::i18n::MSG_CONFIRM_MULTI_UNSAVED.to_string(),
                action: ConfirmAction::Quit,
                focus: 1,
            });
        } else {
            self.should_quit = true;
        }
    }

    pub fn open_save_as_dialog(&mut self) {
        if self.tabs.is_empty() { return; }
        let ed = self.active_ed();
        let base_dir = ed.path.as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.tree.root.clone());
        let default_name = ed.path.as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        self.input_dialog = Some(InputDialog {
            title: crate::i18n::MSG_DLG_SAVE_AS.to_string(),
            input: default_name,
            base_dir,
            kind: InputDialogKind::SaveAs,
        });
    }

    // ===== 右键菜单执行 =====
    pub fn execute_context_menu(&mut self, idx: usize) {
        let Some(menu) = self.context_menu.take() else { return; };
        match idx {
            0 => {
                self.input_dialog = Some(InputDialog {
                    title: crate::i18n::MSG_DLG_CREATE_FILE.to_string(),
                    input: String::new(),
                    base_dir: menu.base_dir.clone(),
                    kind: InputDialogKind::Create { is_dir: false },
                });
            }
            1 => {
                self.input_dialog = Some(InputDialog {
                    title: crate::i18n::MSG_DLG_CREATE_FOLDER.to_string(),
                    input: String::new(),
                    base_dir: menu.base_dir.clone(),
                    kind: InputDialogKind::Create { is_dir: true },
                });
            }
            2 => {
                let name = menu.target.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                let parent = menu.target.parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| self.tree.root.clone());
                self.input_dialog = Some(InputDialog {
                    title: crate::i18n::MSG_DLG_RENAME.replace("{}", &name),
                    input: name,
                    base_dir: parent,
                    kind: InputDialogKind::Rename(menu.target.clone()),
                });
            }
            3 => {
                let name = menu.target.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                let msg = if menu.is_dir {
                    format!("Delete directory '{}' and all its contents?", name)
                } else {
                    format!("Delete file '{}'?", name)
                };
                self.confirm_dialog = Some(ConfirmDialog {
                    message: msg,
                    action: ConfirmAction::Delete(menu.target.clone()),
                    focus: 1,
                });
            }
            4 => {
                self.file_clipboard = Some(FileClipboard::Cut(menu.target.clone()));
                self.show_toast(crate::i18n::MSG_TOAST_CUT);
            }
            5 => {
                self.file_clipboard = Some(FileClipboard::Copy(menu.target.clone()));
                self.show_toast(crate::i18n::MSG_TOAST_COPIED);
            }
            6 => {
                self.exec_paste(menu.base_dir.clone());
            }
            7 => {
                let name = menu.target.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                let base_dir = self.tree.root.clone();
                self.input_dialog = Some(InputDialog {
                    title: crate::i18n::MSG_DLG_MOVE.replace("{}", &name),
                    input: name,
                    base_dir,
                    kind: InputDialogKind::Move(menu.target.clone()),
                });
            }
            _ => {}
        }
    }

    pub fn dispatch_input_dialog(&mut self) {
        let Some(dialog) = self.input_dialog.take() else { return; };
        match dialog.kind {
            InputDialogKind::Create { is_dir } => self.exec_create(dialog.input, dialog.base_dir, is_dir),
            InputDialogKind::SaveAs => self.exec_save_as(dialog.input, dialog.base_dir),
            InputDialogKind::Rename(target) => self.exec_rename(dialog.input, target),
            InputDialogKind::Move(target) => self.exec_move(dialog.input, dialog.base_dir, target),
        }
    }

    fn exec_create(&mut self, input: String, base_dir: PathBuf, is_dir: bool) {
        let filename = input.trim();
        if filename.is_empty() { return; }
        let path = base_dir.join(filename);
        if path.exists() {
            self.show_toast(crate::i18n::MSG_TOAST_ALREADY_EXISTS.replace("{}", if is_dir { crate::i18n::MSG_MSG_DIR.get() } else { crate::i18n::MSG_MSG_FILE.get() }));
            return;
        }
        let success = if is_dir {
            std::fs::create_dir(&path).is_ok()
        } else {
            std::fs::write(&path, "").is_ok()
        };
        if success {
            self.tree.rebuild();
            if is_dir {
                self.show_toast(crate::i18n::MSG_TOAST_DIR_CREATED);
            } else {
                let mut ed = Editor::new();
                if ed.load(path).is_ok() {
                    self.tabs.push(ed);
                    self.active_tab = self.tabs.len() - 1;
                    self.show_toast(crate::i18n::MSG_TOAST_FILE_CREATED);
                }
            }
        } else {
            self.show_toast(crate::i18n::MSG_TOAST_FAILED_CREATE.replace("{}", if is_dir { crate::i18n::MSG_MSG_DIR_LC.get() } else { crate::i18n::MSG_MSG_FILE_LC.get() }));
        }
    }

    fn exec_save_as(&mut self, input: String, base_dir: PathBuf) {
        let filename = input.trim().to_string();
        if filename.is_empty() {
            self.show_toast(crate::i18n::MSG_TOAST_EMPTY_FILENAME);
            return;
        }
        if self.tabs.is_empty() { return; }
        let path = base_dir.join(&filename);
        if path.is_dir() {
            self.show_toast(crate::i18n::MSG_TOAST_PATH_IS_DIR);
            return;
        }
        if let Some(parent) = path.parent() {
            if !parent.exists() {
                self.show_toast(crate::i18n::MSG_TOAST_NO_PARENT_DIR);
                return;
            }
        }
        let lang = crate::highlight::Language::from_path(Some(path.as_path()));
        let old_path = self.active_ed().path.clone();
        let old_lang = self.active_ed().language;
        let save_result = {
            let ed = self.active_ed_mut();
            ed.path = Some(path);
            ed.language = lang;
            ed.save()
        };
        match save_result {
            Ok(()) => {
                self.tree.rebuild();
                self.show_toast(crate::i18n::MSG_TOAST_SAVED);
            }
            Err(e) => {
                let ed = self.active_ed_mut();
                ed.path = old_path;
                ed.language = old_lang;
                self.show_toast(crate::i18n::MSG_TOAST_FAILED_SAVE.replace("{}", e.to_string().as_str()));
            }
        }
    }

    fn exec_rename(&mut self, input: String, target: PathBuf) {
        let new_name = input.trim();
        if new_name.is_empty() { return; }
        if new_name.contains('/') || new_name.contains('\\') {
            self.show_toast(crate::i18n::MSG_TOAST_BAD_NAME);
            return;
        }
        let Some(parent) = target.parent().map(|p| p.to_path_buf()) else {
            self.show_toast(crate::i18n::MSG_TOAST_NO_PARENT);
            return;
        };
        let new_path = parent.join(new_name);
        if new_path == target { return; }
        if new_path.exists() {
            self.show_toast(crate::i18n::MSG_TOAST_ALREADY_EXISTS.replace("{}", new_name));
            return;
        }
        match std::fs::rename(&target, &new_path) {
            Ok(()) => {
                self.rewrite_open_paths(&target, &new_path);
                self.update_clipboard_paths(&target, &new_path);
                self.tree.rebuild();
                self.show_toast(crate::i18n::MSG_TOAST_RENAMED);
            }
            Err(e) => self.show_toast(crate::i18n::MSG_TOAST_FAILED_RENAME.replace("{}", e.to_string().as_str())),
        }
    }

    fn exec_move(&mut self, input: String, base_dir: PathBuf, target: PathBuf) {
        let dest_input = input.trim();
        if dest_input.is_empty() { return; }
        let dest = if dest_input.starts_with('/') {
            PathBuf::from(dest_input)
        } else {
            base_dir.join(dest_input)
        };
        if dest == target { return; }
        if dest.exists() {
            self.show_toast(crate::i18n::MSG_TOAST_ALREADY_EXISTS.replace("{}", dest.display().to_string().as_str()));
            return;
        }
        if let Some(parent) = dest.parent() {
            if !parent.exists() {
                self.show_toast(crate::i18n::MSG_TOAST_PARENT_MISSING);
                return;
            }
        }
        match std::fs::rename(&target, &dest) {
            Ok(()) => {
                self.rewrite_open_paths(&target, &dest);
                self.update_clipboard_paths(&target, &dest);
                self.tree.rebuild();
                self.show_toast(crate::i18n::MSG_TOAST_MOVED);
            }
            Err(e) => self.show_toast(crate::i18n::MSG_TOAST_FAILED_MOVE.replace("{}", e.to_string().as_str())),
        }
    }

    pub fn exec_delete(&mut self, target: PathBuf) {
        let is_dir = target.is_dir();
        let result = if is_dir {
            std::fs::remove_dir_all(&target)
        } else {
            std::fs::remove_file(&target)
        };
        match result {
            Ok(()) => {
                let active_path = self.tabs.get(self.active_tab).and_then(|t| t.path.clone());
                let active_removed = active_path.as_ref() == Some(&target);
                self.tabs.retain(|t| {
                    t.path.as_ref().map_or(true, |p| p != &target && !p.starts_with(&target))
                });
                if self.tabs.is_empty() {
                    self.active_tab = 0;
                } else if active_removed {
                    self.active_tab = self.tabs.len() - 1;
                } else if let Some(p) = &active_path {
                    if let Some(idx) = self.tabs.iter().position(|t| t.path.as_ref() == Some(p)) {
                        self.active_tab = idx;
                    }
                }
                // 若剪贴板指向被删节点，清空
                let clipboard_points_to_target = match &self.file_clipboard {
                    Some(FileClipboard::Cut(p)) | Some(FileClipboard::Copy(p)) => p == &target,
                    None => false,
                };
                if clipboard_points_to_target {
                    self.file_clipboard = None;
                }
                self.tree.rebuild();
                self.show_toast(crate::i18n::MSG_TOAST_DELETED);
            }
            Err(e) => self.show_toast(crate::i18n::MSG_TOAST_FAILED_DELETE.replace("{}", e.to_string().as_str())),
        }
    }

    fn exec_paste(&mut self, base_dir: PathBuf) {
        let Some(clip) = self.file_clipboard.clone() else {
            self.show_toast(crate::i18n::MSG_TOAST_EMPTY_CLIPBOARD);
            return;
        };
        let (src, is_cut) = match clip {
            FileClipboard::Cut(p) => (p, true),
            FileClipboard::Copy(p) => (p, false),
        };
        let Some(name) = src.file_name().map(|s| s.to_os_string()) else {
            self.show_toast(crate::i18n::MSG_TOAST_INVALID_CLIPBOARD);
            return;
        };
        let dest = base_dir.join(&name);
        if dest == src {
            self.show_toast(crate::i18n::MSG_TOAST_SAME_PATH);
            return;
        }
        if dest.exists() {
            self.show_toast(crate::i18n::MSG_TOAST_ALREADY_EXISTS_HERE.replace("{}", name.to_string_lossy().as_ref()));
            return;
        }
        if is_cut {
            match std::fs::rename(&src, &dest) {
                Ok(()) => {
                    self.rewrite_open_paths(&src, &dest);
                    self.file_clipboard = None;
                    self.tree.rebuild();
                    self.show_toast(crate::i18n::MSG_TOAST_PASTED_MOVED);
                }
                Err(e) => self.show_toast(crate::i18n::MSG_TOAST_FAILED_PASTE.replace("{}", e.to_string().as_str())),
            }
        } else {
            match copy_recursive(&src, &dest) {
                Ok(()) => {
                    self.tree.rebuild();
                    self.show_toast(crate::i18n::MSG_TOAST_PASTED_COPIED);
                }
                Err(e) => self.show_toast(crate::i18n::MSG_TOAST_FAILED_PASTE.replace("{}", e.to_string().as_str())),
            }
        }
    }

    fn rewrite_open_paths(&mut self, old: &Path, new: &Path) {
        let new_lang = crate::highlight::Language::from_path(Some(new));
        for tab in &mut self.tabs {
            if let Some(p) = &tab.path {
                if p == old {
                    tab.path = Some(new.to_path_buf());
                    tab.language = new_lang;
                    tab.render_cache.borrow_mut().clear();
                } else if let Ok(rel) = p.strip_prefix(old) {
                    let new_p = new.join(rel);
                    tab.path = Some(new_p.clone());
                    tab.language = crate::highlight::Language::from_path(Some(&new_p));
                    tab.render_cache.borrow_mut().clear();
                }
            }
        }
    }

    fn update_clipboard_paths(&mut self, old: &Path, new: &Path) {
        if let Some(clip) = &mut self.file_clipboard {
            match clip {
                FileClipboard::Cut(p) | FileClipboard::Copy(p) => {
                    if p == old {
                        *p = new.to_path_buf();
                    } else if let Ok(rel) = p.strip_prefix(old) {
                        *p = new.join(rel);
                    }
                }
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

fn copy_recursive(src: &Path, dest: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dest)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let src_child = entry.path();
            let dest_child = dest.join(entry.file_name());
            copy_recursive(&src_child, &dest_child)?;
        }
    } else {
        std::fs::copy(src, dest)?;
    }
    Ok(())
}
