use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct FileNode {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub depth: usize,
    pub expanded: bool,
    #[allow(dead_code)] pub is_last: bool,                  // 预留：画树形竖线
    #[allow(dead_code)] pub ancestor_is_last: Vec<bool>,    // 预留：画树形竖线
}

pub struct FileTree {
    pub items: Vec<FileNode>,
    pub selected: usize,
    pub root: PathBuf,
    pub scroll_y: usize,
    expanded_dirs: HashSet<PathBuf>,
}

impl FileTree {
    pub fn new(root: PathBuf) -> Self {
        let mut tree = FileTree {
            items: Vec::new(),
            selected: 0,
            root: root.clone(),
            scroll_y: 0,
            expanded_dirs: HashSet::new(),
        };
        tree.rebuild();
        tree
    }

    pub fn rebuild(&mut self) {
        let mut new_items = Vec::new();
        let mut ancestors = Vec::new();
        self.scan_dir(&self.root.clone(), 0, &mut new_items, &mut ancestors);
        self.items = new_items;

        if self.selected >= self.items.len() {
            self.selected = self.items.len().saturating_sub(1);
        }
    }

    fn scan_dir(&self, dir: &Path, depth: usize, items: &mut Vec<FileNode>, ancestors: &mut Vec<bool>) {
        if let Ok(entries) = fs::read_dir(dir) {
            let mut paths: Vec<_> = entries.filter_map(|e| e.ok()).collect();
            // 过滤隐藏文件和 target
            paths.retain(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                !name.starts_with('.') && name != "target"
            });
            
            // 目录在前，文件在后，按名字排序
            paths.sort_by_key(|e| {
                let is_dir = e.path().is_dir();
                (!is_dir, e.file_name())
            });

            let count = paths.len();
            for (i, entry) in paths.into_iter().enumerate() {
                let is_last = i == count - 1;
                let name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();
                let is_dir = path.is_dir();
                let is_expanded = self.expanded_dirs.contains(&path);

                items.push(FileNode {
                    name,
                    path: path.clone(),
                    is_dir,
                    depth,
                    expanded: is_expanded,
                    is_last,
                    ancestor_is_last: ancestors.clone(),
                });

                if is_dir && is_expanded {
                    ancestors.push(is_last);
                    self.scan_dir(&path, depth + 1, items, ancestors);
                    ancestors.pop();
                }
            }
        }
    }

    pub fn toggle_dir(&mut self) {
        if let Some(node) = self.items.get(self.selected) {
            if node.is_dir {
                let path = node.path.clone();
                if self.expanded_dirs.contains(&path) {
                    self.expanded_dirs.remove(&path);
                } else {
                    self.expanded_dirs.insert(path);
                }
                self.rebuild();
            }
        }
    }

    pub fn scroll_up(&mut self, lines: usize) {
        self.scroll_y = self.scroll_y.saturating_sub(lines);
    }

    pub fn scroll_down(&mut self, lines: usize, view_h: usize) {
        let max_scroll = self.items.len().saturating_sub(view_h);
        self.scroll_y = (self.scroll_y + lines).min(max_scroll);
    }

    pub fn ensure_selected_visible(&mut self, view_h: usize) {
        if self.selected < self.scroll_y {
            self.scroll_y = self.selected;
        } else if self.selected >= self.scroll_y + view_h {
            self.scroll_y = self.selected + 1 - view_h;
        }
        let max_scroll = self.items.len().saturating_sub(view_h);
        self.scroll_y = self.scroll_y.min(max_scroll);
    }
}
