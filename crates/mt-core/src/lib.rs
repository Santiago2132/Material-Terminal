//! UI-agnostic configuration, Material Tonal Craft theme system, and fail-safe hot-reload.

pub mod custom_themes;
pub mod palette;
pub mod schema;
pub mod themes_dark;
pub mod themes_extra;
pub mod watcher;

pub use custom_themes::{CustomThemeFile, load_custom_themes_from};
pub use palette::{BuiltinTheme, Rgb, ThemeAppearance, ThemeTokens};
pub use schema::{
    AppConfig, FontConfig, KeybindingsConfig, PaneMode, SessionConfig, ShellConfig, WindowConfig,
    default_config_path, default_data_dir, default_themes_dir,
};
pub use watcher::{ConfigEvent, ConfigManager};

/// Canonical application directory slug under XDG config/data roots.
pub const APP_SLUG: &str = "material-terminal";
