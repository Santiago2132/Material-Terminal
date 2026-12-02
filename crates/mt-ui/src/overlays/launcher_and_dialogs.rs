//! Quick Launcher (`+` menu), Rename modal, and floating Search bar.

use crate::icons::{self, icon};
use crate::overlays::settings_modal::mode_pill;
use crate::state::{ActiveOverlay, MaterialApp};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

impl MaterialApp {
    pub(super) fn render_quick_launcher(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let mut body = div()
            .p(px(6.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .id("ql-terminal")
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(t.surface_hover))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.overlay = ActiveOverlay::None;
                        app.create_tab_in_active_space(None, None, Vec::new());
                        cx.notify();
                    }))
                    .child(icon(icons::TERMINAL, 14.0, t.accent))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.5))
                            .text_color(t.fg)
                            .child("New Terminal"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(t.fg_subtle)
                            .child("⌘T"),
                    ),
            )
            .child(
                div()
                    .px(px(10.0))
                    .pt(px(8.0))
                    .pb(px(3.0))
                    .text_size(px(10.8))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.fg_subtle)
                    .child("Launch CLI Agent"),
            );

        let mut shortcut_idx = 1usize;
        for (idx, agent) in self.installed_agents.iter().take(10).enumerate() {
            let enabled = agent.installed;
            let hint = if enabled && shortcut_idx <= 9 {
                let s = shortcut_idx.to_string();
                shortcut_idx += 1;
                s
            } else if enabled {
                String::new()
            } else {
                "not installed".into()
            };
            let name = agent.name.to_string();
            let bin = agent.binary.to_string();
            let args: Vec<String> = agent.args.iter().map(|s| (*s).to_string()).collect();

            body = body.child(
                div()
                    .id(("ql-ag", idx))
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .cursor_pointer()
                    .hover(|s| if enabled { s.bg(t.surface_hover) } else { s })
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if !enabled {
                            return;
                        }
                        app.overlay = ActiveOverlay::None;
                        app.create_tab_in_active_space(
                            Some(name.clone()),
                            Some(bin.clone()),
                            args.clone(),
                        );
                        cx.notify();
                    }))
                    .child(icon(
                        icons::AGENT,
                        13.5,
                        if enabled { t.accent } else { t.fg_subtle },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.3))
                            .text_color(if enabled { t.fg } else { t.fg_subtle })
                            .child(agent.name),
                    )
                    .child(
                        div()
                            .text_size(px(10.8))
                            .text_color(t.fg_subtle)
                            .child(hint),
                    ),
            );
        }

        body = body
            .child(div().h(px(1.0)).mx(px(6.0)).my(px(5.0)).bg(t.border_subtle))
            .child(
                div()
                    .id("ql-new-space")
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(t.surface_hover))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.overlay = ActiveOverlay::None;
                        let dir = app.active_pane_dir();
                        app.create_space_with_pty(None, dir, None, Vec::new());
                        cx.notify();
                    }))
                    .child(icon(icons::FOLDER, 13.5, t.fg_muted))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.3))
                            .text_color(t.fg)
                            .child("New Space"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(t.fg_subtle)
                            .child("⇧⌘N"),
                    ),
            );

        let card = div()
            .id("ql-card")
            .w(px(310.0))
            .rounded(px(12.0))
            .bg(t.popover)
            .border_1()
            .border_color(t.border)
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(body)
            .into_any_element();

        self.wrap_modal_backdrop(card, 58.0, cx)
    }

    pub(super) fn render_rename_modal(&self, draft: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let card = div()
            .id("rename-card")
            .w(px(360.0))
            .p(px(16.0))
            .rounded(px(12.0))
            .bg(t.popover)
            .border_1()
            .border_color(t.border)
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.fg)
                            .child("Rename"),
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
                    .h(px(34.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border_focus)
                    .flex()
                    .items_center()
                    .text_size(px(12.8))
                    .text_color(t.fg)
                    .child(format!("{draft}|")),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(t.fg_subtle)
                    .child("Leave empty for automatic title. Press Enter to save."),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        mode_pill("rn-cancel", "Cancel", false, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.overlay = ActiveOverlay::None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(mode_pill("rn-save", "Save", true, t).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.commit_rename();
                            cx.notify();
                        },
                    ))),
            )
            .into_any_element();

        self.wrap_modal_backdrop(card, 120.0, cx)
    }

    pub(super) fn render_search_overlay(
        &self,
        query: &str,
        _active_idx: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let matches = self
            .workspace
            .active_pane_id()
            .and_then(|pid| self.ptys.get(&pid))
            .map(|pty| {
                let q = query.trim().to_ascii_lowercase();
                if q.is_empty() {
                    0
                } else {
                    pty.engine()
                        .lock()
                        .blocks()
                        .iter()
                        .filter(|b| b.matches_query(&q))
                        .count()
                }
            })
            .unwrap_or(0);

        div()
            .id("mt-search-bar")
            .absolute()
            .top(px(52.0))
            .right(px(20.0))
            .w(px(340.0))
            .h(px(36.0))
            .px(px(10.0))
            .gap(px(8.0))
            .rounded(px(9.0))
            .bg(t.popover)
            .border_1()
            .border_color(t.border_focus)
            .flex()
            .items_center()
            .child(icon(icons::SEARCH, 13.5, t.accent))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.2))
                    .text_color(if query.is_empty() { t.fg_subtle } else { t.fg })
                    .child(if query.is_empty() {
                        "Find in blocks…".to_string()
                    } else {
                        format!("{query}|")
                    }),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(t.fg_subtle)
                    .child(format!("{matches} hits")),
            )
            .child(
                div()
                    .id("search-close")
                    .size(px(18.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(t.surface_hover))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.overlay = ActiveOverlay::None;
                        cx.notify();
                    }))
                    .child(icon(icons::CLOSE, 11.0, t.fg_subtle)),
            )
            .into_any_element()
    }
}
