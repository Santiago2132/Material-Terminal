//! UI-agnostic workspace state machine: Spaces, Tabs, Split PaneTree + Zoom,
//! live CLI agent/activity tracking, installed agent discovery, and session persistence.

pub mod agents;
pub mod model;
pub mod pane_meta;
pub mod pane_tree;
pub mod queries;
pub mod session;

pub use agents::{
    ActivityStatus, AgentEntry, AgentSortMode, InstalledAgent, discover_installed_agents,
    format_elapsed, infer_pane_status,
};
pub use model::{
    InspectorTab, OrderedSpaceRow, PaneMeta, SPACE_COLOR_COUNT, SpaceState, TabState,
    WorkspaceModel,
};
pub use pane_tree::{PaneNode, SplitAxis};
pub use queries::{compact_home_path, folder_display_name};
pub use session::{
    RestoredPaneSpec, SavedPane, SavedSession, SavedSpace, SavedTab, default_session_path,
    load_session, save_session,
};
