//! Display layer: canvas + writer + diff.
//!
//! ## 使用约定
//!
//! 1. **一次刷新只有一次 print** — `Display::flush` 只调用 `write_all` 一次，
//!    输出一个大 String（ANSI 光标定位 + SGR + 字符），不依赖换行符。
//!
//! 2. **渲染完所有分区再 flush** — 7 个分区按优先级拿到 `CanvasWriter`，
//!    往 `curr` 画。**不要**每画一个分区就 flush。
//!
//! 3. **首帧 / resize 后自动全量重绘** — `force_full` 触发
//!    `\x1b[2J\x1b[H` + 全量 diff。
//!
//! 4. **CanvasWriter 是唯一变更通道** — 不能跳过 writer 直接改 Canvas。

pub mod canvas;
pub mod cell;
pub mod diff;
pub mod style_table;
pub mod writer;

pub use canvas::Canvas;
#[allow(unused_imports)]
pub use cell::Cell;
pub use cell::StyleColor;
pub use diff::{diff, emit_patches};
#[allow(unused_imports)]
pub use diff::Patch;
pub use style_table::StyleTable;
pub use writer::CanvasWriter;

pub struct Display {
    pub prev: Canvas,
    pub curr: Canvas,
    pub styles: StyleTable,
    force_full: bool,
}

impl Display {
    pub fn new(w: u16, h: u16) -> Self {
        Display {
            prev: Canvas::new(w, h),
            curr: Canvas::new(w, h),
            styles: StyleTable::new(),
            force_full: true,
        }
    }

#[allow(dead_code)]
    pub fn resize(&mut self, w: u16, h: u16) {
        self.prev.resize(w, h);
        self.curr.resize(w, h);
        self.force_full = true;
    }

    /// 下一帧全量重绘（主题/语言切换后调用）
#[allow(dead_code)]
    pub fn mark_full(&mut self) { self.force_full = true; }

    pub fn writer(&mut self) -> CanvasWriter<'_> {
        CanvasWriter::new(&mut self.curr, &mut self.styles)
    }

    /// 一次刷新 = 一次 write_all。返回 0 表示无变化。
    pub fn flush<W: std::io::Write>(&mut self, out: &mut W) -> std::io::Result<usize> {
        let mut buf = String::new();

        if self.force_full {
            buf.push_str("\x1b[2J\x1b[H");
            let empty = Canvas::new(self.curr.w, self.curr.h);
            let patches = diff(&empty, &self.curr);
            buf.push_str(&emit_patches(&patches, &self.styles));
            self.force_full = false;
        } else {
            let patches = diff(&self.prev, &self.curr);
            if patches.is_empty() { return Ok(0); }
            buf.push_str(&emit_patches(&patches, &self.styles));
        }

        out.write_all(buf.as_bytes())?;
        out.flush()?;

        self.prev = self.curr.clone();
        Ok(1)
    }

#[allow(dead_code)]
    pub fn invalidate(&mut self) { self.force_full = true; }
}
