//! Curated catalog of free, open-source monospace & UI fonts plus text/layout format presets
//! for the Settings Studio modal.

use mt_core::AppConfig;
use std::collections::HashSet;

/// Metadata for a free, open-source font option presented in Settings.
#[derive(Debug, Clone, Copy)]
pub struct FreeFontOption {
    pub family: &'static str,
    pub display_name: &'static str,
    pub license: &'static str,
    pub note: &'static str,
    pub download_url: &'static str,
}

/// Curated free & open-source monospace fonts ideal for coding & terminals.
pub const FREE_MONO_FONTS: &[FreeFontOption] = &[
    FreeFontOption {
        family: "JetBrains Mono",
        display_name: "JetBrains Mono",
        license: "SIL OFL",
        note: "Ligatures · crisp default",
        download_url: "https://fonts.google.com/specimen/JetBrains+Mono",
    },
    FreeFontOption {
        family: "Fira Code",
        display_name: "Fira Code",
        license: "SIL OFL",
        note: "Rich coding ligatures",
        download_url: "https://fonts.google.com/specimen/Fira+Code",
    },
    FreeFontOption {
        family: "Cascadia Code",
        display_name: "Cascadia Code",
        license: "SIL OFL",
        note: "Modern Microsoft mono",
        download_url: "https://github.com/microsoft/cascadia-code/releases",
    },
    FreeFontOption {
        family: "IBM Plex Mono",
        display_name: "IBM Plex Mono",
        license: "SIL OFL",
        note: "Editorial clarity",
        download_url: "https://fonts.google.com/specimen/IBM+Plex+Mono",
    },
    FreeFontOption {
        family: "Iosevka",
        display_name: "Iosevka",
        license: "SIL OFL",
        note: "Compact narrow columns",
        download_url: "https://typeof.net/Iosevka/",
    },
    FreeFontOption {
        family: "Geist Mono",
        display_name: "Geist Mono",
        license: "SIL OFL",
        note: "Geometric minimal",
        download_url: "https://fonts.google.com/specimen/Geist+Mono",
    },
    FreeFontOption {
        family: "Source Code Pro",
        display_name: "Source Code Pro",
        license: "SIL OFL",
        note: "Clean Adobe mono",
        download_url: "https://fonts.google.com/specimen/Source+Code+Pro",
    },
    FreeFontOption {
        family: "Hack",
        display_name: "Hack",
        license: "MIT",
        note: "High legibility",
        download_url: "https://sourcefoundry.org/hack/",
    },
    FreeFontOption {
        family: "Ubuntu Mono",
        display_name: "Ubuntu Mono",
        license: "Ubuntu",
        note: "Friendly Linux classic",
        download_url: "https://fonts.google.com/specimen/Ubuntu+Mono",
    },
    FreeFontOption {
        family: "DejaVu Sans Mono",
        display_name: "DejaVu Sans Mono",
        license: "Free",
        note: "Broad Unicode glyphs",
        download_url: "https://dejavu-fonts.github.io/",
    },
];

/// Curated free & open-source UI fonts for Material Terminal chrome & menus.
pub const FREE_UI_FONTS: &[FreeFontOption] = &[
    FreeFontOption {
        family: "system",
        display_name: "System UI",
        license: "OS Native",
        note: "Default OS sans",
        download_url: "",
    },
    FreeFontOption {
        family: "Inter",
        display_name: "Inter",
        license: "SIL OFL",
        note: "Clean geometric UI",
        download_url: "https://fonts.google.com/specimen/Inter",
    },
    FreeFontOption {
        family: "IBM Plex Sans",
        display_name: "IBM Plex Sans",
        license: "SIL OFL",
        note: "Neutral humanist",
        download_url: "https://fonts.google.com/specimen/IBM+Plex+Sans",
    },
    FreeFontOption {
        family: "Geist",
        display_name: "Geist",
        license: "SIL OFL",
        note: "Modern sharp UI",
        download_url: "https://fonts.google.com/specimen/Geist",
    },
    FreeFontOption {
        family: "Plus Jakarta Sans",
        display_name: "Plus Jakarta Sans",
        license: "SIL OFL",
        note: "Warm modern sans",
        download_url: "https://fonts.google.com/specimen/Plus+Jakarta+Sans",
    },
    FreeFontOption {
        family: "Noto Sans",
        display_name: "Noto Sans",
        license: "SIL OFL",
        note: "Universal scripts",
        download_url: "https://fonts.google.com/specimen/Noto+Sans",
    },
];

/// Layout & text formatting preset applied with a single click.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormatPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
    pub padding_x: f32,
    pub padding_y: f32,
    pub block_spacing: f32,
    pub corner_radius: f32,
    pub line_height: f32,
}

pub const FORMAT_PRESETS: &[FormatPreset] = &[
    FormatPreset {
        id: "compact",
        label: "Compact",
        desc: "Tighter grid & cards",
        padding_x: 8.0,
        padding_y: 8.0,
        block_spacing: 6.0,
        corner_radius: 7.0,
        line_height: 1.26,
    },
    FormatPreset {
        id: "balanced",
        label: "Balanced",
        desc: "Material Craft default",
        padding_x: 14.0,
        padding_y: 12.0,
        block_spacing: 10.0,
        corner_radius: 10.0,
        line_height: 1.38,
    },
    FormatPreset {
        id: "spacious",
        label: "Spacious",
        desc: "Airy reading rhythm",
        padding_x: 20.0,
        padding_y: 16.0,
        block_spacing: 14.0,
        corner_radius: 14.0,
        line_height: 1.54,
    },
];

/// Resolves `"system"` pseudo-family to the current OS native UI font family.
pub fn resolve_ui_font_family(option_family: &str) -> String {
    if option_family == "system" {
        mt_core::schema::default_ui_font_family().to_string()
    } else {
        option_family.to_string()
    }
}

/// Checks whether a font family is available on the host system (case-insensitive).
pub fn is_font_installed(installed: &HashSet<String>, family: &str) -> bool {
    if family == "system" || family == ".SystemUIFont" {
        return true;
    }
    let needle = family.to_ascii_lowercase();
    installed.contains(&needle)
        || installed
            .iter()
            .any(|name| name.starts_with(&needle) || name.contains(&needle))
}

/// Applies a `FormatPreset` to `cfg`.
pub fn apply_format_preset(cfg: &mut AppConfig, preset: FormatPreset) {
    cfg.window.padding_x = preset.padding_x;
    cfg.window.padding_y = preset.padding_y;
    cfg.window.block_spacing = preset.block_spacing;
    cfg.window.corner_radius = preset.corner_radius;
    cfg.font.line_height = preset.line_height;
}

/// Returns the matching preset id if `cfg` closely matches one of `FORMAT_PRESETS`.
pub fn active_format_preset_id(cfg: &AppConfig) -> Option<&'static str> {
    FORMAT_PRESETS.iter().find_map(|p| {
        let same_pad = (cfg.window.padding_x - p.padding_x).abs() < 0.5
            && (cfg.window.block_spacing - p.block_spacing).abs() < 0.5
            && (cfg.font.line_height - p.line_height).abs() < 0.04;
        same_pad.then_some(p.id)
    })
}

/// Opens a free font download URL in the system browser without blocking the UI thread.
pub fn open_external_url(url: &str) {
    if url.is_empty() {
        return;
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}
