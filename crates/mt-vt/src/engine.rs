//! Unified VT/ANSI `TerminalEngine` driving primary grid, alt screen grid, and O(1) CommandBlocks.

use super::block::{CommandBlock, CommandStatus};
use super::grid::TerminalGrid;
use super::osc::percent_decode;
use super::style::TextStyle;
use mt_core::PaneMode;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Instant;
use vte::Parser;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OscPhase {
    Output,
    InPrompt,
    InCommandEcho,
    InExecution,
}

/// High-level semantic events emitted by `TerminalEngine` during PTY byte parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    DirChanged(PathBuf),
    TitleChanged(String),
    Notification(String),
    BlockCompleted {
        block_id: u64,
        history_row_id: Option<i64>,
        exit_code: i32,
    },
    AltScreenEntered,
    AltScreenExited,
    Bell,
}

/// Complete VT/ANSI terminal engine: primary grid + scrollback, alt screen, and OSC 133 blocks.
pub struct TerminalEngine {
    parser: Parser,
    pub(super) state: EngineState,
}

pub(super) struct EngineState {
    pub(super) blocks: VecDeque<CommandBlock>,
    pub(super) active_block_idx: Option<usize>,
    pub(super) primary_grid: TerminalGrid,
    pub(super) alt_grid: TerminalGrid,
    pub(super) alt_screen_active: bool,
    pub(super) mode: PaneMode,
    pub(super) current_dir: PathBuf,
    pub(super) current_git_branch: Option<String>,
    pub(super) title: Option<String>,
    pub(super) current_hyperlink: Option<String>,
    pub(super) osc_phase: OscPhase,
    pub(super) saw_osc133: bool,
    pub(super) style: TextStyle,
    pub(super) next_block_id: u64,
    pub(super) max_blocks: usize,
    pub(super) bell_count: u64,
    pub(super) last_output_at: Instant,
    pub(super) bytes_processed: u64,
    pub(super) pending_events: Vec<EngineEvent>,
}

impl TerminalEngine {
    pub fn new(
        initial_dir: PathBuf,
        cols: usize,
        rows: usize,
        max_blocks: usize,
        scrollback_lines: usize,
        mode: PaneMode,
    ) -> Self {
        Self {
            parser: Parser::new(),
            state: EngineState {
                blocks: VecDeque::new(),
                active_block_idx: None,
                primary_grid: TerminalGrid::new(cols, rows, scrollback_lines),
                alt_grid: TerminalGrid::new(cols, rows, 0),
                alt_screen_active: false,
                mode,
                current_dir: initial_dir,
                current_git_branch: None,
                title: None,
                current_hyperlink: None,
                osc_phase: OscPhase::Output,
                saw_osc133: false,
                style: TextStyle::default(),
                next_block_id: 1,
                max_blocks: max_blocks.max(10),
                bell_count: 0,
                last_output_at: Instant::now(),
                bytes_processed: 0,
                pending_events: Vec::new(),
            },
        }
    }

    #[inline]
    pub fn mode(&self) -> PaneMode {
        self.state.mode
    }

    pub fn set_mode(&mut self, mode: PaneMode) {
        self.state.mode = mode;
    }

    pub fn set_max_blocks(&mut self, max_blocks: usize) {
        self.state.max_blocks = max_blocks.max(10);
        self.state.trim_blocks();
    }

    /// Registers a newly submitted command from the Block Input Dock and returns its block ID.
    pub fn start_command_block(
        &mut self,
        command_text: String,
        history_row_id: Option<i64>,
    ) -> u64 {
        if let Some(prev) = self.state.active_block_mut()
            && prev.status.is_running()
        {
            prev.status = CommandStatus::Success(0);
            prev.duration_ms = Some(prev.started_at.elapsed().as_millis() as u64);
        }

        let id = self.state.next_block_id;
        self.state.next_block_id += 1;

        let block = CommandBlock::new(
            id,
            command_text,
            self.state.current_dir.clone(),
            self.state.current_git_branch.clone(),
            history_row_id,
        );
        self.state.blocks.push_back(block);
        self.state.active_block_idx = Some(self.state.blocks.len() - 1);
        self.state.trim_blocks();
        self.state.style.reset();

        self.state.osc_phase = if self.state.saw_osc133 {
            OscPhase::InCommandEcho
        } else {
            OscPhase::InExecution
        };
        id
    }

    /// Advances the VTE parser on raw PTY bytes and returns emitted semantic events.
    pub fn process_bytes(&mut self, bytes: &[u8]) -> Vec<EngineEvent> {
        if !bytes.is_empty() {
            self.state.last_output_at = Instant::now();
            self.state.bytes_processed =
                self.state.bytes_processed.wrapping_add(bytes.len() as u64);
        }
        self.parser.advance(&mut self.state, bytes);
        std::mem::take(&mut self.state.pending_events)
    }

    pub fn blocks(&self) -> &VecDeque<CommandBlock> {
        &self.state.blocks
    }

    pub fn blocks_mut(&mut self) -> &mut VecDeque<CommandBlock> {
        &mut self.state.blocks
    }

    pub fn clear_blocks(&mut self) {
        if let Some(idx) = self.state.active_block_idx
            && let Some(active) = self.state.blocks.get(idx).cloned()
        {
            self.state.blocks.clear();
            self.state.blocks.push_back(active);
            self.state.active_block_idx = Some(0);
        } else {
            self.state.blocks.clear();
            self.state.active_block_idx = None;
        }
    }

