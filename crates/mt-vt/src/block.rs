//! Structured CommandBlock data model with O(1) `VecDeque` line ring buffer and generation tags.

use super::style::{Cell, TextStyle};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Instant;

const MAX_LINES_PER_BLOCK: usize = 8000;

/// Lifecycle state of an executed command block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandStatus {
    Running,
    Success(i32),
    Error(i32),
}

impl CommandStatus {
    pub fn is_running(self) -> bool {
        matches!(self, Self::Running)
    }

    pub fn exit_code(self) -> Option<i32> {
        match self {
            Self::Running => None,
            Self::Success(c) | Self::Error(c) => Some(c),
        }
    }
}

/// Coalesced ANSI-styled span for fast GPU text rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledSpan {
    pub text: String,
    pub style: TextStyle,
}

/// Single logical output line using packed 16-byte `Cell`s.
#[derive(Debug, Clone, Default)]
pub struct OutputLine {
    cells: Vec<Cell>,
    cursor: usize,
    pub generation: u64,
}

impl OutputLine {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    #[inline]
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    #[inline]
    pub fn write_char(&mut self, ch: char, style: TextStyle) {
        if self.cursor < self.cells.len() {
            self.cells[self.cursor] = Cell { ch, style };
        } else {
            if self.cells.len() < self.cursor {
                self.cells.resize(self.cursor, Cell::default());
            }
            self.cells.push(Cell { ch, style });
        }
        self.cursor += 1;
        self.generation = self.generation.wrapping_add(1);
    }

    #[inline]
    pub fn carriage_return(&mut self) {
        self.cursor = 0;
    }

    #[inline]
    pub fn backspace(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn tab(&mut self, style: TextStyle) {
        let next = ((self.cursor / 8) + 1) * 8;
        while self.cursor < next {
            self.write_char(' ', style);
        }
    }

    #[inline]
    pub fn set_col(&mut self, col: usize) {
        self.cursor = col;
    }

    pub fn erase_in_line(&mut self, mode: u16) {
        match mode {
            0 => {
                if self.cursor < self.cells.len() {
                    self.cells.truncate(self.cursor);
                }
            }
            1 => {
                let end = (self.cursor + 1).min(self.cells.len());
                self.cells[..end].fill(Cell::default());
            }
            2 => {
                self.cells.clear();
                self.cursor = 0;
            }
            _ => return,
        }
        self.generation = self.generation.wrapping_add(1);
    }

    /// Coalesces adjacent cells sharing identical SGR style into renderable spans.
    pub fn spans(&self) -> Vec<StyledSpan> {
        if self.cells.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(4);
        let mut cur_style = self.cells[0].style;
        let mut cur_text = String::with_capacity(self.cells.len());
        for cell in &self.cells {
            if !cell.style.sgr_eq(cur_style) {
                if !cur_text.is_empty() {
                    out.push(StyledSpan {
                        text: std::mem::take(&mut cur_text),
                        style: cur_style,
                    });
                }
                cur_style = cell.style;
            }
            cur_text.push(cell.ch);
        }
        if !cur_text.is_empty() {
            out.push(StyledSpan {
                text: cur_text,
                style: cur_style,
            });
        }
        out
    }

    pub fn plain_text(&self) -> String {
        let mut s = String::with_capacity(self.cells.len());
        for c in &self.cells {
            s.push(c.ch);
        }
        s
    }

    pub fn contains_ascii_case_insensitive(&self, needle_lower: &str) -> bool {
        if needle_lower.is_empty() {
            return true;
        }
        self.plain_text()
            .to_ascii_lowercase()
            .contains(needle_lower)
    }
}

/// Structured command card with O(1) line ring-buffer eviction and cache invalidation tag.
#[derive(Debug, Clone)]
pub struct CommandBlock {
    pub id: u64,
    pub working_dir: PathBuf,
    pub git_branch: Option<String>,
    pub command_text: String,
    pub output_lines: VecDeque<OutputLine>,
    pub status: CommandStatus,
    pub started_at: Instant,
    pub duration_ms: Option<u64>,
    pub is_collapsed: bool,
    pub history_row_id: Option<i64>,
    /// Incremented whenever output changes so GPU views cache shaped text safely.
    pub content_generation: u64,
    pub(crate) active_line_idx: usize,
}

impl CommandBlock {
    pub fn new(
        id: u64,
        command_text: String,
        working_dir: PathBuf,
        git_branch: Option<String>,
        history_row_id: Option<i64>,
    ) -> Self {
        let mut lines = VecDeque::with_capacity(16);
        lines.push_back(OutputLine::default());
        Self {
            id,
            working_dir,
            git_branch,
            command_text,
            output_lines: lines,
            status: CommandStatus::Running,
            started_at: Instant::now(),
            duration_ms: None,
            is_collapsed: false,
            history_row_id,
            content_generation: 1,
            active_line_idx: 0,
        }
    }

    #[inline]
    pub(crate) fn current_line_mut(&mut self) -> &mut OutputLine {
        if self.output_lines.is_empty() {
            self.output_lines.push_back(OutputLine::default());
            self.active_line_idx = 0;
        }
        if self.active_line_idx >= self.output_lines.len() {
            self.active_line_idx = self.output_lines.len() - 1;
        }
        &mut self.output_lines[self.active_line_idx]
    }

    #[inline]
    pub(crate) fn push_char(&mut self, ch: char, style: TextStyle) {
        if ch.is_control() {
            return;
        }
        self.current_line_mut().write_char(ch, style);
        self.content_generation = self.content_generation.wrapping_add(1);
    }

    #[inline]
    pub(crate) fn newline(&mut self) {
        if self.output_lines.len() >= MAX_LINES_PER_BLOCK {
            self.output_lines.pop_front();
            self.active_line_idx = self.active_line_idx.saturating_sub(1);
        }
        self.output_lines.push_back(OutputLine::default());
        self.active_line_idx = self.output_lines.len() - 1;
        self.content_generation = self.content_generation.wrapping_add(1);
    }

    /// Computes trimmed plain-text output on demand (only call on user copy/export!).
    pub fn plain_output_text(&self) -> String {
        let len = self.visible_line_count();
        let mut out = String::with_capacity(len * 40);
        for (i, line) in self.output_lines.iter().take(len).enumerate() {
            if i > 0 {
                out.push('\n');
            }
            for cell in line.cells() {
                out.push(cell.ch);
            }
        }
        out
    }

    #[inline]
    pub fn visible_line_count(&self) -> usize {
        let mut len = self.output_lines.len();
        while len > 0 && self.output_lines[len - 1].is_empty() {
            len -= 1;
        }
        len
    }

    #[inline]
    pub fn has_output(&self) -> bool {
        self.visible_line_count() > 0
    }

    pub fn matches_query(&self, lower_query: &str) -> bool {
        if lower_query.is_empty() {
            return false;
        }
        if self.command_text.to_ascii_lowercase().contains(lower_query) {
            return true;
        }
        let len = self.visible_line_count();
        for line in self.output_lines.iter().take(len) {
            if line.contains_ascii_case_insensitive(lower_query) {
                return true;
            }
        }
        false
    }

    pub fn formatted_duration(&self) -> String {
        let ms = match self.duration_ms {
            Some(ms) => ms,
            None => self.started_at.elapsed().as_millis() as u64,
        };
        if ms < 1000 {
            format!("{ms}ms")
        } else if ms < 60_000 {
            format!("{:.1}s", ms as f64 / 1000.0)
        } else {
            let mins = ms / 60_000;
            let secs = (ms % 60_000) / 1000;
            format!("{mins}m {secs}s")
        }
    }
}
