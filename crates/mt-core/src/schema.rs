//! TOML configuration schema, validation, and canonical OS path resolution.

use super::APP_SLUG;
use super::custom_themes::load_custom_themes_from;
use super::palette::{BuiltinTheme, ThemeTokens};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Default display mode for a terminal pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaneMode {
    /// Material Command Block cards + floating multiline input dock (auto-switches to Alt Screen for TUIs).
    #[default]
    Blocks,
    /// Direct classic terminal cell grid stream with scrollback ring buffer.
    Stream,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontConfig {
    pub family: String,
    pub ui_family: String,
    pub size: f32,
    pub ui_size: f32,
    pub line_height: f32,
    pub ligatures: bool,
}

/// Returns the recommended native UI font family for the current operating system.
pub fn default_ui_font_family() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        ".SystemUIFont"
    }
    #[cfg(target_os = "windows")]
    {
        "Segoe UI"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        "Inter"
    }
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: "JetBrains Mono".to_string(),
            ui_family: default_ui_font_family().to_string(),
            size: 13.0,
            ui_size: 12.5,
            line_height: 1.38,
            ligatures: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub opacity: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub block_spacing: f32,
    pub corner_radius: f32,
    pub ambient_glow: bool,
    pub default_pane_mode: PaneMode,
    pub sidebar_visible: bool,
    pub sidebar_width: f32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            padding_x: 14.0,
            padding_y: 12.0,
            block_spacing: 10.0,
            corner_radius: 10.0,
            ambient_glow: false,
            default_pane_mode: PaneMode::Blocks,
            sidebar_visible: true,
            sidebar_width: 256.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellConfig {
    pub program: Option<String>,
    pub args: Vec<String>,
    pub enable_osc133_hooks: bool,
    pub max_blocks: usize,
    pub scrollback_lines: usize,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            program: None,
            args: Vec::new(),
            enable_osc133_hooks: true,
            max_blocks: 500,
            scrollback_lines: 10_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeybindingsConfig {
    pub new_tab: String,
    pub close_tab: String,
    pub split_vertical: String,
    pub split_horizontal: String,
    pub command_palette: String,
    pub search: String,
    pub clear_blocks: String,
    pub open_config: String,
    pub toggle_sidebar: String,
    pub toggle_files: String,
    pub toggle_changes: String,
    pub zoom_pane: String,
    pub toggle_mode: String,
    pub new_space: String,
}

impl Default for KeybindingsConfig {
    fn default() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self {
                new_tab: "Cmd+T".to_string(),
                close_tab: "Cmd+W".to_string(),
                split_vertical: "Cmd+D".to_string(),
                split_horizontal: "Cmd+Shift+D".to_string(),
                command_palette: "Cmd+K".to_string(),
                search: "Cmd+F".to_string(),
                clear_blocks: "Cmd+L".to_string(),
                open_config: "Cmd+,".to_string(),
                toggle_sidebar: "Cmd+B".to_string(),
                toggle_files: "Cmd+Shift+E".to_string(),
                toggle_changes: "Cmd+Shift+G".to_string(),
                zoom_pane: "Cmd+Shift+Enter".to_string(),
                toggle_mode: "Cmd+Shift+M".to_string(),
                new_space: "Cmd+Shift+N".to_string(),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self {
                new_tab: "Ctrl+Shift+T".to_string(),
                close_tab: "Ctrl+Shift+W".to_string(),
                split_vertical: "Ctrl+Shift+D".to_string(),
                split_horizontal: "Ctrl+Shift+E".to_string(),
                command_palette: "Ctrl+Shift+P".to_string(),
                search: "Ctrl+Shift+F".to_string(),
                clear_blocks: "Ctrl+Shift+L".to_string(),
                open_config: "Ctrl+,".to_string(),
                toggle_sidebar: "Ctrl+Shift+B".to_string(),
                toggle_files: "Ctrl+Alt+E".to_string(),
                toggle_changes: "Ctrl+Alt+G".to_string(),
                zoom_pane: "Ctrl+Shift+Enter".to_string(),
                toggle_mode: "Ctrl+Shift+M".to_string(),
                new_space: "Ctrl+Shift+N".to_string(),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionConfig {
    /// Restore visual terminal history & split/tab topology from compressed disk snapshots.
    pub restore_snapshots: bool,
    /// Hard storage ceiling in MiB for on-disk terminal snapshots (strictly capped at 500 MiB).
    pub max_storage_mb: u32,
    /// Seconds between incremental dirty-only background checkpoints.
    pub checkpoint_interval_secs: u64,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            restore_snapshots: true,
            max_storage_mb: 500,
            checkpoint_interval_secs: 30,
        }
    }
}

/// Top-level user configuration persisted as TOML in `~/.config/material-terminal/config.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: String,
    pub font: FontConfig,
    pub window: WindowConfig,
    pub shell: ShellConfig,
    pub session: SessionConfig,
    pub keybindings: KeybindingsConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: BuiltinTheme::AtomSlate.id().to_string(),
            font: FontConfig::default(),
            window: WindowConfig::default(),
            shell: ShellConfig::default(),
            session: SessionConfig::default(),
            keybindings: KeybindingsConfig::default(),
        }
    }
}

