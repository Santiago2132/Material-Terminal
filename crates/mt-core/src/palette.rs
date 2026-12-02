//! Material Tonal Craft color tokens, RGB utilities, and built-in theme registry.

use super::themes_dark::{atom_slate, obsidian_craft, teal_frost, tokyo_night};
use super::themes_extra::{catppuccin_mocha, dracula, gruvbox_dark, porcelain_light};
use serde::{Deserialize, Serialize};

/// 8-bit sRGB color triple for UI surfaces and terminal ANSI palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parses `#rrggbb` or `rrggbb` hex strings into `Rgb`.
    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        if s.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Linearly interpolates `self` toward `other` by `t` in `0.0..=1.0`.
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| -> u8 {
            ((a as f32) + ((b as f32) - (a as f32)) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Self {
            r: lerp(self.r, other.r),
            g: lerp(self.g, other.g),
            b: lerp(self.b, other.b),
        }
    }

    /// Packs RGB into `0x00RRGGBB` u32 (convenient for GPU hex color helpers).
    pub const fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }
}

/// Visual polarity of a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeAppearance {
    Dark,
    Light,
}

/// Curated built-in themes tailored for Material Tonal Craft surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinTheme {
    AtomSlate,
    ObsidianCraft,
    TokyoNight,
    TealFrost,
    CatppuccinMocha,
    Dracula,
    GruvboxDark,
    PorcelainLight,
}

impl BuiltinTheme {
    pub const ALL: [BuiltinTheme; 8] = [
        BuiltinTheme::AtomSlate,
        BuiltinTheme::ObsidianCraft,
        BuiltinTheme::TokyoNight,
        BuiltinTheme::TealFrost,
        BuiltinTheme::CatppuccinMocha,
        BuiltinTheme::Dracula,
        BuiltinTheme::GruvboxDark,
        BuiltinTheme::PorcelainLight,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::AtomSlate => "atom-slate",
            Self::ObsidianCraft => "obsidian",
            Self::TokyoNight => "tokyo-night",
            Self::TealFrost => "teal-frost",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::Dracula => "dracula",
            Self::GruvboxDark => "gruvbox-dark",
            Self::PorcelainLight => "porcelain-light",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::AtomSlate => "Atom Slate",
            Self::ObsidianCraft => "Obsidian Craft",
            Self::TokyoNight => "Tokyo Night",
            Self::TealFrost => "Teal Frost",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::Dracula => "Dracula",
            Self::GruvboxDark => "Gruvbox Dark",
            Self::PorcelainLight => "Porcelain Light",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let norm = name.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "atom-slate" | "atom" | "atom-one-dark" | "slate" => Some(Self::AtomSlate),
            "obsidian" | "obsidian-craft" | "liquid-glass" => Some(Self::ObsidianCraft),
            "tokyo-night" | "tokyonight" | "tokyo" => Some(Self::TokyoNight),
            "teal-frost" | "frost" => Some(Self::TealFrost),
            "catppuccin-mocha" | "catppuccin" => Some(Self::CatppuccinMocha),
            "dracula" => Some(Self::Dracula),
            "gruvbox-dark" | "gruvbox" => Some(Self::GruvboxDark),
            "porcelain-light" | "porcelain" | "light" => Some(Self::PorcelainLight),
            _ => None,
        }
    }

    pub fn tokens(self) -> ThemeTokens {
        match self {
            Self::AtomSlate => atom_slate(),
            Self::ObsidianCraft => obsidian_craft(),
            Self::TokyoNight => tokyo_night(),
            Self::TealFrost => teal_frost(),
            Self::CatppuccinMocha => catppuccin_mocha(),
            Self::Dracula => dracula(),
            Self::GruvboxDark => gruvbox_dark(),
            Self::PorcelainLight => porcelain_light(),
        }
    }
}

/// Complete Material Tonal Craft design token set for UI chrome, blocks, agents, and ANSI output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeTokens {
    pub id: String,
    pub name: String,
    pub appearance: ThemeAppearance,
    /// Deepest backdrop behind framed pane cards.
    pub canvas: Rgb,
    /// Structural chrome: sidebar, top tab strip, bottom status bar.
    pub chrome: Rgb,
    /// Primary terminal surface inside a framed pane.
    pub surface: Rgb,
    /// Elevated Material cards (CommandBlock cards, floating input dock).
    pub surface_elevated: Rgb,
    /// Raised interactive controls (active tab, secondary button fills).
    pub surface_raised: Rgb,
    /// Hover fill for list rows and toolbar icons.
    pub surface_hover: Rgb,
    /// Selected row / toggled button fill.
    pub surface_selected: Rgb,
    /// Floating modal / command palette / context menu background.
    pub popover: Rgb,
    /// Standard crisp 1px border.
    pub border: Rgb,
    /// Hairline subtle divider inside cards or panes.
    pub border_subtle: Rgb,
    /// Focused pane / active input accent border.
    pub border_focus: Rgb,
    /// Primary text color.
    pub fg: Rgb,
    /// Secondary descriptive text (paths, branch names, subtitles).
    pub fg_muted: Rgb,
    /// Tertiary quiet labels (section titles, hints, timestamps).
    pub fg_subtle: Rgb,
    /// Primary brand/focus accent.
    pub accent: Rgb,
    /// Contrasting foreground text placed on top of `accent`.
    pub accent_fg: Rgb,
    /// Soft tonal accent surface.
    pub accent_soft: Rgb,
    /// Text selection highlight.
    pub selection: Rgb,
    /// Semantic status colors (command blocks + live agent monitor).
    pub working: Rgb,
    pub attention: Rgb,
    pub done: Rgb,
    pub error: Rgb,
    pub idle: Rgb,
    /// Optional subtle ambient glow colors when `ambient_glow` is enabled.
    pub orb_primary: Rgb,
    pub orb_secondary: Rgb,
    /// Standard 16-color ANSI palette.
    pub ansi: [Rgb; 16],
    /// Six stable tonal avatar colors assigned to workspace Spaces.
    pub space_accents: [Rgb; 6],
}

pub(crate) const DEFAULT_SPACE_ACCENTS: [Rgb; 6] = [
    Rgb::new(34, 169, 154),  // Teal
    Rgb::new(227, 129, 79),  // Warm Terracotta
    Rgb::new(91, 141, 239),  // Cobalt Blue
    Rgb::new(139, 124, 246), // Soft Iris
    Rgb::new(63, 174, 106),  // Sage Green
    Rgb::new(217, 100, 154), // Dusty Rose
];
