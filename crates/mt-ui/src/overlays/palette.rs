//! Unified fuzzy Command Palette (`Cmd+K`) keyboard handling and modal rendering.

use crate::icons::{self, icon};
use crate::overlays::palette_items::PaletteRow;
use crate::state::{ActiveOverlay, MaterialApp};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

impl MaterialApp {
    pub(super) fn handle_palette_key(
        &mut self,
        mut query: String,
        selected: usize,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) {
        let rows = self.build_palette_rows(&query);
        let len = rows.len().min(30);
        match event.keystroke.key.as_str() {
            "down" if len > 0 => {
                self.overlay = ActiveOverlay::CommandPalette {
                    query,
                    selected: (selected + 1) % len,
                };
            }
            "up" if len > 0 => {
                self.overlay = ActiveOverlay::CommandPalette {
                    query,
                    selected: if selected == 0 { len - 1 } else { selected - 1 },
                };
            }
            "enter" => {
                if let Some(row) = rows.into_iter().nth(selected.min(len.saturating_sub(1))) {
                    self.execute_palette_cmd(row.cmd);
                }
            }
            "backspace" => {
                query.pop();
                self.overlay = ActiveOverlay::CommandPalette { query, selected: 0 };
            }
            _ => {
                if !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.control
                    && let Some(ch) = &event.keystroke.key_char
                {
                    query.push_str(ch);
                    self.overlay = ActiveOverlay::CommandPalette { query, selected: 0 };
                }
            }
        }
        cx.notify();
    }

    pub(super) fn render_command_palette(
        &self,
        query: &str,
        selected: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let rows = self.build_palette_rows(query);
        let shown: Vec<PaletteRow> = rows.into_iter().take(30).collect();
        let sel = selected.min(shown.len().saturating_sub(1));

        let mut list = div()
            .id("palette-list")
            .max_h(px(360.0))
            .overflow_y_scroll()
            .p(px(6.0))
            .flex()
            .flex_col()
            .gap(px(2.0));

        if shown.is_empty() {
            list = list.child(
                div()
                    .p(px(12.0))
                    .text_size(px(12.0))
                    .text_color(t.fg_subtle)
                    .child("No matching actions, themes, or history."),
            );
        } else {
            for (idx, row) in shown.into_iter().enumerate() {
                let is_sel = idx == sel;
                let cmd = row.cmd;
                list = list.child(
                    div()
                        .id(("pal-row", idx))
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .bg(if is_sel {
                            t.surface_selected
                        } else {
                            t.popover
                        })
                        .hover(|s| s.bg(t.surface_hover))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.execute_palette_cmd(cmd.clone());
                            cx.notify();
                        }))
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(5.0))
                                .bg(t.surface_raised)
                                .text_size(px(10.0))
                                .text_color(t.accent)
                                .child(row.category),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.fg)
                                        .child(row.title),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.0))
                                        .text_color(t.fg_subtle)
                                        .child(row.subtitle),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(t.fg_subtle)
                                .child(row.shortcut),
                        ),
                );
            }
        }

        let card = div()
            .id("palette-card")
            .w(px(560.0))
            .rounded(px(14.0))
            .bg(t.popover)
            .border_1()
            .border_color(t.border)
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(44.0))
                    .px(px(14.0))
                    .gap(px(10.0))
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .items_center()
                    .child(icon(icons::SEARCH, 15.0, t.accent))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.5))
                            .text_color(if query.is_empty() { t.fg_subtle } else { t.fg })
                            .child(if query.is_empty() {
                                "Search commands, themes, agents, spaces, or history…".to_string()
                            } else {
                                format!("{query}|")
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(t.fg_subtle)
                            .child("Esc"),
                    ),
            )
            .child(list)
            .into_any_element();

        self.wrap_modal_backdrop(card, 72.0, cx)
    }
}