impl AppConfig {
    /// Returns the resolved built-in theme, defaulting to Atom Slate if custom or unknown.
    pub fn resolved_builtin_theme(&self) -> BuiltinTheme {
        BuiltinTheme::from_name(&self.theme).unwrap_or(BuiltinTheme::AtomSlate)
    }

    /// Resolves active `ThemeTokens`, checking custom `~/.config/material-terminal/themes/*.toml` first.
    pub fn resolve_tokens(&self, custom_themes: &[ThemeTokens]) -> ThemeTokens {
        let norm = self
            .theme
            .trim()
            .to_ascii_lowercase()
            .replace(['_', ' '], "-");
        if let Some(found) = custom_themes
            .iter()
            .find(|t| t.id == norm || t.name.eq_ignore_ascii_case(&self.theme))
        {
            return found.clone();
        }
        self.resolved_builtin_theme().tokens()
    }

    /// Resolves active `ThemeTokens` using built-in themes + default custom themes directory.
    pub fn tokens(&self) -> ThemeTokens {
        if let Some(builtin) = BuiltinTheme::from_name(&self.theme) {
            return builtin.tokens();
        }
        let custom = load_custom_themes_from(&default_themes_dir());
        self.resolve_tokens(&custom)
    }

    /// Validates numeric ranges and theme selection.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_with_custom(&[])
    }

    pub fn validate_with_custom(&self, custom_themes: &[ThemeTokens]) -> Result<(), String> {
        let norm = self
            .theme
            .trim()
            .to_ascii_lowercase()
            .replace(['_', ' '], "-");
        let known_custom = custom_themes.iter().any(|t| t.id == norm);
        if BuiltinTheme::from_name(&self.theme).is_none() && !known_custom {
            return Err(format!(
                "Unknown theme '{}'. Valid built-ins: atom-slate, obsidian, tokyo-night, teal-frost, catppuccin-mocha, dracula, gruvbox-dark, porcelain-light",
                self.theme
            ));
        }
        if !(8.0..=48.0).contains(&self.font.size) {
            return Err(format!("font.size ({}) must be 8.0..=48.0", self.font.size));
        }
        if !(9.0..=24.0).contains(&self.font.ui_size) {
            return Err(format!(
                "font.ui_size ({}) must be 9.0..=24.0",
                self.font.ui_size
            ));
        }
        if !(1.0..=2.5).contains(&self.font.line_height) {
            return Err(format!(
                "font.line_height ({}) must be 1.0..=2.5",
                self.font.line_height
            ));
        }
        if self.font.family.trim().is_empty() {
            return Err("font.family cannot be empty".to_string());
        }
        if !(0.25..=1.0).contains(&self.window.opacity) {
            return Err("window.opacity must be 0.25..=1.0".to_string());
        }
        if !(0.0..=64.0).contains(&self.window.padding_x)
            || !(0.0..=64.0).contains(&self.window.padding_y)
        {
            return Err("window padding values must be 0.0..=64.0".to_string());
        }
        if !(0.0..=32.0).contains(&self.window.block_spacing) {
            return Err("window.block_spacing must be 0.0..=32.0".to_string());
        }
        if !(0.0..=28.0).contains(&self.window.corner_radius) {
            return Err("window.corner_radius must be 0.0..=28.0".to_string());
        }
        if self.shell.max_blocks == 0 {
            return Err("shell.max_blocks must be > 0".to_string());
        }
        if !(16..=500).contains(&self.session.max_storage_mb) {
            return Err("session.max_storage_mb must be 16..=500".to_string());
        }
        if !(5..=600).contains(&self.session.checkpoint_interval_secs) {
            return Err("session.checkpoint_interval_secs must be 5..=600".to_string());
        }
        Ok(())
    }

    pub fn to_commented_toml(&self) -> Result<String, toml::ser::Error> {
        let body = toml::to_string_pretty(self)?;
        Ok(format!(
            "# Material Terminal Configuration\n\
             # Built-in themes: \"atom-slate\", \"obsidian\", \"tokyo-night\", \"teal-frost\", \"catppuccin-mocha\", \"dracula\", \"gruvbox-dark\", \"porcelain-light\"\n\
             # Custom themes can be added as ~/.config/material-terminal/themes/<name>.toml\n\
             # Edits are hot-reloaded live; syntax errors keep the previous valid config.\n\n\
             {body}"
        ))
    }
}

pub fn default_config_path() -> PathBuf {
    if let Some(override_dir) = std::env::var_os("MATERIAL_TERMINAL_CONFIG_DIR") {
        return PathBuf::from(override_dir).join("config.toml");
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join(APP_SLUG).join("config.toml");
    }
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join(APP_SLUG).join("config.toml")
}

pub fn default_themes_dir() -> PathBuf {
    default_config_path()
        .parent()
        .map(|p| p.join("themes"))
        .unwrap_or_else(|| PathBuf::from("themes"))
}

pub fn default_data_dir() -> PathBuf {
    if let Some(override_dir) = std::env::var_os("MATERIAL_TERMINAL_DATA_DIR") {
        return PathBuf::from(override_dir);
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join(APP_SLUG);
    }
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join(".local").join("share").join(APP_SLUG)
}
