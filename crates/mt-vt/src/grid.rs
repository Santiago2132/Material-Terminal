//! Unified high-speed terminal cell grid with O(1) `VecDeque` scrollback ring buffer,
//! dirty-row tracking, selection extraction, and synchronized output (`CSI ?2026`).

use super::style::{Cell, CellFlags, TextStyle};
use std::collections::VecDeque;
use unicode_width::UnicodeWidthChar;

/// Cursor visual shape configured via `DECSCUSR` (`CSI Ps SP q`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorShape {
    #[default]
    Block,
    Underline,
    Beam,
}

/// Active terminal mouse tracking mode (`CSI ?1000/?1002/?1003 h/l`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseMode {
    #[default]
    None,
    Normal,
    ButtonEvent,
    AnyEvent,
}

/// Coordinate inside the combined `(scrollback + viewport)` coordinate space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GridPoint {
    pub line: usize,
    pub col: usize,
}

/// One logical terminal row with per-row dirty tracking for cached GPU text shaping.
#[derive(Debug, Clone)]
pub struct GridRow {
    pub cells: Vec<Cell>,
    pub dirty: bool,
    pub wrapped: bool,
    pub generation: u64,
}

impl GridRow {
    pub fn blank(cols: usize, fill: Cell) -> Self {
        Self {
            cells: vec![fill; cols],
            dirty: true,
            wrapped: false,
            generation: 1,
        }
    }

    #[inline]
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.generation = self.generation.wrapping_add(1);
    }
}

/// Terminal screen buffer supporting both Primary (with scrollback) and Alternate screens.
#[derive(Debug, Clone)]
pub struct TerminalGrid {
    pub(super) cols: usize,
    pub(super) rows: usize,
    pub(super) max_scrollback: usize,
    pub(super) scrollback: VecDeque<GridRow>,
    pub(super) screen: Vec<GridRow>,
    pub(super) cursor_row: usize,
    pub(super) cursor_col: usize,
    pub(super) saved_cursor: (usize, usize, TextStyle),
    pub(super) scroll_top: usize,
    pub(super) scroll_bottom: usize,
    pub(super) wrap_pending: bool,
    pub(super) style: TextStyle,
    pub cursor_visible: bool,
    pub cursor_shape: CursorShape,
    pub application_cursor_keys: bool,
    pub bracketed_paste: bool,
    pub mouse_mode: MouseMode,
    pub mouse_sgr: bool,
    pub focus_events: bool,
    pub sync_output: bool,
    /// Monotonic generation bumped when visible content changes (paused during `CSI ?2026h`).
    pub generation: u64,
    pending_sync_dirty: bool,
}

impl TerminalGrid {
    pub fn new(cols: usize, rows: usize, max_scrollback: usize) -> Self {
        let cols = cols.max(10);
        let rows = rows.max(4);
        let blank = Cell::default();
        let screen = (0..rows).map(|_| GridRow::blank(cols, blank)).collect();
        Self {
            cols,
            rows,
            max_scrollback,
            scrollback: VecDeque::new(),
            screen,
            cursor_row: 0,
            cursor_col: 0,
            saved_cursor: (0, 0, TextStyle::default()),
            scroll_top: 0,
            scroll_bottom: rows - 1,
            wrap_pending: false,
            style: TextStyle::default(),
            cursor_visible: true,
            cursor_shape: CursorShape::Block,
            application_cursor_keys: false,
            bracketed_paste: false,
            mouse_mode: MouseMode::None,
            mouse_sgr: false,
            focus_events: false,
            sync_output: false,
            generation: 1,
            pending_sync_dirty: false,
        }
    }

    pub fn reset(&mut self, cols: usize, rows: usize) {
        let max_sb = self.max_scrollback;
        *self = Self::new(cols, rows, max_sb);
    }

    #[inline]
    pub fn cols(&self) -> usize {
        self.cols
    }

    #[inline]
    pub fn rows(&self) -> usize {
        self.rows
    }

    #[inline]
    pub fn scrollback_len(&self) -> usize {
        self.scrollback.len()
    }

    #[inline]
    pub fn total_lines(&self) -> usize {
        self.scrollback.len() + self.rows
    }

    #[inline]
    pub fn cursor(&self) -> (usize, usize) {
        (self.cursor_row, self.cursor_col)
    }

    #[inline]
    pub fn row_cells(&self, row: usize) -> &[Cell] {
        &self.screen[row].cells
    }

    #[inline]
    pub fn viewport_row(&self, row: usize) -> &GridRow {
        &self.screen[row]
    }

