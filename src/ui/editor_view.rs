use crate::app::App;
use crate::display::CanvasWriter;
use crate::editor::RenderCacheItem;
use crate::geometry::{get_gutter_width, EditorView};
use crate::highlight::highlight_line;
use crate::ui::s_pair;

pub fn render(w: &mut CanvasWriter, app: &App, view: EditorView, reg: &mut crate::mouse::MouseRegistry) {
    if view.w == 0 || view.h == 0 { return; }

    let pure_bg = s_pair(w, app.theme.ui_bg_color, app.theme.ui_bg_color);
    reg.add_area(
        crate::mouse::Rect::new(view.x, view.y, view.w, view.h),
        crate::mouse::AreaKind::EditorText,
    );
    w.fill_rect(view.x, view.y, view.w, view.h, pure_bg);

    if app.tabs.is_empty() { return; }

    let ed = app.active_ed();
    let gutter_w = get_gutter_width(app);
    let nw = gutter_w.saturating_sub(2);
    let text_w = view.w.saturating_sub(gutter_w) as usize;
    let rows = view.h as usize;

    let mut cache = ed.render_cache.borrow_mut();
    if cache.len() != rows { cache.resize(rows, None); }

    for i in 0..rows {
        let li = ed.scroll_y + i;
        if li >= ed.lines.len() { continue; }
        let line = &ed.lines[li];
        let y = view.y + i as u16;

        // spans from cache or recompute
        let spans = if let Some(item) = &cache[i] {
            if item.line_content == *line {
                item.spans.clone()
            } else {
                let s = highlight_line(ed.language, line);
                cache[i] = Some(RenderCacheItem { line_content: line.clone(), spans: s.clone() });
                s
            }
        } else {
            let s = highlight_line(ed.language, line);
            cache[i] = Some(RenderCacheItem { line_content: line.clone(), spans: s.clone() });
            s
        };

        // gutter
        if gutter_w > 0 {
            let gs = s_pair(w, app.theme.ui_gutter_fg_color, app.theme.ui_gutter_bg_color);
            let num = format!("{:>width$}", li + 1, width = nw as usize);
            w.put_str(view.x, y, &num, gs);
            // 用空格占位竖线位置（颜色分界）
            let sep_st = s_pair(w, app.theme.ui_gutter_fg_color, app.theme.ui_bg_color);
            w.put_str(view.x + nw as u16, y, " ", sep_st);
        }

        // text
        let sel = ed.selection_on_line(li);
        let cursor_row = ed.cursor_row;
        let cursor_col = ed.cursor_col;

        let text_start_x = view.x + gutter_w;
        let mut x = text_start_x;
        let mut col = 0usize;
        let mut visual_w = 0usize;

        'outer: for span in &spans {
            for ch in span.text.chars() {
                if col < ed.scroll_x { col += 1; continue; }
                if visual_w >= text_w { break 'outer; }
                let cw = app.caps.char_width(ch) as u16;
                if visual_w + cw as usize > text_w { break 'outer; }

                let is_sel = matches!(sel, Some((s, e)) if col >= s && col < e);
                let is_cursor = li == cursor_row && col == cursor_col;

                let st = if is_cursor {
                    s_pair(w, app.theme.ui_bg_color, app.theme.ui_fg_color) // reverse
                } else if is_sel {
                    s_pair(w, span.color, app.theme.ui_selection_bg_color)
                } else {
                    s_pair(w, span.color, app.theme.ui_bg_color)
                };

                w.put_char(x, y, ch, st);
                x += cw;
                visual_w += cw as usize;
                col += 1;

                // 光标在行尾时补一个空格
                if is_cursor && col == cursor_col + 1 {
                    // already drawn
                }
            }
        }

        // 光标在行尾
        if li == cursor_row && ed.cursor_col >= col && ed.cursor_col >= ed.scroll_x {
            let cursor_x_rel = ed.cursor_col - ed.scroll_x;
            if cursor_x_rel < text_w {
                let st = s_pair(w, app.theme.ui_bg_color, app.theme.ui_fg_color);
                w.put_char(text_start_x + (cursor_x_rel as u16), y, ' ', st);
            }
        }

        // 行尾选区
        let eol_selected = matches!(sel, Some((_, e)) if e == usize::MAX);
        if eol_selected && visual_w < text_w {
            let st = s_pair(w, app.theme.ui_fg_color, app.theme.ui_selection_bg_color);
            w.put_char(text_start_x + visual_w as u16, y, ' ', st);
        }
    }
}
