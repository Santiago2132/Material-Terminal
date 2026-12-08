//! Material Tonal Craft GPUI color palette adapter and ANSI SGR color resolver.

use gpui::{
    Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Hsla, StrikethroughStyle, TextRun,
    UnderlineStyle, font, px, rgb, rgb_to_hsla,
};
use mt_core::{Rgb, ThemeTokens};
use mt_vt::{TermColor, TextStyle};

/// Converts an `mt_core::Rgb` into a GPUI `Hsla` color.
#[inline]
pub fn to_hsla(c: Rgb) -> Hsla {
    rgb_to_hsla(rgb(c.to_u32()))
}

/// Returns `color` with an explicit alpha in `0.0..=1.0`.
#[inline]
pub fn with_alpha(mut color: Hsla, alpha: f32) -> Hsla {
    color.alpha = alpha.clamp(0.0, 1.0);
    color
}

/// Resolved GPUI `Hsla` design tokens derived from `mt_core::ThemeTokens`.
#[derive(Debug, Clone, Copy)]
pub struct UiTheme {
    pub canvas: Hsla,
    pub chrome: Hsla,
    pub surface: Hsla,
    pub surface_elevated: Hsla,
    pub surface_raised: Hsla,
    pub surface_hover: Hsla,
    pub surface_selected: Hsla,
    pub popover: Hsla,
    pub border: Hsla,
    pub border_subtle: Hsla,
    pub border_focus: Hsla,
    pub fg: Hsla,
    pub fg_muted: Hsla,
    pub fg_subtle: Hsla,
    pub accent: Hsla,
    pub accent_fg: Hsla,
    pub accent_soft: Hsla,
    pub selection: Hsla,
    pub working: Hsla,
    pub attention: Hsla,
    pub done: Hsla,
    pub error: Hsla,
    pub idle: Hsla,
    pub space_accents: [Hsla; 6],
}

impl UiTheme {
    pub fn from_tokens(t: &ThemeTokens) -> Self {
        Self {
            canvas: to_hsla(t.canvas),
            chrome: to_hsla(t.chrome),
            surface: to_hsla(t.surface),
            surface_elevated: to_hsla(t.surface_elevated),
            surface_raised: to_hsla(t.surface_raised),
            surface_hover: to_hsla(t.surface_hover),
            surface_selected: to_hsla(t.surface_selected),
            popover: to_hsla(t.popover),
            border: to_hsla(t.border),
            border_subtle: to_hsla(t.border_subtle),
            border_focus: to_hsla(t.border_focus),
            fg: to_hsla(t.fg),
            fg_muted: to_hsla(t.fg_muted),
            fg_subtle: to_hsla(t.fg_subtle),
            accent: to_hsla(t.accent),
            accent_fg: to_hsla(t.accent_fg),
            accent_soft: to_hsla(t.accent_soft),
            selection: to_hsla(t.selection),
            working: to_hsla(t.working),
            attention: to_hsla(t.attention),
            done: to_hsla(t.done),
            error: to_hsla(t.error),
            idle: to_hsla(t.idle),
            space_accents: [
                to_hsla(t.space_accents[0]),
                to_hsla(t.space_accents[1]),
                to_hsla(t.space_accents[2]),
                to_hsla(t.space_accents[3]),
                to_hsla(t.space_accents[4]),
                to_hsla(t.space_accents[5]),
            ],
        }
    }

    pub fn space_color(&self, idx: usize) -> Hsla {
        self.space_accents[idx % self.space_accents.len()]
    }

    /// Resolves terminal cell foreground and optional background colors honoring inverse & dim.
    pub fn resolve_cell_colors(
        &self,
        style: TextStyle,
        tokens: &ThemeTokens,
    ) -> (Hsla, Option<Hsla>) {
        let mut fg_rgb = style.fg.resolve_fg(tokens);
        let mut bg_opt = match style.bg {
            TermColor::Default => None,
            other => Some(other.resolve_bg(tokens, tokens.surface)),
        };

        if style.is_inverse() {
            let prev_fg = fg_rgb;
            fg_rgb = bg_opt.unwrap_or(tokens.surface);
            bg_opt = Some(prev_fg);
        }

        let mut fg = to_hsla(fg_rgb);
        if style.is_dim() {
            fg = with_alpha(fg, 0.58);
        }
        let bg = bg_opt.map(to_hsla);
        (fg, bg)
    }
}

/// Constructs a monospace GPUI `Font` with optional ligatures and crisp OS fallbacks.
pub fn build_mono_font(family: &str, ligatures: bool) -> Font {
    let mut f = font(family.to_string());
    if !ligatures {
        f.features = FontFeatures::disable_ligatures();
    }
    f.fallbacks = Some(FontFallbacks::from_fonts(vec![
        "SF Mono".to_string(),
        "Menlo".to_string(),
        "Cascadia Mono".to_string(),
        "Consolas".to_string(),
        "DejaVu Sans Mono".to_string(),
        "Liberation Mono".to_string(),
        "Noto Sans Mono".to_string(),
        "Ubuntu Mono".to_string(),
        "Monaco".to_string(),
        "Apple Color Emoji".to_string(),
        "Segoe UI Emoji".to_string(),
        "Noto Color Emoji".to_string(),
    ]));
    f
}

/// Converts a terminal `TextStyle` run into a GPUI `TextRun` with real bold/italic/underline/strike.
pub fn make_text_run(
    len: usize,
    style: TextStyle,
    base_font: &Font,
    theme: &UiTheme,
    tokens: &ThemeTokens,
) -> TextRun {
    let (fg, _) = theme.resolve_cell_colors(style, tokens);
    let mut run_font = base_font.clone();
    if style.is_bold() {
        run_font.weight = FontWeight::BOLD;
    }
    if style.is_italic() {
        run_font.style = FontStyle::Italic;
    }
    TextRun {
        len,
        font: run_font,
        color: fg,
        background_color: None,
        underline: style.is_underline().then(|| UnderlineStyle {
            thickness: px(1.0),
            color: Some(fg),
            wavy: false,
        }),
        strikethrough: style.is_strikethrough().then(|| StrikethroughStyle {
            thickness: px(1.0),
            color: Some(fg),
        }),
        letter_spacing: None,
    }
}
