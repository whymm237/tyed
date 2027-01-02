//! Mouse event abstraction + button registry.
//!
//! `AppMouseEvent` wraps crossterm's `MouseEvent` into an internal enum so
//! future backends (GPM, touchscreen, etc.) can produce the same stream
//! without the rest of the app knowing.
//!
//! `MouseRegistry` is rebuilt every frame: each `ui::render_*` function
//! registers its buttons' rects + actions while drawing. Hit-testing is
//! "last added wins" — overlays registered last sit on top.

use crate::app::BottomTab;
use crossterm::event::{KeyModifiers, MouseButton as CTButton, MouseEvent, MouseEventKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppMouseButton { Left, Middle, Right }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppMouseAction {
    Down(AppMouseButton),
    Up(AppMouseButton),
    Drag(AppMouseButton),
    Move,
    ScrollUp,
    ScrollDown,
    ScrollLeft,
    ScrollRight,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AppMouseEvent {
    pub x: u16,
    pub y: u16,
    pub action: AppMouseAction,
    pub modifiers: KeyModifiers,
}

impl AppMouseEvent {
    pub fn from_crossterm(ev: MouseEvent) -> Self {
        let action = match ev.kind {
            MouseEventKind::Down(b) => AppMouseAction::Down(convert_btn(b)),
            MouseEventKind::Up(b) => AppMouseAction::Up(convert_btn(b)),
            MouseEventKind::Drag(b) => AppMouseAction::Drag(convert_btn(b)),
            MouseEventKind::Moved => AppMouseAction::Move,
            MouseEventKind::ScrollUp => AppMouseAction::ScrollUp,
            MouseEventKind::ScrollDown => AppMouseAction::ScrollDown,
            MouseEventKind::ScrollLeft => AppMouseAction::ScrollLeft,
            MouseEventKind::ScrollRight => AppMouseAction::ScrollRight,
        };
        AppMouseEvent { x: ev.column, y: ev.row, action, modifiers: ev.modifiers }
    }

    pub fn is_left_down(&self) -> bool { matches!(self.action, AppMouseAction::Down(AppMouseButton::Left)) }
    pub fn is_right_down(&self) -> bool { matches!(self.action, AppMouseAction::Down(AppMouseButton::Right)) }
    pub fn is_left_up(&self) -> bool { matches!(self.action, AppMouseAction::Up(AppMouseButton::Left)) }
    pub fn is_left_drag(&self) -> bool { matches!(self.action, AppMouseAction::Drag(AppMouseButton::Left)) }
    pub fn is_scroll_up(&self) -> bool { matches!(self.action, AppMouseAction::ScrollUp) }
    pub fn is_scroll_down(&self) -> bool { matches!(self.action, AppMouseAction::ScrollDown) }
}

fn convert_btn(b: CTButton) -> AppMouseButton {
    match b {
        CTButton::Left => AppMouseButton::Left,
        CTButton::Middle => AppMouseButton::Middle,
        CTButton::Right => AppMouseButton::Right,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect { pub x: u16, pub y: u16, pub w: u16, pub h: u16 }

impl Rect {
    pub fn new(x: u16, y: u16, w: u16, h: u16) -> Self { Rect { x, y, w, h } }
    pub fn contains(&self, x: u16, y: u16) -> bool {
        x >= self.x && x < self.x.saturating_add(self.w)
            && y >= self.y && y < self.y.saturating_add(self.h)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ButtonAction {
    ActivityTab(BottomTab),
    TabSelect(usize),
    TabClose(usize),
    TopBarClose,
    SidebarCollapse,
    SidebarExpand,
    SidebarRow(usize),
    BottomDragHandle,
    BottomClose,
    // Reserved for next phase (Settings / Git buttons):
    #[allow(dead_code)] SettingsItemFocus(usize),
    #[allow(dead_code)] SettingsItemValue(usize),
    #[allow(dead_code)] GitButton(GitButtonKind),
    #[allow(dead_code)] GitRow(usize),
    #[allow(dead_code)] GitWizardChoice(crate::git_store::GitAuthKind),
    #[allow(dead_code)] GitRepoRow(usize),
    #[allow(dead_code)] ConfirmOk,
    #[allow(dead_code)] ConfirmCancel,
    #[allow(dead_code)] ContextMenuRow(usize),
}

#[derive(Clone, Copy, Debug)]
pub enum GitButtonKind {
    New, Edit, Delete, Activate, Repos,
    Clone, Pull, Push, Back,
    WizardBack, WizardNext, WizardCancel,
}

#[derive(Clone, Copy, Debug)]
pub enum AreaKind {
    #[allow(dead_code)] EditorText,
    #[allow(dead_code)] ConsolePty,
    #[allow(dead_code)] TreeArea,
}

pub struct Button { pub rect: Rect, pub action: ButtonAction }
pub struct Area { pub rect: Rect, pub kind: AreaKind }

#[derive(Default)]
pub struct MouseRegistry {
    buttons: Vec<Button>,
    areas: Vec<Area>,
}

impl MouseRegistry {
    pub fn new() -> Self { Self::default() }
    pub fn clear(&mut self) { self.buttons.clear(); self.areas.clear(); }
    pub fn add_button(&mut self, rect: Rect, action: ButtonAction) {
        if rect.w == 0 || rect.h == 0 { return; }
        self.buttons.push(Button { rect, action });
    }
    pub fn add_area(&mut self, rect: Rect, kind: AreaKind) {
        if rect.w == 0 || rect.h == 0 { return; }
        self.areas.push(Area { rect, kind });
    }
    pub fn hit(&self, x: u16, y: u16) -> Hit {
        for b in self.buttons.iter().rev() {
            if b.rect.contains(x, y) { return Hit::Button(b.action); }
        }
        for a in self.areas.iter().rev() {
            if a.rect.contains(x, y) { return Hit::Area(a.kind); }
        }
        Hit::None
    }
    #[allow(dead_code)]
    pub fn button_count(&self) -> usize { self.buttons.len() }
}

pub enum Hit {
    Button(ButtonAction),
    Area(AreaKind),
    None,
}
