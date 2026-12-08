//! Packed 16-byte terminal cell, ANSI SGR bitflags, and 16/256/TrueColor resolution.

use mt_core::{Rgb, ThemeTokens};
use vte::Params;

/// Terminal color specification independent of active theme tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum TermColor {
    #[default]
    Default,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

impl TermColor {
    #[inline]
    pub fn resolve_fg(self, tokens: &ThemeTokens) -> Rgb {
        match self {
            Self::Default => tokens.fg,
            Self::Indexed(idx) => indexed_color_to_rgb(idx, tokens),
            Self::Rgb(r, g, b) => Rgb::new(r, g, b),
        }
    }

    #[inline]
    pub fn resolve_bg(self, tokens: &ThemeTokens, fallback: Rgb) -> Rgb {
        match self {
            Self::Default => fallback,
            Self::Indexed(idx) => indexed_color_to_rgb(idx, tokens),
            Self::Rgb(r, g, b) => Rgb::new(r, g, b),
        }
    }
}

/// Resolves an xterm 256-color index into concrete RGB using active ANSI 0..=15.
#[inline]
pub fn indexed_color_to_rgb(idx: u8, tokens: &ThemeTokens) -> Rgb {
    match idx {
        0..=15 => tokens.ansi[idx as usize],
        16..=231 => {
            let n = idx - 16;
            let r = n / 36;
            let g = (n % 36) / 6;
            let b = n % 6;
            let map = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Rgb::new(map(r), map(g), map(b))
        }
        232..=255 => {
            let v = 8 + (idx - 232) * 10;
            Rgb::new(v, v, v)
        }
    }
}

/// Compact 1-byte bitfield for SGR attributes and wide-character metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct CellFlags(u8);

impl CellFlags {
    pub const EMPTY: Self = Self(0);
    pub const BOLD: u8 = 1 << 0;
    pub const DIM: u8 = 1 << 1;
    pub const ITALIC: u8 = 1 << 2;
    pub const UNDERLINE: u8 = 1 << 3;
    pub const INVERSE: u8 = 1 << 4;
    pub const STRIKETHROUGH: u8 = 1 << 5;
    pub const WIDE_CHAR: u8 = 1 << 6;
    pub const WIDE_CONTINUATION: u8 = 1 << 7;

    #[inline]
    pub const fn contains(self, bit: u8) -> bool {
        (self.0 & bit) != 0
    }

    #[inline]
    pub fn set(&mut self, bit: u8, enabled: bool) {
        if enabled {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }

    /// Returns only visual SGR flags (masking wide-char layout bits for span coalescing).
    #[inline]
    pub const fn sgr_only(self) -> Self {
        Self(self.0 & 0b0011_1111)
    }

    #[inline]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[inline]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }
}

/// Compact SGR style (10 bytes aligned to 12 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct TextStyle {
    pub fg: TermColor,
    pub bg: TermColor,
    pub flags: CellFlags,
}

impl TextStyle {
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    pub const fn is_bold(self) -> bool {
        self.flags.contains(CellFlags::BOLD)
    }

    #[inline]
    pub const fn is_dim(self) -> bool {
        self.flags.contains(CellFlags::DIM)
    }

    #[inline]
    pub const fn is_italic(self) -> bool {
        self.flags.contains(CellFlags::ITALIC)
    }

    #[inline]
    pub const fn is_underline(self) -> bool {
        self.flags.contains(CellFlags::UNDERLINE)
    }

    #[inline]
    pub const fn is_inverse(self) -> bool {
        self.flags.contains(CellFlags::INVERSE)
    }

    #[inline]
    pub const fn is_strikethrough(self) -> bool {
        self.flags.contains(CellFlags::STRIKETHROUGH)
    }

    #[inline]
    pub const fn sgr_eq(self, other: Self) -> bool {
        self.fg_eq(other)
            && self.bg_eq(other)
            && self.flags.sgr_only().0 == other.flags.sgr_only().0
    }

    #[inline]
    const fn fg_eq(self, other: Self) -> bool {
        match (self.fg, other.fg) {
            (TermColor::Default, TermColor::Default) => true,
            (TermColor::Indexed(a), TermColor::Indexed(b)) => a == b,
            (TermColor::Rgb(r1, g1, b1), TermColor::Rgb(r2, g2, b2)) => {
                r1 == r2 && g1 == g2 && b1 == b2
            }
            _ => false,
        }
    }

