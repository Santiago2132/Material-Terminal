//! Lossless snapshot export & hydration for `TerminalEngine`, preserving ANSI TrueColor
//! CommandBlocks and primary grid scrollback without serializing ephemeral alt-screen TUIs.

use super::block::{CommandBlock, CommandStatus, OutputLine, StyledSpan};
use super::engine::TerminalEngine;
use mt_core::PaneMode;
use std::collections::VecDeque;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::Instant;

/// Serializable snapshot of a single `CommandBlock` using coalesced ANSI `StyledSpan` lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSnapshotData {
    pub command_text: String,
    pub working_dir: PathBuf,
    pub git_branch: Option<String>,
    pub exit_code: Option<i32>,
    pub interrupted: bool,
    pub duration_ms: u64,
    pub is_collapsed: bool,
    pub lines: Vec<Vec<StyledSpan>>,
}

/// Complete visual & semantic state of a terminal pane suitable for compressed disk persistence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSnapshotData {
    pub cols: usize,
    pub rows: usize,
    pub mode: PaneMode,
    pub current_dir: PathBuf,
    pub current_git_branch: Option<String>,
    pub title: Option<String>,
    pub blocks: Vec<BlockSnapshotData>,
    pub scrollback: Vec<(bool, Vec<StyledSpan>)>,
    pub screen: Vec<(bool, Vec<StyledSpan>)>,
    pub cursor_row: usize,
    pub cursor_col: usize,
}

impl TerminalEngine {
    /// Fast O(1) change fingerprint for dirty-only incremental checkpoints.
    pub fn snapshot_fingerprint(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.state.bytes_processed.hash(&mut h);
        self.state.blocks.len().hash(&mut h);
        self.state.primary_grid.generation.hash(&mut h);
        self.state.current_dir.hash(&mut h);
        self.state.title.hash(&mut h);
        (self.state.mode as u8).hash(&mut h);
        if let Some(last) = self.state.blocks.back() {
            last.id.hash(&mut h);
            last.content_generation.hash(&mut h);
            last.is_collapsed.hash(&mut h);
        }
        h.finish()
    }

    /// Exports all completed/running CommandBlocks and primary grid scrollback + screen.
    pub fn export_snapshot_data(&self) -> EngineSnapshotData {
        let blocks = self
            .state
            .blocks
            .iter()
            .map(|b| {
                let vis = b.visible_line_count();
                let lines = b.output_lines.iter().take(vis).map(|l| l.spans()).collect();
                let (exit_code, interrupted) = match b.status {
                    CommandStatus::Success(c) | CommandStatus::Error(c) => (Some(c), false),
                    CommandStatus::Running => (None, true),
                };
                let duration_ms = b
                    .duration_ms
                    .unwrap_or_else(|| b.started_at.elapsed().as_millis() as u64);
                BlockSnapshotData {
                    command_text: b.command_text.clone(),
                    working_dir: b.working_dir.clone(),
                    git_branch: b.git_branch.clone(),
                    exit_code,
                    interrupted,
                    duration_ms,
                    is_collapsed: b.is_collapsed,
                    lines,
                }
            })
            .collect();

        let (scrollback, screen) = self.state.primary_grid.export_snapshot_rows();
        let (cursor_row, cursor_col) = self.state.primary_grid.cursor();

        EngineSnapshotData {
            cols: self.state.primary_grid.cols(),
            rows: self.state.primary_grid.rows(),
            mode: self.state.mode,
            current_dir: self.state.current_dir.clone(),
            current_git_branch: self.state.current_git_branch.clone(),
            title: self.state.title.clone(),
            blocks,
            scrollback,
            screen,
            cursor_row,
            cursor_col,
        }
    }

    /// Hydrates a fresh `TerminalEngine` from a disk snapshot, preserving ANSI styling
    /// and marking previously-running blocks as cleanly interrupted.
    pub fn hydrate_from_snapshot(&mut self, data: EngineSnapshotData) {
        self.state.mode = data.mode;
        if data.current_dir.is_dir() {
            self.state.current_dir = data.current_dir;
        }
        self.state.current_git_branch = data.current_git_branch;
        self.state.title = data.title;
        self.state.blocks.clear();
        self.state.active_block_idx = None;

        for blk in data.blocks {
            let id = self.state.next_block_id;
            self.state.next_block_id += 1;

            let mut output_lines = VecDeque::with_capacity(blk.lines.len().max(1));
            for spans in blk.lines {
                let mut line = OutputLine::default();
                for span in spans {
                    for ch in span.text.chars() {
                        line.write_char(ch, span.style);
                    }
                }
                output_lines.push_back(line);
            }
            if output_lines.is_empty() {
                output_lines.push_back(OutputLine::default());
            }

            let status = match blk.exit_code {
                Some(0) => CommandStatus::Success(0),
                Some(code) => CommandStatus::Error(code),
                None if blk.interrupted => CommandStatus::Error(130),
                None => CommandStatus::Success(0),
            };

            let active_line_idx = output_lines.len().saturating_sub(1);
            self.state.blocks.push_back(CommandBlock {
                id,
                working_dir: blk.working_dir,
                git_branch: blk.git_branch,
                command_text: blk.command_text,
                output_lines,
                status,
                started_at: Instant::now(),
                duration_ms: Some(blk.duration_ms),
                is_collapsed: blk.is_collapsed,
                history_row_id: None,
                content_generation: 1,
                active_line_idx,
            });
        }
        while self.state.blocks.len() > self.state.max_blocks {
            self.state.blocks.pop_front();
        }

        self.state.primary_grid.hydrate_snapshot_rows(
            data.scrollback,
            data.screen,
            data.cursor_row,
            data.cursor_col,
        );
    }
}
