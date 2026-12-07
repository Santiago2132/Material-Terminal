//! Space identity editor modal: rename, pick a predefined icon, and pick a color.

use crate::icons::{self, icon};
use crate::overlays::settings_modal::mode_pill;
use crate::space_style::{SPACE_COLORS, SPACE_ICONS, space_avatar, space_color};
use crate::state::{ActiveOverlay, MaterialApp};
use crate::theme::with_alpha;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb, rgb_to_hsla,
};

impl MaterialApp {
    /// Opens the Space editor pre-filled with the Space's current identity.
    pub fn open_space_editor(&mut self, space_id: u64) {
        if let Some(sp) = self.workspace.spaces.iter().find(|s| s.id == space_id) {
            self.overlay = ActiveOverlay::EditSpace {
                space_id,
                draft: sp.name.clone(),
                icon: sp.icon_idx,
                color: sp.color_idx,
            };
        }
    }

    /// Applies the editor draft to the Space and persists the session.
    pub fn commit_space_editor(&mut self) {
        let ActiveOverlay::EditSpace {
            space_id,
            draft,
            icon,
            color,
        } = std::mem::take(&mut self.overlay)
        else {
            return;
        };
        if let Some(sp) = self.workspace.spaces.iter_mut().find(|s| s.id == space_id) {
            let clean = draft.trim();
            if !clean.is_empty() {
                sp.name = clean.to_string();
            }
            sp.icon_idx = icon;
            sp.color_idx = color % SPACE_COLORS.len();
        }
        self.persist_session();
    }

    fn update_space_draft(&mut self, f: impl FnOnce(&mut String, &mut Option<usize>, &mut usize)) {
        if let ActiveOverlay::EditSpace {
            draft, icon, color, ..
        } = &mut self.overlay
        {
            f(draft, icon, color);
        }
    }

    pub(super) fn handle_space_editor_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        match ks.key.as_str() {
            "enter" => self.commit_space_editor(),
            "backspace" if ks.modifiers.alt => self.update_space_draft(|d, _, _| {
                let trimmed = d.trim_end().len();
                let cut = d[..trimmed].rfind(char::is_whitespace).map_or(0, |i| i + 1);
                d.truncate(cut);
            }),
            "backspace" => self.update_space_draft(|d, _, _| {
                d.pop();
            }),
            "tab" => {
                let step = if ks.modifiers.shift {
                    SPACE_COLORS.len() - 1
                } else {
                    1
                };
                self.update_space_draft(|_, _, c| *c = (*c + step) % SPACE_COLORS.len());
            }
            _ => {
                if !ks.modifiers.platform
                    && !ks.modifiers.control
                    && let Some(ch) = ks.key_char.clone()
                    && !ch.chars().any(char::is_control)
                {
                    self.update_space_draft(|d, _, _| {
                        if d.chars().count() < 40 {
                            d.push_str(&ch);
                        }
                    });
                }
            }
        }
        cx.notify();
    }

    pub(super) fn render_space_editor(
        &self,
        draft: &str,
        icon_sel: Option<usize>,
        color_sel: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let accent = space_color(color_sel);
        let preview_name = if draft.trim().is_empty() {
            "Space"
        } else {
            draft
        };

        // Header with live preview avatar + editable name field
        let name_row = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(space_avatar(preview_name, color_sel, icon_sel, 44.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(section_label("Name", t.fg_subtle))
                    .child(
                        div()
                            .h(px(34.0))
                            .px(px(10.0))
                            .rounded(px(8.0))
                            .bg(t.surface)
                            .border_1()
                            .border_color(accent)
                            .flex()
                            .items_center()
                            .text_size(px(13.0))
                            .text_color(if draft.is_empty() { t.fg_subtle } else { t.fg })
                            .child(if draft.is_empty() {
                                "Type a name…".to_string()
                            } else {
                                format!("{draft}|")
                            }),
                    ),
            );

        // Color swatches
        let mut colors = div().flex().flex_wrap().gap(px(8.0));
        for (idx, (hex, _label)) in SPACE_COLORS.iter().enumerate() {
            let selected = idx == color_sel;
            colors = colors.child(
                div()
                    .id(("sp-color", idx))
                    .size(px(26.0))
                    .rounded_full()
                    .border_2()
                    .border_color(if selected { t.fg } else { t.popover })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.update_space_draft(|_, _, c| *c = idx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(18.0))
                            .rounded_full()
                            .bg(rgb_to_hsla(rgb(*hex)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(selected, |el| {
                                el.child(icon(icons::CHECK, 11.0, rgb_to_hsla(rgb(0xffffff))))
                            }),
                    ),
            );
        }

        // Icon grid (first tile = name initial)
        let mut icon_grid = div().flex().flex_wrap().gap(px(6.0));
        icon_grid = icon_grid.child(
            icon_tile("sp-icon-letter", icon_sel.is_none(), accent, t)
                .on_click(cx.listener(|app, _, _, cx| {
                    app.update_space_draft(|_, i, _| *i = None);
                    cx.notify();
                }))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if icon_sel.is_none() {
                            accent
                        } else {
                            t.fg_muted
                        })
                        .child("Aa"),
                ),
        );
        for (idx, (data, _label)) in SPACE_ICONS.iter().enumerate() {
            let selected = icon_sel == Some(idx);
            icon_grid = icon_grid.child(
                icon_tile(("sp-icon", idx), selected, accent, t)
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.update_space_draft(|_, i, _| *i = Some(idx));
                        cx.notify();
                    }))
                    .child(icon(data, 16.0, if selected { accent } else { t.fg_muted })),
            );
        }

        let card = div()
            .id("space-editor-card")
            .w(px(420.0))
            .p(px(18.0))
            .rounded(px(14.0))
            .bg(t.popover)
            .border_1()
            .border_color(t.border)
            .flex()
            .flex_col()
            .gap(px(16.0))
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
                            .child("Edit Space"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(t.fg_subtle)
                            .child("Esc"),
                    ),
            )
            .child(name_row)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(section_label("Color  ·  Tab to cycle", t.fg_subtle))
                    .child(colors),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(section_label("Icon", t.fg_subtle))
                    .child(icon_grid),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        mode_pill("sp-cancel", "Cancel", false, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.overlay = ActiveOverlay::None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(mode_pill("sp-save", "Save", true, t).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.commit_space_editor();
                            cx.notify();
                        },
                    ))),
            )
            .into_any_element();

        self.wrap_modal_backdrop(card, 90.0, cx)
    }
}

fn section_label(text: &'static str, color: gpui::Hsla) -> impl IntoElement {
    div()
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(text)
}

fn icon_tile(
    id: impl Into<gpui::ElementId>,
    selected: bool,
    accent: gpui::Hsla,
    t: crate::theme::UiTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(36.0))
        .rounded(px(9.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .border_1()
        .border_color(if selected { accent } else { t.border_subtle })
        .bg(if selected {
            with_alpha(accent, 0.16)
        } else {
            t.surface
        })
        .hover(|s| s.bg(t.surface_hover))
}
