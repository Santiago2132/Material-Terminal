//! External user theme loader (`~/.config/material-terminal/themes/*.toml`).

use super::palette::{BuiltinTheme, Rgb, ThemeAppearance, ThemeTokens};
use serde::Deserialize;
use std::fs;
use std::path::Path;

/// Declarative TOML schema for user-defined Material Terminal themes.
#[derive(Debug, Clone, Deserialize)]
pub struct CustomThemeFile {
    pub name: String,
    #[serde(default = "default_appearance")]
    pub appearance: ThemeAppearance,
    #[serde(default)]
    pub base: Option<String>,
    pub canvas: Option<String>,
    pub chrome: Option<String>,
    pub surface: Option<String>,
    pub surface_elevated: Option<String>,
    pub surface_raised: Option<String>,
    pub surface_hover: Option<String>,
    pub surface_selected: Option<String>,
    pub popover: Option<String>,
    pub border: Option<String>,
    pub border_subtle: Option<String>,
    pub border_focus: Option<String>,
    pub fg: Option<String>,
    pub fg_muted: Option<String>,
    pub fg_subtle: Option<String>,
    pub accent: Option<String>,
    pub accent_fg: Option<String>,
    pub accent_soft: Option<String>,
    pub selection: Option<String>,
    pub working: Option<String>,
    pub attention: Option<String>,
    pub done: Option<String>,
    pub error: Option<String>,
    pub idle: Option<String>,
    pub ansi: Option<Vec<String>>,
}

fn default_appearance() -> ThemeAppearance {
    ThemeAppearance::Dark
}

impl CustomThemeFile {
    /// Resolves this custom file against a base built-in theme, deriving omitted tokens automatically.
    pub fn into_tokens(self, id: String) -> ThemeTokens {
        let base_builtin = self
            .base
            .as_deref()
            .and_then(BuiltinTheme::from_name)
            .unwrap_or(match self.appearance {
                ThemeAppearance::Dark => BuiltinTheme::AtomSlate,
                ThemeAppearance::Light => BuiltinTheme::PorcelainLight,
            });
        let mut t = base_builtin.tokens();
        t.id = id;
        t.name = self.name;
        t.appearance = self.appearance;

        let apply = |slot: &mut Rgb, val: &Option<String>| {
            if let Some(rgb) = val.as_deref().and_then(Rgb::from_hex) {
                *slot = rgb;
            }
        };

        apply(&mut t.surface, &self.surface);
        // Derive tonal surfaces if only `surface` was overridden.
        if self.surface.is_some() {
            let shade = match t.appearance {
                ThemeAppearance::Dark => Rgb::new(0, 0, 0),
                ThemeAppearance::Light => Rgb::new(220, 224, 232),
            };
            let lift = match t.appearance {
                ThemeAppearance::Dark => Rgb::new(255, 255, 255),
                ThemeAppearance::Light => Rgb::new(0, 0, 0),
            };
            t.canvas = t.surface.mix(shade, 0.28);
            t.chrome = t.surface.mix(shade, 0.14);
            t.surface_elevated = t.surface.mix(lift, 0.04);
            t.surface_raised = t.surface.mix(lift, 0.08);
            t.surface_hover = t.surface.mix(lift, 0.06);
            t.surface_selected = t.surface.mix(lift, 0.12);
            t.popover = t.surface.mix(lift, 0.02);
        }

        apply(&mut t.canvas, &self.canvas);
        apply(&mut t.chrome, &self.chrome);
        apply(&mut t.surface_elevated, &self.surface_elevated);
        apply(&mut t.surface_raised, &self.surface_raised);
        apply(&mut t.surface_hover, &self.surface_hover);
        apply(&mut t.surface_selected, &self.surface_selected);
        apply(&mut t.popover, &self.popover);
        apply(&mut t.border, &self.border);
        apply(&mut t.border_subtle, &self.border_subtle);
        apply(&mut t.border_focus, &self.border_focus);
        apply(&mut t.fg, &self.fg);
        apply(&mut t.fg_muted, &self.fg_muted);
        apply(&mut t.fg_subtle, &self.fg_subtle);
        apply(&mut t.accent, &self.accent);
        apply(&mut t.accent_fg, &self.accent_fg);
        apply(&mut t.accent_soft, &self.accent_soft);
        apply(&mut t.selection, &self.selection);
        apply(&mut t.working, &self.working);
        apply(&mut t.attention, &self.attention);
        apply(&mut t.done, &self.done);
        apply(&mut t.error, &self.error);
        apply(&mut t.idle, &self.idle);

        if let Some(ansi_list) = self.ansi {
            for (idx, hex) in ansi_list.iter().take(16).enumerate() {
                if let Some(rgb) = Rgb::from_hex(hex) {
                    t.ansi[idx] = rgb;
                }
            }
        }
        t
    }
}

/// Scans `dir` for `*.toml` custom themes; malformed files are safely ignored.
pub fn load_custom_themes_from(dir: &Path) -> Vec<ThemeTokens> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(parsed) = toml::from_str::<CustomThemeFile>(&raw) {
            out.push(parsed.into_tokens(stem.to_ascii_lowercase()));
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_custom_toml_theme_and_derives_surfaces() {
        let raw = r##"
            name = "Nordic Craft"
            appearance = "dark"
            surface = "#2e3440"
            accent = "#88c0d0"
            fg = "#eceff4"
        "##;
        let parsed: CustomThemeFile = toml::from_str(raw).unwrap();
        let tokens = parsed.into_tokens("nordic-craft".into());
        assert_eq!(tokens.name, "Nordic Craft");
        assert_eq!(tokens.surface, Rgb::new(0x2e, 0x34, 0x40));
        assert_eq!(tokens.accent, Rgb::new(0x88, 0xc0, 0xd0));
        assert_ne!(tokens.canvas, tokens.surface);
    }
}