    #[inline]
    const fn bg_eq(self, other: Self) -> bool {
        match (self.bg, other.bg) {
            (TermColor::Default, TermColor::Default) => true,
            (TermColor::Indexed(a), TermColor::Indexed(b)) => a == b,
            (TermColor::Rgb(r1, g1, b1), TermColor::Rgb(r2, g2, b2)) => {
                r1 == r2 && g1 == g2 && b1 == b2
            }
            _ => false,
        }
    }
}

/// Cache-friendly 16-byte terminal character cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub style: TextStyle,
}

impl Default for Cell {
    #[inline]
    fn default() -> Self {
        Self {
            ch: ' ',
            style: TextStyle::default(),
        }
    }
}

impl Cell {
    #[inline]
    pub const fn is_wide_continuation(self) -> bool {
        self.style.flags.contains(CellFlags::WIDE_CONTINUATION)
    }

    #[inline]
    pub const fn is_wide(self) -> bool {
        self.style.flags.contains(CellFlags::WIDE_CHAR)
    }
}

/// Applies ANSI SGR parameters (16-color, 256-color, TrueColor semicolon & colon forms).
pub fn apply_sgr_params(style: &mut TextStyle, params: &Params) {
    if params.is_empty() {
        style.reset();
        return;
    }

    let mut iter = params.iter();
    while let Some(sub) = iter.next() {
        let code = sub.first().copied().unwrap_or(0);
        match code {
            0 => style.reset(),
            1 => style.flags.set(CellFlags::BOLD, true),
            2 => style.flags.set(CellFlags::DIM, true),
            3 => style.flags.set(CellFlags::ITALIC, true),
            4 => style.flags.set(CellFlags::UNDERLINE, true),
            7 => style.flags.set(CellFlags::INVERSE, true),
            9 => style.flags.set(CellFlags::STRIKETHROUGH, true),
            22 => {
                style.flags.set(CellFlags::BOLD, false);
                style.flags.set(CellFlags::DIM, false);
            }
            23 => style.flags.set(CellFlags::ITALIC, false),
            24 => style.flags.set(CellFlags::UNDERLINE, false),
            27 => style.flags.set(CellFlags::INVERSE, false),
            29 => style.flags.set(CellFlags::STRIKETHROUGH, false),
            30..=37 => style.fg = TermColor::Indexed((code - 30) as u8),
            38 => {
                if let Some(color) = parse_extended_color(sub, &mut iter) {
                    style.fg = color;
                }
            }
            39 => style.fg = TermColor::Default,
            40..=47 => style.bg = TermColor::Indexed((code - 40) as u8),
            48 => {
                if let Some(color) = parse_extended_color(sub, &mut iter) {
                    style.bg = color;
                }
            }
            49 => style.bg = TermColor::Default,
            90..=97 => style.fg = TermColor::Indexed((code - 90 + 8) as u8),
            100..=107 => style.bg = TermColor::Indexed((code - 100 + 8) as u8),
            _ => {}
        }
    }
}

fn parse_extended_color<'a, I>(sub: &[u16], iter: &mut I) -> Option<TermColor>
where
    I: Iterator<Item = &'a [u16]>,
{
    if sub.len() >= 2 {
        match sub[1] {
            5 if sub.len() >= 3 => return Some(TermColor::Indexed(sub[2].min(255) as u8)),
            2 if sub.len() >= 6 => {
                return Some(TermColor::Rgb(
                    sub[3].min(255) as u8,
                    sub[4].min(255) as u8,
                    sub[5].min(255) as u8,
                ));
            }
            2 if sub.len() == 5 => {
                return Some(TermColor::Rgb(
                    sub[2].min(255) as u8,
                    sub[3].min(255) as u8,
                    sub[4].min(255) as u8,
                ));
            }
            _ => {}
        }
    }

    let mode = iter.next()?.first().copied()?;
    match mode {
        5 => {
            let idx = iter.next()?.first().copied()?;
            Some(TermColor::Indexed(idx.min(255) as u8))
        }
        2 => {
            let r = iter.next()?.first().copied()?.min(255) as u8;
            let g = iter.next()?.first().copied()?.min(255) as u8;
            let b = iter.next()?.first().copied()?.min(255) as u8;
            Some(TermColor::Rgb(r, g, b))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_stays_compact_and_fits_in_16_bytes() {
        assert!(std::mem::size_of::<Cell>() <= 16);
    }
}
