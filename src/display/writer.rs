use super::canvas::Canvas;
use super::cell::{Cell, StyleColor, StyleEntry};
use super::style_table::StyleTable;
use unicode_width::UnicodeWidthChar;

pub struct CanvasWriter<'a> {
    pub canvas: &'a mut Canvas,
    pub styles: &'a mut StyleTable,
    x_offset: u16,
}

impl<'a> CanvasWriter<'a> {
    pub fn new(canvas: &'a mut Canvas, styles: &'a mut StyleTable) -> Self {
        CanvasWriter { canvas, styles, x_offset: 0 }
    }

    pub fn set_x_offset(&mut self, off: u16) { self.x_offset = off; }
    pub fn clear_x_offset(&mut self) { self.x_offset = 0; }

    fn put_char_raw(&mut self, x: u16, y: u16, ch: char, style: u16) -> u16 {
        if y >= self.canvas.h || x >= self.canvas.w { return 0; }
        if ch == '\n' || ch == '\r' || ch == '\t' || ch.is_control() { return 0; }
        let w: u8 = UnicodeWidthChar::width(ch).unwrap_or(1).max(1) as u8;
        self.canvas.set(x, y, Cell { ch, width: w, style, continuation: false });
        if w == 2 && x + 1 < self.canvas.w {
            self.canvas.set(x + 1, y, Cell { ch: ' ', width: 0, style, continuation: true });
        }
        w as u16
    }

    pub fn clear(&mut self) {
        for y in 0..self.canvas.h {
            for x in 0..self.canvas.w {
                self.canvas.set(x, y, Cell::EMPTY);
            }
        }
    }

    pub fn clear_rect(&mut self, x: u16, y: u16, w: u16, h: u16) {
        let rx = x.saturating_add(self.x_offset);
        let x_end = rx.saturating_add(w).min(self.canvas.w);
        let y_end = y.saturating_add(h).min(self.canvas.h);
        for yy in y..y_end {
            for xx in rx..x_end {
                self.canvas.set(xx, yy, Cell::EMPTY);
            }
        }
    }

    pub fn fill_rect(&mut self, x: u16, y: u16, w: u16, h: u16, style: u16) {
        let rx = x.saturating_add(self.x_offset);
        let x_end = rx.saturating_add(w).min(self.canvas.w);
        let y_end = y.saturating_add(h).min(self.canvas.h);
        for yy in y..y_end {
            for xx in rx..x_end {
                self.canvas.set(xx, yy, Cell::space(style));
            }
        }
    }

    pub fn put_char(&mut self, x: u16, y: u16, ch: char, style: u16) -> u16 {
        let rx = x.saturating_add(self.x_offset);
        self.put_char_raw(rx, y, ch, style)
    }

    pub fn put_str(&mut self, x: u16, y: u16, s: &str, style: u16) -> u16 {
        let rx = x.saturating_add(self.x_offset);
        let mut cur_x = rx;
        for ch in s.chars() {
            let w = self.put_char_raw(cur_x, y, ch, style);
            if w == 0 { continue; }
            cur_x = cur_x.saturating_add(w);
            if cur_x >= self.canvas.w { break; }
        }
        cur_x - rx
    }

    pub fn put_str_clipped(&mut self, x: u16, y: u16, s: &str, style: u16, max_x: u16) -> u16 {
        let rx = x.saturating_add(self.x_offset);
        let rmax = max_x.saturating_add(self.x_offset);
        let mut cur_x = rx;
        for ch in s.chars() {
            if cur_x >= rmax { break; }
            let w = UnicodeWidthChar::width(ch).unwrap_or(1).max(1) as u16;
            if cur_x + w > rmax { break; }
            self.put_char_raw(cur_x, y, ch, style);
            cur_x += w;
        }
        cur_x - rx
    }

    pub fn style(
        &mut self,
        fg: StyleColor, bg: StyleColor,
        bold: bool, italic: bool, underline: bool, reverse: bool,
    ) -> u16 {
        self.styles.intern(StyleEntry { fg, bg, bold, italic, underline, reverse })
    }
}
