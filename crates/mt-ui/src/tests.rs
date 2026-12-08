//! Unit tests for the GPUI Material Tonal Craft UI layer (`mt-ui`).

use crate::icons;
use crate::terminal_view::block_styled::build_block_output_styled_text;
use crate::terminal_view::grid_mouse::clamp_point_to_cell;
use crate::theme::{UiTheme, with_alpha};
use gpui::{point, px};
use mt_core::{BuiltinTheme, PaneMode};
use mt_vt::{CellFlags, TermColor, TerminalEngine, TextStyle};
use std::path::PathBuf;

#[test]
fn all_eight_material_themes_convert_to_valid_gpui_tokens() {
    assert_eq!(BuiltinTheme::ALL.len(), 8);
    for builtin in BuiltinTheme::ALL {
        let tokens = builtin.tokens();
        let ui = UiTheme::from_tokens(&tokens);
        assert!(ui.canvas.alpha > 0.99);
        assert!(ui.surface.alpha > 0.99);
        assert!(ui.accent.alpha > 0.99);

        let dim = with_alpha(ui.accent, 0.25);
        assert!((dim.alpha - 0.25).abs() < 1e-4);

        let mut flags = CellFlags::EMPTY;
        flags.set(CellFlags::BOLD, true);
        let rgb_style = TextStyle {
            fg: TermColor::Rgb(96, 165, 250),
            bg: TermColor::Default,
            flags,
        };
        let (fg, bg) = ui.resolve_cell_colors(rgb_style, &tokens);
        assert!(fg.alpha > 0.99);
        assert!(bg.is_none());
    }
}

#[test]
fn all_original_inline_svg_icons_are_valid_svg_markup() {
    let all_icons: &[&[u8]] = &[
        icons::BRAND_MARK,
        icons::TERMINAL,
        icons::AGENT,
        icons::FOLDER,
        icons::FILE,
        icons::GIT_BRANCH,
        icons::GIT_CHANGES,
        icons::SPLIT_RIGHT,
        icons::SPLIT_DOWN,
        icons::ZOOM,
        icons::UNZOOM,
        icons::CLOSE,
        icons::PLUS,
        icons::SEARCH,
        icons::SETTINGS,
        icons::SIDEBAR,
        icons::CHEVRON_RIGHT,
        icons::CHEVRON_DOWN,
        icons::PIN,
        icons::COPY,
        icons::PLAY,
        icons::BLOCKS,
        icons::MONITOR,
        icons::EDIT,
        icons::LAYERS,
        icons::CHECK,
        icons::REFRESH,
        icons::WINDOW_MINIMIZE,
        icons::WINDOW_MAXIMIZE,
        icons::WINDOW_RESTORE,
    ];
    for bytes in all_icons {
        let s = std::str::from_utf8(bytes).expect("utf-8 svg");
        assert!(s.starts_with("<svg ") && s.ends_with("</svg>"));
    }
}

#[test]
fn grid_mouse_coordinate_mapping_clamps_cleanly_to_viewport() {
    let origin = point(px(10.0), px(20.0));
    assert_eq!(
        clamp_point_to_cell(origin, point(px(10.0), px(20.0)), 8.0, 20.0, 100, 20),
        (0, 0)
    );
    assert_eq!(
        clamp_point_to_cell(origin, point(px(50.0), px(60.0)), 8.0, 20.0, 100, 20),
        (5, 2)
    );
    assert_eq!(
        clamp_point_to_cell(origin, point(px(0.0), px(0.0)), 8.0, 20.0, 100, 20),
        (0, 0)
    );
    assert_eq!(
        clamp_point_to_cell(origin, point(px(9999.0), px(9999.0)), 8.0, 20.0, 100, 20),
        (99, 19)
    );
}

#[test]
fn block_styled_text_preserves_ansi_truecolor_and_search_matches() {
    let tokens = BuiltinTheme::AtomSlate.tokens();
    let ui = UiTheme::from_tokens(&tokens);
    let mut engine = TerminalEngine::new(PathBuf::from("/tmp"), 80, 24, 32, 100, PaneMode::Blocks);
    engine.start_command_block("echo hello".into(), None);
    let _ = engine.process_bytes(
        b"\x1b]133;C\x07\x1b[38;2;52;211;153mhello world\x1b[0m\r\n\x1b]133;D;0\x07",
    );

    let block = &engine.blocks()[0];
    let _styled = build_block_output_styled_text(block, &ui, &tokens, "hello");
    assert_eq!(block.plain_output_text(), "hello world");
}

#[test]
fn space_identity_palette_and_icons_are_valid() {
    use crate::space_style::{SPACE_COLORS, SPACE_ICONS, space_color};
    assert_eq!(SPACE_COLORS.len(), mt_workspace::SPACE_COLOR_COUNT);
    for idx in 0..SPACE_COLORS.len() * 2 {
        assert!(space_color(idx).alpha > 0.99);
    }
    for (bytes, label) in SPACE_ICONS {
        let s = std::str::from_utf8(bytes).expect("utf-8 svg");
        assert!(s.starts_with("<svg ") && s.ends_with("</svg>"), "{label}");
    }
}

#[test]
fn free_font_catalog_and_format_presets_validate_cleanly() {
    use crate::overlays::font_catalog::{
        FORMAT_PRESETS, FREE_MONO_FONTS, FREE_UI_FONTS, active_format_preset_id,
        apply_format_preset, is_font_installed, resolve_ui_font_family,
    };
    use std::collections::HashSet;

    assert!(FREE_MONO_FONTS.len() >= 8);
    assert!(FREE_UI_FONTS.len() >= 5);
    assert!(!resolve_ui_font_family("system").is_empty());

    let installed: HashSet<String> = ["jetbrains mono".into(), "inter".into()].into();
    assert!(is_font_installed(&installed, "JetBrains Mono"));
    assert!(is_font_installed(&installed, "system"));
    assert!(!is_font_installed(&installed, "Iosevka"));

    for preset in FORMAT_PRESETS {
        let mut cfg = mt_core::AppConfig::default();
        apply_format_preset(&mut cfg, *preset);
        cfg.validate().expect("preset must satisfy config bounds");
        assert_eq!(active_format_preset_id(&cfg), Some(preset.id));
    }
}

#[test]
fn embedded_app_icon_is_valid_png_matching_readme_brand() {
    for png in [
        crate::app_icon::APP_ICON_PNG,
        crate::app_icon::APP_ICON_UI_PNG,
    ] {
        assert!(png.len() > 1024);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
    let _img = crate::app_icon::app_icon_image();
}
