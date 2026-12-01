//! Settings & Theme Picker modal (`Cmd+,`) with live palette previews and font/mode controls.

use crate::state::{ActiveOverlay, MaterialApp};
use crate::theme::{UiTheme, to_hsla};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use mt_core::{BuiltinTheme, PaneMode};

impl MaterialApp {
    pub(super) fn render_settings_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let active_id = self.tokens.id.clone();

        let mut theme_grid = div().flex().flex_wrap().gap(px(8.0));
        for (idx, builtin) in BuiltinTheme::ALL.iter().enumerate() {
            let tok = builtin.tokens();
            let id = tok.id.clone();
            let is_active = id == active_id;
            theme_grid = theme_grid.child(
                div()
                    .id(("set-th", idx))
                    .w(px(148.0))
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
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.switch_theme(&id);
                        cx.notify();
                    }))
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
                    ),
            );
        }

        let default_mode = self.config.window.default_pane_mode;
        let card = div()
            .id("settings-card")
            .w(px(520.0))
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
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(t.fg_subtle)
                            .child("Color Theme"),
                    )
                    .child(theme_grid),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.fg_muted)
                            .child("Default Pane Mode"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                mode_pill(
                                    "set-mode-blocks",
                                    "Blocks",
                                    default_mode == PaneMode::Blocks,
                                    t,
                                )
                                .on_click(cx.listener(
                                    |app, _, _, cx| {
                                        app.config.window.default_pane_mode = PaneMode::Blocks;
                                        let _ = app.config_manager.save(&app.config);
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                mode_pill(
                                    "set-mode-stream",
                                    "Stream",
                                    default_mode == PaneMode::Stream,
                                    t,
                                )
                                .on_click(cx.listener(
                                    |app, _, _, cx| {
                                        app.config.window.default_pane_mode = PaneMode::Stream;
                                        let _ = app.config_manager.save(&app.config);
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.fg_muted)
                            .child(format!(
                                "Terminal Font: {} · {:.1}px",
                                self.config.font.family, self.config.font.size
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                mode_pill("set-font-dec", "A-", false, t).on_click(cx.listener(
                                    |app, _, _, cx| {
                                        app.config.font.size =
                                            (app.config.font.size - 0.5).max(9.0);
                                        let _ = app.config_manager.save(&app.config);
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(mode_pill("set-font-inc", "A+", false, t).on_click(
                                cx.listener(|app, _, _, cx| {
                                    app.config.font.size = (app.config.font.size + 0.5).min(28.0);
                                    let _ = app.config_manager.save(&app.config);
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .pt(px(4.0))
                    .child(
                        mode_pill("set-open-toml", "Open config.toml", false, t).on_click(
                            cx.listener(|app, _, _, cx| {
                                app.open_config_file();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(mode_pill("set-done", "Done", true, t).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.overlay = ActiveOverlay::None;
                            cx.notify();
                        },
                    ))),
            )
            .into_any_element();

        self.wrap_modal_backdrop(card, 84.0, cx)
    }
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
        .px(px(12.0))
        .rounded(px(7.0))
        .bg(if primary { t.accent } else { t.surface_raised })
        .border_1()
        .border_color(if primary { t.accent } else { t.border })
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if primary { t.accent_fg } else { t.fg })
        .hover(|s| if primary { s } else { s.bg(t.surface_hover) })
        .child(label)
}
