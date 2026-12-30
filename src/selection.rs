use ratatui::{buffer::Buffer, layout::Rect, style::Style};

/// A position inside the document area, relative to its top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub row: u16,
    pub col: u16,
}

impl Point {
    pub const fn new(row: u16, col: u16) -> Self {
        Self { row, col }
    }

    /// Keep the point on the document area.
    pub fn clamp(self, area: Rect) -> Self {
        Self {
            row: self.row.min(area.height.saturating_sub(1)),
            col: self.col.min(area.width.saturating_sub(1)),
        }
    }
}

/// A text selection anchored where the drag started and extended to the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Point,
    pub cursor: Point,
}

impl Selection {
    pub const fn new(anchor: Point) -> Self {
        Self {
            anchor,
            cursor: anchor,
        }
    }

    pub fn extend(&mut self, to: Point) {
        self.cursor = to;
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.cursor
    }

    /// The selection with the earlier point first and the later one last.
    pub fn bounds(&self) -> (Point, Point) {
        if self.anchor <= self.cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        }
    }

    /// The columns covered on `row`, if the selection touches that row.
    fn columns(&self, row: u16, area: Rect) -> Option<(u16, u16)> {
        if self.is_empty() || area.width == 0 || row >= area.height {
            return None;
        }
        let (start, end) = self.bounds();
        if row < start.row || row > end.row {
            return None;
        }
        let first = if row == start.row { start.col } else { 0 };
        let last = if row == end.row {
            end.col
        } else {
            area.width - 1
        };
        Some((first.min(area.width - 1), last.min(area.width - 1)))
    }
}

/// The text currently under the selection, read from the rendered cells.
///
/// Trailing whitespace is dropped from every row and empty cells of wide
/// graphemes are skipped, so the result matches what the user sees.
pub fn selected_text(buffer: &Buffer, area: Rect, selection: Selection) -> Option<String> {
    let (start, end) = selection.bounds();
    let mut rows = Vec::new();
    for row in start.row..=end.row.min(area.height.saturating_sub(1)) {
        let (first, last) = selection.columns(row, area)?;
        let mut text = String::new();
        for col in first..=last {
            if let Some(cell) = buffer.cell((area.x + col, area.y + row)) {
                text.push_str(cell.symbol());
            }
        }
        rows.push(text.trim_end().to_string());
    }
    let text = rows.join("\n");
    let text = text.trim_end();
    (!text.is_empty()).then(|| text.to_string())
}

/// Paint the selected cells with `style`, keeping their existing colours.
pub fn highlight(buffer: &mut Buffer, area: Rect, selection: Selection, style: Style) {
    let (start, end) = selection.bounds();
    for row in start.row..=end.row.min(area.height.saturating_sub(1)) {
        let Some((first, last)) = selection.columns(row, area) else {
            continue;
        };
        for col in first..=last {
            if let Some(cell) = buffer.cell_mut((area.x + col, area.y + row)) {
                let style = cell.style().patch(style);
                cell.set_style(style);
            }
        }
    }
}