    /// Returns a row by absolute index across `[0..scrollback.len() + rows)`.
    #[inline]
    pub fn absolute_row(&self, abs_line: usize) -> Option<&GridRow> {
        let sb = self.scrollback.len();
        if abs_line < sb {
            self.scrollback.get(abs_line)
        } else {
            self.screen.get(abs_line - sb)
        }
    }

    /// Clears dirty flags after the GPU renderer has consumed the current frame.
    pub fn clear_dirty_flags(&mut self) {
        for row in &mut self.screen {
            row.dirty = false;
        }
    }

    #[inline]
    pub(super) fn bump_generation(&mut self) {
        if self.sync_output {
            self.pending_sync_dirty = true;
        } else {
            self.generation = self.generation.wrapping_add(1);
        }
    }

    pub(super) fn set_sync_output(&mut self, enabled: bool) {
        if self.sync_output && !enabled && self.pending_sync_dirty {
            self.pending_sync_dirty = false;
            self.generation = self.generation.wrapping_add(1);
        }
        self.sync_output = enabled;
    }

    pub fn resize(&mut self, new_cols: usize, new_rows: usize) {
        let new_cols = new_cols.max(10);
        let new_rows = new_rows.max(4);
        if new_cols == self.cols && new_rows == self.rows {
            return;
        }
        let blank = Cell::default();
        let mut next = Vec::with_capacity(new_rows);
        for r in 0..new_rows {
            let mut row = GridRow::blank(new_cols, blank);
            if let Some(old) = self.screen.get(r) {
                let copy = old.cells.len().min(new_cols);
                row.cells[..copy].copy_from_slice(&old.cells[..copy]);
                row.wrapped = old.wrapped;
            }
            next.push(row);
        }
        self.screen = next;
        self.cols = new_cols;
        self.rows = new_rows;
        self.cursor_row = self.cursor_row.min(new_rows - 1);
        self.cursor_col = self.cursor_col.min(new_cols - 1);
        self.scroll_top = 0;
        self.scroll_bottom = new_rows - 1;
        self.wrap_pending = false;
        self.bump_generation();
    }

    #[inline]
    pub(super) fn blank_cell(&self) -> Cell {
        Cell {
            ch: ' ',
            style: TextStyle {
                bg: self.style.bg,
                ..TextStyle::default()
            },
        }
    }

    pub fn print_char(&mut self, ch: char) {
        if ch.is_control() {
            return;
        }
        let width = ch.width().unwrap_or(1);
        if width == 0 {
            return;
        }
        if self.wrap_pending || (width == 2 && self.cursor_col + 1 >= self.cols) {
            if let Some(row) = self.screen.get_mut(self.cursor_row) {
                row.wrapped = true;
            }
            self.wrap_pending = false;
            self.cursor_col = 0;
            self.line_feed();
        }
        let mut style = self.style;
        style.flags.set(CellFlags::WIDE_CHAR, width == 2);
        style.flags.set(CellFlags::WIDE_CONTINUATION, false);

        if let Some(row) = self.screen.get_mut(self.cursor_row) {
            if self.cursor_col < row.cells.len() {
                row.cells[self.cursor_col] = Cell { ch, style };
            }
            if width == 2 && self.cursor_col + 1 < row.cells.len() {
                let mut cont_style = self.style;
                cont_style.flags.set(CellFlags::WIDE_CHAR, false);
                cont_style.flags.set(CellFlags::WIDE_CONTINUATION, true);
                row.cells[self.cursor_col + 1] = Cell {
                    ch: ' ',
                    style: cont_style,
                };
            }
            row.mark_dirty();
        }

        if self.cursor_col + width >= self.cols {
            self.wrap_pending = true;
        } else {
            self.cursor_col += width;
        }
        self.bump_generation();
    }

    pub fn execute(&mut self, byte: u8) {
        match byte {
            b'\r' => {
                self.cursor_col = 0;
                self.wrap_pending = false;
            }
            b'\n' | 0x0b | 0x0c => {
                self.wrap_pending = false;
                self.line_feed();
            }
            0x08 => {
                self.wrap_pending = false;
                self.cursor_col = self.cursor_col.saturating_sub(1);
            }
            b'\t' => {
                self.wrap_pending = false;
                let next_tab = ((self.cursor_col / 8) + 1) * 8;
                self.cursor_col = next_tab.min(self.cols - 1);
            }
            _ => {}
        }
        self.bump_generation();
    }

    pub(super) fn line_feed(&mut self) {
        if self.cursor_row == self.scroll_bottom {
            self.scroll_up_region(1);
        } else if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
        }
    }

    pub(super) fn reverse_index(&mut self) {
        self.wrap_pending = false;
        if self.cursor_row == self.scroll_top {
            self.scroll_down_region(1);
        } else if self.cursor_row > 0 {
            self.cursor_row -= 1;
        }
    }
}
