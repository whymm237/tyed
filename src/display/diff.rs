use super::canvas::Canvas;
use super::style_table::StyleTable;

pub struct Patch {
    pub row: u16,
    pub col: u16,
    pub style: u16,
    pub text: String,
}

pub fn diff(prev: &Canvas, curr: &Canvas) -> Vec<Patch> {
    let mut patches = Vec::new();
    if prev.w != curr.w || prev.h != curr.h {
        for y in 0..curr.h {
            patches.extend(diff_row(y, &[], curr.row_slice(y)));
        }
        return patches;
    }
    for y in 0..curr.h {
        let a = prev.row_slice(y);
        let b = curr.row_slice(y);
        if a == b { continue; }
        patches.extend(diff_row(y, a, b));
    }
    patches
}

fn diff_row(y: u16, prev: &[super::cell::Cell], curr: &[super::cell::Cell]) -> Vec<Patch> {
    let mut out = Vec::new();
    let w = curr.len();
    let mut x = 0usize;

    while x < w {
        if x < prev.len() && prev[x] == curr[x] {
            x += 1;
            continue;
        }
        let run_start = x;
        let style = curr[x].style;
        let mut text = String::new();

        while x < w {
            let c = curr[x];
            if c.continuation {
                // continuation 由前一个 width=2 的字符覆盖；跳过
                x += 1;
                continue;
            }
            if c.style != style { break; }
            if x < prev.len() && prev[x] == c { break; }
            text.push(c.ch);
            x += 1;
        }

        if !text.is_empty() {
            out.push(Patch { row: y, col: run_start as u16, style, text });
        }
    }
    out
}

pub fn emit_patches(patches: &[Patch], styles: &StyleTable) -> String {
    let mut out = String::new();
    let mut cur_row: Option<u16> = None;
    let mut cur_col: u16 = 0;
    let mut cur_style: Option<u16> = None;

    for p in patches {
        let need_pos = cur_row != Some(p.row) || cur_col != p.col;
        if need_pos {
            out.push_str(&format!("\x1b[{};{}H", p.row + 1, p.col + 1));
            cur_row = Some(p.row);
        }
        if cur_style != Some(p.style) {
            out.push_str(styles.ansi(p.style));
            cur_style = Some(p.style);
        }
        out.push_str(&p.text);
        let adv: u16 = p.text.chars().map(|c| {
            if c.is_ascii() { 1 }
            else { unicode_width::UnicodeWidthChar::width(c).unwrap_or(1).max(1) as u16 }
        }).sum();
        cur_col = p.col + adv;
    }
    if cur_style.is_some() {
        out.push_str("\x1b[0m");
    }
    out
}
