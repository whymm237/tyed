use super::Editor;

impl Editor {
    /// 返回归一化后的选区：((起点行, 起点列), (终点行, 终点列))
    pub fn selection_range(&self) -> Option<((usize, usize), (usize, usize))> {
        let (ar, ac) = self.selection_anchor?;
        let cr = self.cursor_row;
        let cc = self.cursor_col;
        if ar == cr && ac == cc {
            return None;
        }
        if (ar, ac) < (cr, cc) {
            Some(((ar, ac), (cr, cc)))
        } else {
            Some(((cr, cc), (ar, ac)))
        }
    }

    /// 某一行在选区内的字符区间 [start, end)，未相交返回 None
    pub fn selection_on_line(&self, row: usize) -> Option<(usize, usize)> {
        let ((sr, sc), (er, ec)) = self.selection_range()?;
        if row < sr || row > er {
            return None;
        }
        if sr == er {
            Some((sc, ec))
        } else if row == sr {
            Some((sc, usize::MAX))
        } else if row == er {
            Some((0, ec))
        } else {
            Some((0, usize::MAX))
        }
    }
}
