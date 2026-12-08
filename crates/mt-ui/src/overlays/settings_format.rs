//! Layout & text formatting controls (density presets, size, line height, ligatures, corners)
//! rendered inside the Settings Studio "Fonts & Format" tab.

use crate::overlays::font_catalog::{FORMAT_PRESETS, active_format_preset_id, apply_format_preset};
use crate::overlays::settings_modal::mode_pill;
use crate::state::MaterialApp;
use crate::theme::with_alpha;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

impl MaterialApp {
    pub(super) fn render_settings_format_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let font_sz = self.config.font.size;
        let line_h = self.config.font.line_height;
        let ligatures = self.config.font.ligatures;
        let radius = self.config.window.corner_radius;
        let active_preset = active_format_preset_id(&self.config);

        let mut preset_row = div().flex().gap(px(8.0));
        for (idx, preset) in FORMAT_PRESETS.iter().copied().enumerate() {
            let is_sel = active_preset == Some(preset.id);
            preset_row = preset_row.child(
                div()
                    .id(("set-preset", idx))
                    .flex_1()
                    .p(px(8.0))
                    .rounded(px(8.0))
                    .bg(if is_sel {
                        with_alpha(t.accent, 0.14)
                    } else {
                        t.surface
                    })
                    .border_1()
                    .border_color(if is_sel { t.accent } else { t.border_subtle })
                    .cursor_pointer()
                    .hover(|s| s.bg(t.surface_hover))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        apply_format_preset(&mut app.config, preset);
                        let _ = app.config_manager.save(&app.config);
                        app.show_toast(format!("Format preset: {}", preset.label));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_sel { t.accent } else { t.fg })
                            .child(preset.label),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(t.fg_subtle)
                            .child(preset.desc),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.fg_subtle)
                            .child("Layout & Spacing Format"),
                    )
                    .child(preset_row),
            )
            .child(format_row(
                format!("Terminal Size · {:.1}px", font_sz),
                t.fg_muted,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        mode_pill("set-sz-dec", "A-", false, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.config.font.size = (app.config.font.size - 0.5).max(9.0);
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        mode_pill("set-sz-inc", "A+", false, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.config.font.size = (app.config.font.size + 0.5).min(28.0);
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            },
                        )),
                    ),
            ))
            .child(format_row(
                format!("Line Height · {:.2}×", line_h),
                t.fg_muted,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(mode_pill("set-lh-dec", "−", false, t).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.config.font.line_height =
                                ((app.config.font.line_height - 0.06).max(1.10) * 100.0).round()
                                    / 100.0;
                            let _ = app.config_manager.save(&app.config);
                            cx.notify();
                        },
                    )))
                    .child(mode_pill("set-lh-inc", "+", false, t).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.config.font.line_height =
                                ((app.config.font.line_height + 0.06).min(1.90) * 100.0).round()
                                    / 100.0;
                            let _ = app.config_manager.save(&app.config);
                            cx.notify();
                        },
                    ))),
            ))
            .child(format_row(
                "Font Ligatures (=> !== ->)".to_string(),
                t.fg_muted,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        mode_pill("set-lig-on", "On", ligatures, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.config.font.ligatures = true;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        mode_pill("set-lig-off", "Off", !ligatures, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.config.font.ligatures = false;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            },
                        )),
                    ),
            ))
            .child(format_row(
                format!("Card Corners · {:.0}px", radius),
                t.fg_muted,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(corner_btn(
                        "set-rad-sharp",
                        "Sharp",
                        4.0,
                        radius <= 6.0,
                        t,
                        cx,
                    ))
                    .child(corner_btn(
                        "set-rad-soft",
                        "Soft",
                        10.0,
                        radius > 6.0 && radius <= 12.0,
                        t,
                        cx,
                    ))
                    .child(corner_btn(
                        "set-rad-round",
                        "Round",
                        16.0,
                        radius > 12.0,
                        t,
                        cx,
                    )),
            ))
            .into_any_element()
    }
}

fn corner_btn(
    id: &'static str,
    label: &'static str,
    val: f32,
    active: bool,
    t: crate::theme::UiTheme,
    cx: &mut Context<MaterialApp>,
) -> impl IntoElement {
    mode_pill(id, label, active, t).on_click(cx.listener(move |app, _, _, cx| {
        app.config.window.corner_radius = val;
        let _ = app.config_manager.save(&app.config);
        cx.notify();
    }))
}

fn format_row(label: String, color: gpui::Hsla, right: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_size(px(12.0)).text_color(color).child(label))
        .child(right)
}
