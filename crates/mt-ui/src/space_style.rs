//! Space identity: predefined Material tonal avatar colors, original icon set,
//! and the shared avatar renderer used by the sidebar and the Space editor.

use crate::icons::icon;
use gpui::{Div, FontWeight, Hsla, ParentElement, Styled, div, px, rgb, rgb_to_hsla};
use mt_workspace::SPACE_COLOR_COUNT;

/// Predefined Space avatar colors (`(hex, label)`), length == `SPACE_COLOR_COUNT`.
pub const SPACE_COLORS: [(u32, &str); SPACE_COLOR_COUNT] = [
    (0x5B8DEF, "Blue"),
    (0x8B6CF0, "Violet"),
    (0xD9609B, "Pink"),
    (0xE5615A, "Red"),
    (0xE8894A, "Orange"),
    (0xD9B23F, "Amber"),
    (0x52B36F, "Green"),
    (0x2FA8A0, "Teal"),
    (0x3FA7D6, "Sky"),
    (0x7E8A9E, "Slate"),
];

/// Resolves a Space color index into a GPUI color.
pub fn space_color(idx: usize) -> Hsla {
    rgb_to_hsla(rgb(SPACE_COLORS[idx % SPACE_COLORS.len()].0))
}

macro_rules! space_icon {
    ($name:ident, $body:literal) => {
        pub const $name: &[u8] = concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
        .as_bytes();
    };
}

space_icon!(
    I_FOLDER,
    r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#
);
space_icon!(
    I_CODE,
    r#"<polyline points="8 7 3 12 8 17"/><polyline points="16 7 21 12 16 17"/><line x1="14" y1="4" x2="10" y2="20"/>"#
);
space_icon!(
    I_TERMINAL,
    r#"<rect x="3" y="4" width="18" height="16" rx="3"/><polyline points="7 10 10 12.5 7 15"/><line x1="12" y1="15" x2="16" y2="15"/>"#
);
space_icon!(
    I_ROCKET,
    r#"<path d="M5 15c-1.5 1.5-2 5-2 5s3.5-.5 5-2"/><path d="M9 15l-3-3c1.8-5 6.2-8.5 13-9-.5 6.8-4 11.2-9 13z"/><circle cx="14.5" cy="9.5" r="1.6"/>"#
);
space_icon!(
    I_GLOBE,
    r#"<circle cx="12" cy="12" r="9"/><line x1="3" y1="12" x2="21" y2="12"/><path d="M12 3a14 14 0 0 1 0 18a14 14 0 0 1 0-18z"/>"#
);
space_icon!(
    I_DATABASE,
    r#"<ellipse cx="12" cy="5.5" rx="7.5" ry="2.8"/><path d="M4.5 5.5v13c0 1.5 3.4 2.8 7.5 2.8s7.5-1.3 7.5-2.8v-13"/><path d="M4.5 12c0 1.5 3.4 2.8 7.5 2.8s7.5-1.3 7.5-2.8"/>"#
);
space_icon!(
    I_SERVER,
    r#"<rect x="3.5" y="4" width="17" height="7" rx="2"/><rect x="3.5" y="13" width="17" height="7" rx="2"/><line x1="7.5" y1="7.5" x2="7.6" y2="7.5"/><line x1="7.5" y1="16.5" x2="7.6" y2="16.5"/>"#
);
space_icon!(
    I_PACKAGE,
    r#"<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><polyline points="4 7.5 12 12 20 7.5"/><line x1="12" y1="12" x2="12" y2="21"/>"#
);
space_icon!(
    I_BOOK,
    r#"<path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15H6.5A2.5 2.5 0 0 0 4 20.5z"/><path d="M4 20.5A2.5 2.5 0 0 0 6.5 21H20"/>"#
);
space_icon!(
    I_FLASK,
    r#"<path d="M9.5 3h5"/><path d="M10.5 3v6L5 18.5A1.7 1.7 0 0 0 6.5 21h11a1.7 1.7 0 0 0 1.5-2.5L13.5 9V3"/><line x1="7.5" y1="15" x2="16.5" y2="15"/>"#
);
space_icon!(
    I_BOLT,
    r#"<polygon points="13 2.5 4.5 13.5 11.5 13.5 10.5 21.5 19.5 10.5 12.5 10.5 13 2.5"/>"#
);
space_icon!(
    I_STAR,
    r#"<polygon points="12 3 14.8 8.7 21 9.6 16.5 14 17.6 20.2 12 17.3 6.4 20.2 7.5 14 3 9.6 9.2 8.7 12 3"/>"#
);
space_icon!(
    I_HEART,
    r#"<path d="M12 20s-7.5-4.6-7.5-10.2A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 7.5 2.8C19.5 15.4 12 20 12 20z"/>"#
);
space_icon!(
    I_PALETTE,
    r#"<path d="M12 3a9 9 0 0 0 0 18c1.2 0 1.8-.9 1.8-1.8 0-1.2-1-1.6-1-2.7 0-1 .8-1.7 1.8-1.7H17a4 4 0 0 0 4-4C21 6.6 17 3 12 3z"/><circle cx="7.5" cy="11" r="1"/><circle cx="10" cy="7" r="1"/><circle cx="15" cy="7" r="1"/>"#
);
space_icon!(
    I_GAME,
    r#"<rect x="2.5" y="7" width="19" height="11" rx="5"/><line x1="7" y1="11" x2="7" y2="14"/><line x1="5.5" y1="12.5" x2="8.5" y2="12.5"/><circle cx="16" cy="11.5" r=".8"/><circle cx="18" cy="13.5" r=".8"/>"#
);
space_icon!(
    I_CLOUD,
    r#"<path d="M7 18.5h10.5a4 4 0 0 0 .6-8A6 6 0 0 0 6.6 9.3 4.6 4.6 0 0 0 7 18.5z"/>"#
);

/// Predefined Space icons (`(svg, label)`).
pub const SPACE_ICONS: [(&[u8], &str); 16] = [
    (I_FOLDER, "Folder"),
    (I_CODE, "Code"),
    (I_TERMINAL, "Terminal"),
    (I_ROCKET, "Rocket"),
    (I_GLOBE, "Web"),
    (I_DATABASE, "Database"),
    (I_SERVER, "Server"),
    (I_PACKAGE, "Package"),
    (I_BOOK, "Docs"),
    (I_FLASK, "Lab"),
    (I_BOLT, "Bolt"),
    (I_STAR, "Star"),
    (I_HEART, "Heart"),
    (I_PALETTE, "Design"),
    (I_GAME, "Game"),
    (I_CLOUD, "Cloud"),
];

/// Renders a rounded Space avatar: tinted background with either a predefined icon
/// or the uppercase initial of `name`.
pub fn space_avatar(name: &str, color_idx: usize, icon_idx: Option<usize>, size: f32) -> Div {
    let base = div()
        .size(px(size))
        .flex_none()
        .rounded(px((size * 0.28).round()))
        .bg(space_color(color_idx))
        .flex()
        .items_center()
        .justify_center();
    let white = rgb_to_hsla(rgb(0xffffff));
    match icon_idx.and_then(|i| SPACE_ICONS.get(i)) {
        Some((data, _)) => base.child(icon(data, (size * 0.62).round(), white)),
        None => {
            let initial = name
                .chars()
                .find(|c| c.is_alphanumeric())
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "S".into());
            base.text_size(px((size * 0.56).round()))
                .font_weight(FontWeight::BOLD)
                .text_color(white)
                .child(initial)
        }
    }
}
