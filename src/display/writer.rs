use super::canvas::Canvas;
use super::cell::{Cell, StyleColor, StyleEntry};
use super::style_table::StyleTable;
use unicode_width::UnicodeWidthChar;

pub struct CanvasWriter<'a> {
#[allow(dead_code)]
    pub canvas: &'a mut Canvas,
    pub styles: &'a mut StyleTable,
}

impl<'a> CanvasWriter<'a> {
    pub fn new(canvas: &'a mut Canvas, styles: &'a mut StyleTable) -> Self {
        CanvasWriter { canvas, styles }
    }

#[allow(dead_code)]
    pub fn clear(&mut self) {
        for y in 0..self.canvas.h {
            for x in 0..self.canvas.w {
                self.canvas.set(x, y, Cell::EMPTY);
            }
        }
    }

#[allow(dead_code)]
    pub fn clear_rect(&mut self, x: u16, y: u16, w: u16, h: u16) {
        let x_end = x.saturating_add(w).min(self.canvas.w);
        let y_end = y.saturating_add(h).min(self.canvas.h);
        for yy in y..y_end {
            for xx in x..x_end {
                self.canvas.set(xx, yy, Cell::EMPTY);
            }
        }
    }

#[allow(dead_code)]
    pub fn fill_rect(&mut self, x: u16, y: u16, w: u16, h: u16, style: u16) {
        let x_end = x.saturating_add(w).min(self.canvas.w);
        let y_end = y.saturating_add(h).min(self.canvas.h);
        for yy in y..y_end {
            for xx in x..x_end {
                self.canvas.set(xx, yy, Cell::space(style));
            }
        }
    }

    pub fn put_char(&mut self, x: u16, y: u16, ch: char, style: u16) -> u16 {
        if y >= self.canvas.h || x >= self.canvas.w { return 0; }
        if ch == '\n' || ch == '\r' || ch == '\t' || ch.is_control() { return 0; }
        let w: u8 = UnicodeWidthChar::width(ch).unwrap_or(1).max(1) as u8;
        self.canvas.set(x, y, Cell { ch, width: w, style, continuation: false });
        if w == 2 && x + 1 < self.canvas.w {
            self.canvas.set(x + 1, y, Cell { ch: ' ', width: 0, style, continuation: true });
        }
        w as u16
    }

    pub fn put_str(&mut self, x: u16, y: u16, s: &str, style: u16) -> u16 {
        let mut cur_x = x;
        for ch in s.chars() {
            let w = self.put_char(cur_x, y, ch, style);
            if w == 0 { continue; }
            cur_x = cur_x.saturating_add(w);
            if cur_x >= self.canvas.w { break; }
        }
        cur_x
    }

#[allow(dead_code)]
    pub fn put_str_clipped(&mut self, x: u16, y: u16, s: &str, style: u16, max_x: u16) -> u16 {
        let mut cur_x = x;
        for ch in s.chars() {
            if cur_x >= max_x { break; }
            let w = UnicodeWidthChar::width(ch).unwrap_or(1).max(1) as u16;
            if cur_x + w > max_x { break; }
            self.put_char(cur_x, y, ch, style);
            cur_x += w;
        }
        cur_x - x
    }

    #[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
    pub fn style(
        &mut self,
        fg: StyleColor, bg: StyleColor,
        bold: bool, italic: bool, underline: bool, reverse: bool,
    ) -> u16 {
        self.styles.intern(StyleEntry { fg, bg, bold, italic, underline, reverse })
    }
}
