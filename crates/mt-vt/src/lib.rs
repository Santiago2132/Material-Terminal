//! High-performance UI-agnostic VT/ANSI terminal emulator supporting hybrid Block Mode,
//! Direct Stream Mode with scrollback, and full Alternate Screen TUI rendering.

pub mod block;
pub mod engine;
mod engine_perform;
pub mod engine_snapshot;
pub mod grid;
pub mod grid_csi;
mod grid_ops;
pub mod input;
pub mod osc;
pub mod style;

pub use block::{CommandBlock, CommandStatus, OutputLine, StyledSpan};
pub use engine::{EngineEvent, TerminalEngine};
pub use engine_snapshot::{BlockSnapshotData, EngineSnapshotData};
pub use grid::{CursorShape, GridPoint, GridRow, MouseMode, TerminalGrid};
pub use input::{
    MouseButton, MouseEventKind, TermKey, TermModifiers, encode_mouse_sgr, encode_term_key,
};
pub use style::{Cell, CellFlags, TermColor, TextStyle, apply_sgr_params, indexed_color_to_rgb};
