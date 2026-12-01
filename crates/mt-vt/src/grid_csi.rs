//! CSI sequence dispatch for `TerminalGrid`, including Synchronized Output (`?2026`),
//! SGR Mouse tracking (`?1000/?1002/?1003/?1006`), focus events (`?1004`), and `DECSCUSR`.

use super::grid::{CursorShape, MouseMode, TerminalGrid};
use super::style::apply_sgr_params;
use vte::Params;

impl TerminalGrid {
    pub fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], action: char) {
        let p = |idx: usize, default: usize| -> usize {
            params
                .iter()
                .nth(idx)
                .and_then(|s| s.first().copied())
                .map(|v| if v == 0 { default } else { v as usize })
                .unwrap_or(default)
        };
        let p_zero = |idx: usize| -> usize {
            params
                .iter()
                .nth(idx)
                .and_then(|s| s.first().copied())
                .unwrap_or(0) as usize
        };

        // DECSCUSR cursor shape (`CSI Ps SP q`)
        if intermediates == *b" " && action == 'q' {
            self.cursor_shape = match p_zero(0) {
                0..=2 => CursorShape::Block,
                3..=4 => CursorShape::Underline,
                5..=6 => CursorShape::Beam,
                _ => CursorShape::Block,
            };
            self.bump_generation();
            return;
        }

        // DEC Private Modes (`CSI ? ... h/l`)
        if intermediates == *b"?" {
            let set = action == 'h';
            if action == 'h' || action == 'l' {
                for sub in params.iter() {
                    match sub.first().copied().unwrap_or(0) {
                        1 => self.application_cursor_keys = set,
                        25 => self.cursor_visible = set,
                        1000 => {
                            self.mouse_mode = if set {
                                MouseMode::Normal
                            } else {
                                MouseMode::None
                            };
                        }
                        1002 => {
                            self.mouse_mode = if set {
                                MouseMode::ButtonEvent
                            } else {
                                MouseMode::None
                            };
                        }
                        1003 => {
                            self.mouse_mode = if set {
                                MouseMode::AnyEvent
                            } else {
                                MouseMode::None
                            };
                        }
                        1004 => self.focus_events = set,
                        1006 => self.mouse_sgr = set,
                        2004 => self.bracketed_paste = set,
                        2026 => self.set_sync_output(set),
                        _ => {}
                    }
                }
            }
            return;
        }

        if !intermediates.is_empty() {
            return;
        }

        match action {
            'H' | 'f' => {
                self.cursor_row = p(0, 1).saturating_sub(1).min(self.rows - 1);
                self.cursor_col = p(1, 1).saturating_sub(1).min(self.cols - 1);
                self.wrap_pending = false;
            }
            'A' => {
                self.cursor_row = self.cursor_row.saturating_sub(p(0, 1)).max(self.scroll_top);
                self.wrap_pending = false;
            }
            'B' => {
                self.cursor_row = (self.cursor_row + p(0, 1)).min(self.scroll_bottom);
                self.wrap_pending = false;
            }
            'C' => {
                self.cursor_col = (self.cursor_col + p(0, 1)).min(self.cols - 1);
                self.wrap_pending = false;
            }
            'D' => {
                self.cursor_col = self.cursor_col.saturating_sub(p(0, 1));
                self.wrap_pending = false;
            }
            'E' => {
                self.cursor_row = (self.cursor_row + p(0, 1)).min(self.scroll_bottom);
                self.cursor_col = 0;
                self.wrap_pending = false;
            }
            'F' => {
                self.cursor_row = self.cursor_row.saturating_sub(p(0, 1)).max(self.scroll_top);
                self.cursor_col = 0;
                self.wrap_pending = false;
            }
            'G' => {
                self.cursor_col = p(0, 1).saturating_sub(1).min(self.cols - 1);
                self.wrap_pending = false;
            }
            'd' => {
                self.cursor_row = p(0, 1).saturating_sub(1).min(self.rows - 1);
                self.wrap_pending = false;
            }
            'J' => self.erase_display(p_zero(0)),
            'K' => self.erase_line(p_zero(0)),
            'L' => {
                if self.cursor_row >= self.scroll_top && self.cursor_row <= self.scroll_bottom {
                    let saved_top = self.scroll_top;
                    self.scroll_top = self.cursor_row;
                    self.scroll_down_region(p(0, 1));
                    self.scroll_top = saved_top;
                }
            }
            'M' => {
                if self.cursor_row >= self.scroll_top && self.cursor_row <= self.scroll_bottom {
                    let saved_top = self.scroll_top;
                    self.scroll_top = self.cursor_row;
                    self.scroll_up_region(p(0, 1));
                    self.scroll_top = saved_top;
                }
            }
            'P' => {
                let count = p(0, 1).min(self.cols - self.cursor_col);
                let blank = self.blank_cell();
                if let Some(row) = self.screen.get_mut(self.cursor_row) {
                    let dst = self.cursor_col;
                    let end = row.cells.len();
                    if dst + count < end {
                        row.cells.copy_within((dst + count)..end, dst);
                    }
                    row.cells[(end - count)..end].fill(blank);
                    row.mark_dirty();
                }
            }
            '@' => {
                let count = p(0, 1).min(self.cols - self.cursor_col);
                let blank = self.blank_cell();
                if let Some(row) = self.screen.get_mut(self.cursor_row) {
                    let dst = self.cursor_col;
                    let end = row.cells.len();
                    if dst + count < end {
                        row.cells.copy_within(dst..(end - count), dst + count);
                    }
                    row.cells[dst..(dst + count)].fill(blank);
                    row.mark_dirty();
                }
            }
            'X' => {
                let count = p(0, 1).min(self.cols - self.cursor_col);
                let blank = self.blank_cell();
                if let Some(row) = self.screen.get_mut(self.cursor_row) {
                    let start = self.cursor_col;
                    row.cells[start..(start + count)].fill(blank);
                    row.mark_dirty();
                }
            }
            'S' => self.scroll_up_region(p(0, 1)),
            'T' => self.scroll_down_region(p(0, 1)),
            'r' => {
                let top = p(0, 1).saturating_sub(1).min(self.rows - 1);
                let bottom = p(1, self.rows).saturating_sub(1).min(self.rows - 1);
                if top < bottom {
                    self.scroll_top = top;
                    self.scroll_bottom = bottom;
                } else {
                    self.scroll_top = 0;
                    self.scroll_bottom = self.rows - 1;
                }
                self.cursor_row = 0;
                self.cursor_col = 0;
                self.wrap_pending = false;
            }
            's' => self.saved_cursor = (self.cursor_row, self.cursor_col, self.style),
            'u' => {
                self.cursor_row = self.saved_cursor.0.min(self.rows - 1);
                self.cursor_col = self.saved_cursor.1.min(self.cols - 1);
                self.style = self.saved_cursor.2;
                self.wrap_pending = false;
            }
            'm' => apply_sgr_params(&mut self.style, params),
            _ => {}
        }
        self.bump_generation();
    }

    fn erase_display(&mut self, mode: usize) {
        let blank = self.blank_cell();
        match mode {
            0 => {
                if let Some(row) = self.screen.get_mut(self.cursor_row) {
                    row.cells[self.cursor_col..].fill(blank);
                    row.mark_dirty();
                }
                for row in &mut self.screen[(self.cursor_row + 1)..self.rows] {
                    row.cells.fill(blank);
                    row.wrapped = false;
                    row.mark_dirty();
                }
            }
            1 => {
                for row in &mut self.screen[..self.cursor_row] {
                    row.cells.fill(blank);
                    row.wrapped = false;
                    row.mark_dirty();
                }
                if let Some(row) = self.screen.get_mut(self.cursor_row) {
                    let end = (self.cursor_col + 1).min(row.cells.len());
                    row.cells[..end].fill(blank);
                    row.mark_dirty();
                }
            }
            2 | 3 => {
                for row in &mut self.screen {
                    row.cells.fill(blank);
                    row.wrapped = false;
                    row.mark_dirty();
                }
                if mode == 3 {
                    self.scrollback.clear();
                }
            }
            _ => {}
        }
    }

    fn erase_line(&mut self, mode: usize) {
        let blank = self.blank_cell();
        let Some(row) = self.screen.get_mut(self.cursor_row) else {
            return;
        };
        match mode {
            0 => row.cells[self.cursor_col..].fill(blank),
            1 => {
                let end = (self.cursor_col + 1).min(row.cells.len());
                row.cells[..end].fill(blank);
            }
            2 => row.cells.fill(blank),
            _ => return,
        }
        row.mark_dirty();
    }
}
