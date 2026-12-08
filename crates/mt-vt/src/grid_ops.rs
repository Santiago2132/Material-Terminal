//! Region scrolling, ESC dispatch, and plain-text selection extraction for `TerminalGrid`.

use super::grid::{GridPoint, GridRow, TerminalGrid};
use super::style::Cell;

impl TerminalGrid {
    pub(super) fn scroll_up_region(&mut self, count: usize) {
        let top = self.scroll_top.min(self.rows - 1);
        let bottom = self.scroll_bottom.min(self.rows - 1);
        if top > bottom {
            return;
        }
        let height = bottom - top + 1;
        let shift = count.min(height);
        let blank = self.blank_cell();

        if top == 0 && bottom == self.rows - 1 && self.max_scrollback > 0 {
            for r in 0..shift {
                if self.scrollback.len() >= self.max_scrollback {
                    self.scrollback.pop_front();
                }
                self.scrollback.push_back(self.screen[r].clone());
            }
        }

        self.screen[top..=bottom].rotate_left(shift);
        for row in &mut self.screen[(bottom + 1 - shift)..=bottom] {
            row.cells.fill(blank);
            row.wrapped = false;
            row.mark_dirty();
        }
        for row in &mut self.screen[top..=(bottom - shift)] {
            row.mark_dirty();
        }
        self.bump_generation();
    }

    pub(super) fn scroll_down_region(&mut self, count: usize) {
        let top = self.scroll_top.min(self.rows - 1);
        let bottom = self.scroll_bottom.min(self.rows - 1);
        if top > bottom {
            return;
        }
        let height = bottom - top + 1;
        let shift = count.min(height);
        let blank = self.blank_cell();

        self.screen[top..=bottom].rotate_right(shift);
        for row in &mut self.screen[top..(top + shift)] {
            row.cells.fill(blank);
            row.wrapped = false;
            row.mark_dirty();
        }
        for row in &mut self.screen[(top + shift)..=bottom] {
            row.mark_dirty();
        }
        self.bump_generation();
    }

    pub fn esc_dispatch(&mut self, intermediates: &[u8], byte: u8) {
        if !intermediates.is_empty() {
            return;
        }
        match byte {
            b'7' => self.saved_cursor = (self.cursor_row, self.cursor_col, self.style),
            b'8' => {
                self.cursor_row = self.saved_cursor.0.min(self.rows - 1);
                self.cursor_col = self.saved_cursor.1.min(self.cols - 1);
                self.style = self.saved_cursor.2;
                self.wrap_pending = false;
            }
            b'D' => {
                self.wrap_pending = false;
                self.line_feed();
            }
            b'E' => {
                self.wrap_pending = false;
                self.cursor_col = 0;
                self.line_feed();
            }
            b'M' => self.reverse_index(),
            b'c' => self.reset(self.cols, self.rows),
            _ => {}
        }
        self.bump_generation();
    }

    /// Extracts selected plain text between two inclusive `GridPoint` coordinates.
    pub fn extract_selection(&self, a: GridPoint, b: GridPoint) -> String {
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        let mut out = String::new();
        for line_idx in start.line..=end.line {
            let Some(row) = self.absolute_row(line_idx) else {
                continue;
            };
            let c_start = if line_idx == start.line { start.col } else { 0 };
            let c_end = if line_idx == end.line {
                (end.col + 1).min(row.cells.len())
            } else {
                row.cells.len()
            };
            let mut line_str = String::new();
            for cell in &row.cells[c_start.min(c_end)..c_end] {
                if !cell.is_wide_continuation() {
                    line_str.push(cell.ch);
                }
            }
            if !row.wrapped || line_idx == end.line {
                out.push_str(line_str.trim_end());
                if line_idx < end.line {
                    out.push('\n');
                }
            } else {
                out.push_str(&line_str);
            }
        }
        out
    }
}

/// Coalesced snapshot representation of terminal grid rows: `(wrapped, spans)`.
pub type SnapshotRows = Vec<(bool, Vec<super::block::StyledSpan>)>;

impl TerminalGrid {
    /// Exports `(wrapped, coalesced_spans)` for scrollback and visible screen rows.
    pub fn export_snapshot_rows(&self) -> (SnapshotRows, SnapshotRows) {
        let sb = self
            .scrollback
            .iter()
            .map(|r| (r.wrapped, grid_row_to_spans(r)))
            .collect();
        let sc = self
            .screen
            .iter()
            .map(|r| (r.wrapped, grid_row_to_spans(r)))
            .collect();
        (sb, sc)
    }

    /// Restores scrollback and visible screen rows from RLE-coalesced spans.
    pub fn hydrate_snapshot_rows(
        &mut self,
        scrollback: Vec<(bool, Vec<super::block::StyledSpan>)>,
        screen: Vec<(bool, Vec<super::block::StyledSpan>)>,
        cursor_row: usize,
        cursor_col: usize,
    ) {
        self.scrollback.clear();
        let skip = scrollback.len().saturating_sub(self.max_scrollback);
        for (wrapped, spans) in scrollback.into_iter().skip(skip) {
            self.scrollback
                .push_back(spans_to_grid_row(&spans, self.cols, wrapped));
        }

        let blank = Cell::default();
        self.screen.clear();
        for (wrapped, spans) in screen.into_iter().take(self.rows) {
            self.screen
                .push(spans_to_grid_row(&spans, self.cols, wrapped));
        }
        while self.screen.len() < self.rows {
            self.screen.push(GridRow::blank(self.cols, blank));
        }

        self.cursor_row = cursor_row.min(self.rows.saturating_sub(1));
        self.cursor_col = cursor_col.min(self.cols.saturating_sub(1));
        self.wrap_pending = false;
        self.generation = self.generation.wrapping_add(1);
    }
}

pub(crate) fn grid_row_to_spans(row: &GridRow) -> Vec<super::block::StyledSpan> {
    let mut end = row.cells.len();
    while end > 0 {
        let c = row.cells[end - 1];
        if c.ch == ' ' && c.style == super::style::TextStyle::default() && !c.is_wide_continuation()
        {
            end -= 1;
        } else {
            break;
        }
    }
    let mut spans: Vec<super::block::StyledSpan> = Vec::new();
    for cell in &row.cells[..end] {
        if cell.is_wide_continuation() {
            continue;
        }
        let s = super::style::TextStyle {
            fg: cell.style.fg,
            bg: cell.style.bg,
            flags: cell.style.flags.sgr_only(),
        };
        if let Some(last) = spans.last_mut()
            && last.style == s
        {
            last.text.push(cell.ch);
        } else {
            spans.push(super::block::StyledSpan {
                text: cell.ch.to_string(),
                style: s,
            });
        }
    }
    spans
}

fn spans_to_grid_row(spans: &[super::block::StyledSpan], cols: usize, wrapped: bool) -> GridRow {
    let mut row = GridRow::blank(cols, Cell::default());
    row.wrapped = wrapped;
    let mut col = 0usize;
    for span in spans {
        for ch in span.text.chars() {
            if col >= cols {
                break;
            }
            let width = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1);
            if width == 0 {
                continue;
            }
            let mut style = span.style;
            if width == 2 && col + 1 < cols {
                style.flags.set(super::style::CellFlags::WIDE_CHAR, true);
                row.cells[col] = Cell { ch, style };
                let mut cont = span.style;
                cont.flags
                    .set(super::style::CellFlags::WIDE_CONTINUATION, true);
                row.cells[col + 1] = Cell {
                    ch: ' ',
                    style: cont,
                };
                col += 2;
            } else {
                row.cells[col] = Cell { ch, style };
                col += 1;
            }
        }
    }
    row
}
