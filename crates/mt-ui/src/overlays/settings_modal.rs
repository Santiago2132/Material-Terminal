//! Settings Studio modal (`Cmd+,`):
//! tabbed Material configuration for Themes, Free Fonts & Formats, and Terminal behavior.

use crate::state::{ActiveOverlay, MaterialApp, SettingsTab};
use crate::theme::{UiTheme, to_hsla};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use mt_core::{AppConfig, BuiltinTheme};

impl MaterialApp {
    pub(super) fn render_settings_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let tab = self.settings_tab;

        let tabs_bar = div()
            .flex()
            .gap(px(6.0))
            .p(px(4.0))
            .rounded(px(9.0))
            .bg(t.surface)
            .border_1()
            .border_color(t.border_subtle)
            .child(
                settings_tab_btn("set-tab-themes", "Themes", tab == SettingsTab::Themes, t)
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.settings_tab = SettingsTab::Themes;
                        cx.notify();
                    })),
            )
            .child(
                settings_tab_btn(
                    "set-tab-fonts",
                    "Fonts & Format",
                    tab == SettingsTab::Fonts,
                    t,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    app.settings_tab = SettingsTab::Fonts;
                    cx.notify();
                })),
            )
            .child(
                settings_tab_btn("set-tab-term", "Terminal", tab == SettingsTab::Terminal, t)
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.settings_tab = SettingsTab::Terminal;
                        cx.notify();
                    })),
            );

        let body = match tab {
            SettingsTab::Themes => self.render_settings_themes_tab(cx),
            SettingsTab::Fonts => self.render_settings_fonts_tab(cx),
            SettingsTab::Terminal => self.render_settings_terminal_tab(cx),
        };

        let card = div()
            .id("settings-card")
            .w(px(630.0))
            .max_h(px(680.0))
            .p(px(18.0))
            .rounded(px(14.0))
            .bg(t.popover)
            .border_1()
            .border_color(t.border)
            .flex()
            .flex_col()
            .gap(px(14.0))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.fg)
                            .child("Material Terminal Settings"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(t.fg_subtle)
                            .child("Esc"),
                    ),
            )
            .child(tabs_bar)
            .child(
                div()
                    .id("settings-scroll-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pr(px(4.0))
                    .child(body),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .pt(px(6.0))
                    .border_t_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                mode_pill("set-open-toml", "Open config.toml", false, t).on_click(
                                    cx.listener(|app, _, _, cx| {
                                        app.open_config_file();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(mode_pill("set-reset", "Reset Defaults", false, t).on_click(
                                cx.listener(|app, _, _, cx| {
                                    app.config = AppConfig::default();
                                    app.tokens = app.config_manager.active_tokens();
                                    app.switch_theme(&app.config.theme.clone());
                                    let _ = app.config_manager.save(&app.config);
                                    app.show_toast("Restored default settings");
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(mode_pill("set-done", "Done", true, t).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.overlay = ActiveOverlay::None;
                            cx.notify();
                        },
                    ))),
            )
            .into_any_element();

        self.wrap_modal_backdrop(card, 52.0, cx)
    }

    fn render_settings_themes_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let active_id = self.tokens.id.clone();

        let mut theme_grid = div().flex().flex_wrap().gap(px(8.0));
        for (idx, builtin) in BuiltinTheme::ALL.iter().enumerate() {
            let tok = builtin.tokens();
            let id = tok.id.clone();
            let is_active = id == active_id;
            theme_grid = theme_grid.child(theme_card(("set-th", idx), tok, is_active, t).on_click(
                cx.listener(move |app, _, _, cx| {
                    app.switch_theme(&id);
                    cx.notify();
                }),
            ));
        }

        for (idx, tok) in self.config_manager.custom_themes().into_iter().enumerate() {
            let id = tok.id.clone();
            let is_active = id == active_id;
            theme_grid =
                theme_grid.child(theme_card(("set-cth", idx), tok, is_active, t).on_click(
                    cx.listener(move |app, _, _, cx| {
                        app.switch_theme(&id);
                        cx.notify();
                    }),
                ));
        }

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(t.fg_subtle)
                    .child("Material Tonal Craft Palettes (custom .toml in ~/.config/material-terminal/themes/)"),
            )
            .child(theme_grid)
            .into_any_element()
    }
}

fn settings_tab_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    t: UiTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_1()
        .h(px(28.0))
        .rounded(px(7.0))
        .bg(if active {
            t.surface_selected
        } else {
            t.surface
        })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(if active { t.fg } else { t.fg_muted })
        .hover(|s| if active { s } else { s.bg(t.surface_hover) })
        .child(label)
}

fn theme_card(
    id: impl Into<gpui::ElementId>,
    tok: mt_core::ThemeTokens,
    is_active: bool,
    t: UiTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(140.0))
        .p(px(9.0))
        .rounded(px(9.0))
        .bg(to_hsla(tok.surface))
        .border_1()
        .border_color(if is_active {
            t.accent
        } else {
            to_hsla(tok.border)
        })
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(div().size(px(10.0)).rounded_full().bg(to_hsla(tok.accent)))
                .child(div().size(px(10.0)).rounded_full().bg(to_hsla(tok.done)))
                .child(
                    div()
                        .size(px(10.0))
                        .rounded_full()
                        .bg(to_hsla(tok.attention)),
                )
                .child(div().size(px(10.0)).rounded_full().bg(to_hsla(tok.error))),
        )
        .child(
            div()
                .text_size(px(11.8))
                .font_weight(FontWeight::MEDIUM)
                .text_color(to_hsla(tok.fg))
                .child(tok.name),
        )
}

pub(super) fn mode_pill(
    id: &'static str,
    label: &'static str,
    primary: bool,
    t: UiTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(11.0))
        .rounded(px(7.0))
        .bg(if primary { t.accent } else { t.surface_raised })
        .border_1()
        .border_color(if primary { t.accent } else { t.border })
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(11.8))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if primary { t.accent_fg } else { t.fg })
        .hover(|s| if primary { s } else { s.bg(t.surface_hover) })
        .child(label)
}
