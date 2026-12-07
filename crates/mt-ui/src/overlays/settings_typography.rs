//! Typography & Free Fonts tab for Settings Studio:
//! live monospace preview and free/open-source Monospace & UI font pickers.

use crate::overlays::font_catalog::{
    FREE_MONO_FONTS, FREE_UI_FONTS, is_font_installed, open_external_url, resolve_ui_font_family,
};
use crate::state::MaterialApp;
use crate::theme::with_alpha;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

impl MaterialApp {
    pub(super) fn render_settings_fonts_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let active_mono = self.config.font.family.clone();
        let active_ui = self.config.font.ui_family.clone();
        let font_sz = self.config.font.size;
        let line_h = self.config.font.line_height;
        let ligatures = self.config.font.ligatures;
        let radius = self.config.window.corner_radius;

        let preview =
            div()
                .p(px(12.0))
                .rounded(px(radius.clamp(4.0, 16.0)))
                .bg(t.surface)
                .border_1()
                .border_color(t.border)
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.fg_subtle)
                                .child(format!(
                                    "Live Preview · {} {:.1}px · LH {:.2}",
                                    active_mono, font_sz, line_h
                                )),
                        )
                        .child(div().text_size(px(10.5)).text_color(t.accent).child(
                            if ligatures {
                                "Ligatures ON"
                            } else {
                                "Ligatures OFF"
                            },
                        )),
                )
                .child(
                    div()
                        .font_family(active_mono.clone())
                        .text_size(px(font_sz.clamp(10.0, 20.0)))
                        .line_height(px(font_sz.clamp(10.0, 20.0) * line_h))
                        .text_color(t.fg)
                        .child("fn launch() -> Result<bool> { x != 0 && a => b }"),
                )
                .child(
                    div()
                        .font_family(active_mono.clone())
                        .text_size(px((font_sz - 1.0).clamp(10.0, 18.0)))
                        .text_color(t.fg_muted)
                        .child("0123456789  ===  !==  >=  <=  ::  ->  ~/projects/material"),
                );

        let mut mono_grid = div().flex().flex_wrap().gap(px(7.0));
        for (idx, opt) in FREE_MONO_FONTS.iter().enumerate() {
            let is_sel = active_mono.eq_ignore_ascii_case(opt.family);
            let installed = is_font_installed(&self.installed_fonts, opt.family);
            let fam = opt.family.to_string();
            let url = opt.download_url;

            mono_grid = mono_grid.child(
                div()
                    .id(("set-mono", idx))
                    .w(px(190.0))
                    .p(px(8.0))
                    .rounded(px(9.0))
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
                    .gap(px(3.0))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.config.font.family = fam.clone();
                        let _ = app.config_manager.save(&app.config);
                        app.show_toast(format!("Terminal font: {fam}"));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(opt.family)
                                    .text_size(px(12.2))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if is_sel { t.accent } else { t.fg })
                                    .child(opt.display_name),
                            )
                            .when(installed, |el| {
                                el.child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(with_alpha(t.done, 0.18))
                                        .text_size(px(9.5))
                                        .text_color(t.done)
                                        .child("Ready"),
                                )
                            })
                            .when(!installed && !url.is_empty(), |el| {
                                el.child(
                                    div()
                                        .id(("set-mono-dl", idx))
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(t.surface_raised)
                                        .text_size(px(9.5))
                                        .text_color(t.accent)
                                        .hover(|s| s.bg(t.surface_selected))
                                        .on_click(cx.listener(move |app, _, _, cx| {
                                            cx.stop_propagation();
                                            open_external_url(url);
                                            app.show_toast(format!("Opening free download: {url}"));
                                            cx.notify();
                                        }))
                                        .child("Free ↗"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.2))
                            .text_color(t.fg_subtle)
                            .child(opt.note)
                            .child(opt.license),
                    ),
            );
        }

        let mut ui_row = div().flex().flex_wrap().gap(px(6.0));
        for (idx, opt) in FREE_UI_FONTS.iter().enumerate() {
            let resolved = resolve_ui_font_family(opt.family);
            let is_sel = active_ui.eq_ignore_ascii_case(&resolved)
                || (opt.family == "system" && active_ui == ".SystemUIFont");
            let label = opt.display_name;
            let fam_for_click = resolved.clone();
            ui_row = ui_row.child(
                div()
                    .id(("set-ui-font", idx))
                    .h(px(26.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .bg(if is_sel { t.accent } else { t.surface })
                    .border_1()
                    .border_color(if is_sel { t.accent } else { t.border_subtle })
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_sel { t.accent_fg } else { t.fg_muted })
                    .hover(|s| if is_sel { s } else { s.bg(t.surface_hover) })
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.config.font.ui_family = fam_for_click.clone();
                        let _ = app.config_manager.save(&app.config);
                        app.show_toast(format!("Interface font: {label}"));
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(preview)
            .child(section_block(
                "Free & Open-Source Terminal Fonts",
                t.fg_subtle,
                mono_grid,
            ))
            .child(section_block("Interface Font (Free)", t.fg_subtle, ui_row))
            .child(self.render_settings_format_section(cx))
            .into_any_element()
    }
}

fn section_block(
    title: &'static str,
    color: gpui::Hsla,
    body: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color)
                .child(title),
        )
        .child(body)
}
