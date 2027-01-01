//! One terminal cell = one half-width character space.
//! Full-width chars occupy two cells: first has width=2, second has continuation=true.

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Cell {
    pub ch: char,
    pub width: u8,        // 1 = half, 2 = full
    pub style: u16,       // index into StyleTable
    pub continuation: bool,
}

impl Cell {
    pub const EMPTY: Cell = Cell {
        ch: ' ',
        width: 1,
        style: 0,
        continuation: false,
    };

#[allow(dead_code)]
    pub fn space(style: u16) -> Self {
        Cell { ch: ' ', width: 1, style, continuation: false }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StyleEntry {
    pub fg: StyleColor,
    pub bg: StyleColor,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub reverse: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StyleColor {
    Unset,

    Default,
#[allow(dead_code)]
    Index(u8),
    Rgb(u8, u8, u8),
}

impl StyleEntry {
    /// 未设置（= Cell::EMPTY 的样式，index 0）
    pub const UNSET: StyleEntry = StyleEntry {
        fg: StyleColor::Unset,
        bg: StyleColor::Unset,
        bold: false,
        italic: false,
        underline: false,
        reverse: false,
    };
    /// 兼容别名
    pub const DEFAULT: StyleEntry = Self::UNSET;
}

impl StyleColor {
    pub fn from_crossterm(c: crossterm::style::Color) -> Self {
        use crossterm::style::Color::*;
        match c {
            Reset => StyleColor::Default,
            Black => StyleColor::Index(0),
            DarkRed => StyleColor::Index(1),
            DarkGreen => StyleColor::Index(2),
            DarkYellow => StyleColor::Index(3),
            DarkBlue => StyleColor::Index(4),
            DarkMagenta => StyleColor::Index(5),
            DarkCyan => StyleColor::Index(6),
            Grey => StyleColor::Index(7),
            DarkGrey => StyleColor::Index(8),
            Red => StyleColor::Index(9),
            Green => StyleColor::Index(10),
            Yellow => StyleColor::Index(11),
            Blue => StyleColor::Index(12),
            Magenta => StyleColor::Index(13),
            Cyan => StyleColor::Index(14),
            White => StyleColor::Index(15),
            Rgb { r, g, b } => StyleColor::Rgb(r, g, b),
            AnsiValue(n) => StyleColor::Index(n),
        }
    }
    pub fn from_vt100(c: vt100::Color) -> Self {
        match c {
            vt100::Color::Default => StyleColor::Default,
            vt100::Color::Idx(i) => StyleColor::Index(i),
            vt100::Color::Rgb(r, g, b) => StyleColor::Rgb(r, g, b),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rect { pub x: u16, pub y: u16, pub w: u16, pub h: u16 }

impl Rect {
    pub fn new(x: u16, y: u16, w: u16, h: u16) -> Self { Rect { x, y, w, h } }
    pub fn is_empty(&self) -> bool { self.w == 0 || self.h == 0 }
}