    pub fn active_block_id(&self) -> Option<u64> {
        self.state
            .active_block_idx
            .and_then(|idx| self.state.blocks.get(idx))
            .map(|b| b.id)
    }

    pub fn has_running_block(&self) -> bool {
        self.state
            .active_block_idx
            .and_then(|idx| self.state.blocks.get(idx))
            .is_some_and(|b| b.status.is_running())
    }

    pub fn current_dir(&self) -> &Path {
        &self.state.current_dir
    }

    pub fn current_git_branch(&self) -> Option<&str> {
        self.state.current_git_branch.as_deref()
    }

    pub fn title(&self) -> Option<&str> {
        self.state.title.as_deref()
    }

    pub fn last_output_at(&self) -> Instant {
        self.state.last_output_at
    }

    pub fn bytes_processed(&self) -> u64 {
        self.state.bytes_processed
    }

    pub fn bell_count(&self) -> u64 {
        self.state.bell_count
    }

    pub fn update_git_branch(&mut self, dir: &Path, block_id: Option<u64>, branch: Option<String>) {
        if self.state.current_dir == dir {
            self.state.current_git_branch = branch.clone();
        }
        if let Some(id) = block_id
            && let Some(block) = self.state.blocks.iter_mut().rev().find(|b| b.id == id)
        {
            block.git_branch = branch;
        }
    }

    #[inline]
    pub fn is_alt_screen(&self) -> bool {
        self.state.alt_screen_active
    }

    /// Returns whichever grid is currently active (Alt Screen when active, else Primary Screen).
    #[inline]
    pub fn active_grid(&self) -> &TerminalGrid {
        if self.state.alt_screen_active {
            &self.state.alt_grid
        } else {
            &self.state.primary_grid
        }
    }

    #[inline]
    pub fn active_grid_mut(&mut self) -> &mut TerminalGrid {
        if self.state.alt_screen_active {
            &mut self.state.alt_grid
        } else {
            &mut self.state.primary_grid
        }
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.state.primary_grid.resize(cols, rows);
        self.state.alt_grid.resize(cols, rows);
    }

    pub fn toggle_block_collapsed(&mut self, block_id: u64) {
        if let Some(b) = self
            .state
            .blocks
            .iter_mut()
            .rev()
            .find(|b| b.id == block_id)
        {
            b.is_collapsed = !b.is_collapsed;
        }
    }
}

impl EngineState {
    fn trim_blocks(&mut self) {
        while self.blocks.len() > self.max_blocks {
            if self.active_block_idx == Some(0) {
                break;
            }
            self.blocks.pop_front();
            if let Some(idx) = &mut self.active_block_idx {
                *idx = idx.saturating_sub(1);
            }
        }
    }

    #[inline]
    pub(super) fn active_block_mut(&mut self) -> Option<&mut CommandBlock> {
        let idx = self.active_block_idx?;
        self.blocks.get_mut(idx)
    }

    #[inline]
    pub(super) fn should_capture_block_output(&self) -> bool {
        match self.osc_phase {
            OscPhase::InPrompt | OscPhase::InCommandEcho => false,
            OscPhase::InExecution => true,
            OscPhase::Output => self.active_block_idx.is_some(),
        }
    }

    pub(super) fn handle_osc133(&mut self, params: &[&[u8]]) {
        if params.len() < 2 {
            return;
        }
        let kind = std::str::from_utf8(params[1]).unwrap_or("").trim();
        self.saw_osc133 = true;

        match kind {
            "A" => self.osc_phase = OscPhase::InPrompt,
            "B" => self.osc_phase = OscPhase::InCommandEcho,
            "C" => self.osc_phase = OscPhase::InExecution,
            "D" => {
                let code = params
                    .get(2)
                    .and_then(|raw| std::str::from_utf8(raw).ok())
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0);
                self.complete_active_block(code);
                self.osc_phase = OscPhase::Output;
            }
            _ => {}
        }
    }

    fn complete_active_block(&mut self, exit_code: i32) {
        if let Some(idx) = self.active_block_idx.take()
            && let Some(block) = self.blocks.get_mut(idx)
        {
            block.status = if exit_code == 0 {
                CommandStatus::Success(0)
            } else {
                CommandStatus::Error(exit_code)
            };
            block.duration_ms = Some(block.started_at.elapsed().as_millis() as u64);
            self.pending_events.push(EngineEvent::BlockCompleted {
                block_id: block.id,
                history_row_id: block.history_row_id,
                exit_code,
            });
        }
    }

    pub(super) fn handle_osc7(&mut self, raw_url: &[u8]) {
        let Ok(url_str) = std::str::from_utf8(raw_url) else {
            return;
        };
        let path_part = if let Some(rest) = url_str.strip_prefix("file://") {
            match rest.find('/') {
                Some(idx) => &rest[idx..],
                None => return,
            }
        } else {
            url_str
        };

        let decoded = percent_decode(path_part);
        let new_path = PathBuf::from(decoded);
        if new_path != self.current_dir && new_path.is_dir() {
            self.current_dir = new_path.clone();
            self.pending_events.push(EngineEvent::DirChanged(new_path));
        }
    }

    pub(super) fn handle_osc_title(&mut self, raw: &[u8]) {
        let Ok(title) = std::str::from_utf8(raw) else {
            return;
        };
        let trimmed = title.trim();
        if !trimmed.is_empty() && self.title.as_deref() != Some(trimmed) {
            self.title = Some(trimmed.to_string());
            self.pending_events
                .push(EngineEvent::TitleChanged(trimmed.to_string()));
        }
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
