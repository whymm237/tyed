use super::cell::Cell;

#[derive(Clone)]
pub struct Canvas {
    pub w: u16,
    pub h: u16,
    cells: Vec<Cell>,
}

impl Canvas {
    pub fn new(w: u16, h: u16) -> Self {
        Canvas {
            w, h,
            cells: vec![Cell::EMPTY; (w as usize) * (h as usize)],
        }
    }

#[allow(dead_code)]
    pub fn resize(&mut self, w: u16, h: u16) {
        if w == self.w && h == self.h { return; }
        let old_w = self.w as usize;
        let mut new_cells = vec![Cell::EMPTY; (w as usize) * (h as usize)];
        let copy_w = old_w.min(w as usize);
        let copy_h = (self.h as usize).min(h as usize);
        for y in 0..copy_h {
            for x in 0..copy_w {
                new_cells[y * w as usize + x] = self.cells[y * old_w + x];
            }
        }
        self.w = w; self.h = h; self.cells = new_cells;
    }

    #[inline]
#[allow(dead_code)]
    pub fn get(&self, x: u16, y: u16) -> Cell {
        if x >= self.w || y >= self.h { return Cell::EMPTY; }
        self.cells[(y as usize) * (self.w as usize) + (x as usize)]
    }

    #[inline]
    pub(crate) fn set(&mut self, x: u16, y: u16, c: Cell) {
        if x >= self.w || y >= self.h { return; }
        self.cells[(y as usize) * (self.w as usize) + (x as usize)] = c;
    }

    pub fn row_slice(&self, y: u16) -> &[Cell] {
        if y >= self.h { return &[]; }
        let start = (y as usize) * (self.w as usize);
        &self.cells[start..start + self.w as usize]
    }
}
