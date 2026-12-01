//! Region scrolling, ESC dispatch, and plain-text selection extraction for `TerminalGrid`.

use super::grid::{GridPoint, TerminalGrid};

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
