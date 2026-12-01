//! Framed Pane Workspace renderer: recursive SplitTree, Zoom mode, 10px rounded pane cards
//! on `canvas` with 30px hover-action Pane Headers, and hybrid Block/Stream body hosting.

use crate::icons::{self, icon};
use crate::sidebar::status_dot;
use crate::state::{ActiveOverlay, MaterialApp, RenameTarget};
use crate::theme::{UiTheme, with_alpha};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use mt_core::PaneMode;
use mt_workspace::{ActivityStatus, PaneNode, SplitAxis, compact_home_path};

impl MaterialApp {
    pub fn render_workspace_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let Some(space) = self.workspace.active_space() else {
            return div().flex_1().bg(t.canvas).into_any_element();
        };
        let Some(tab) = space.active_tab_ref() else {
            return div().flex_1().bg(t.canvas).into_any_element();
        };

        let focused_pane = tab.focused_pane;
        let pane_count = tab.root.leaf_count();
        let pane_area = if let Some(zoomed) = tab.zoomed_pane {
            self.render_pane_card(zoomed, focused_pane == zoomed, pane_count, true, cx)
        } else {
            self.render_pane_node(&tab.root, focused_pane, pane_count, cx)
        };

        let mut body = div()
            .id("mt-work-body")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(t.canvas)
            .p(px(8.0))
            .gap(px(8.0))
            .flex()
            .flex_row()
            .child(div().flex_1().min_w_0().min_h_0().child(pane_area));

        if space.inspector_open {
            body = body.child(self.render_inspector_drawer(cx));
        }

        body.into_any_element()
    }

    fn render_pane_node(
        &self,
        node: &PaneNode,
        focused_pane: u64,
        pane_count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match node {
            PaneNode::Leaf(pid) => {
                self.render_pane_card(*pid, *pid == focused_pane, pane_count, false, cx)
            }
            PaneNode::Split {
                axis,
                first,
                second,
                ..
            } => {
                let first_el = self.render_pane_node(first, focused_pane, pane_count, cx);
                let second_el = self.render_pane_node(second, focused_pane, pane_count, cx);
                let container = match axis {
                    SplitAxis::Vertical => div().flex_row(),
                    SplitAxis::Horizontal => div().flex_col(),
                };
                container
                    .size_full()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .gap(px(8.0))
                    .child(div().flex_1().min_w_0().min_h_0().child(first_el))
                    .child(div().flex_1().min_w_0().min_h_0().child(second_el))
                    .into_any_element()
            }
        }
    }

    fn render_pane_card(
        &self,
        pane_id: u64,
        is_focused: bool,
        pane_count: usize,
        is_zoomed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let border_col = if is_focused { t.border_focus } else { t.border };

        div()
            .id(("mt-pane-card", pane_id))
            .size_full()
            .min_w_0()
            .min_h_0()
            .rounded(px(self.config.window.corner_radius))
            .bg(t.surface)
            .border_1()
            .border_color(border_col)
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, _, window, cx| {
                    if app.workspace.active_pane_id() != Some(pane_id) {
                        app.workspace.focus_pane(pane_id);
                        app.refresh_active_inspector();
                        cx.notify();
                    }
                    window.focus(&app.focus_handle, cx);
                }),
            )
            .child(self.render_pane_header(pane_id, is_focused, pane_count, is_zoomed, cx))
            .child(self.render_pane_content(pane_id, is_focused, cx))
            .into_any_element()
    }

    fn render_pane_header(
        &self,
        pane_id: u64,
        is_focused: bool,
        pane_count: usize,
        is_zoomed: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let meta = self.workspace.panes.get(&pane_id);
        let title = meta
            .map(|m| m.display_title())
            .unwrap_or_else(|| "Terminal".into());
        let custom_draft = meta
            .and_then(|m| m.custom_title.clone())
            .unwrap_or_default();
        let cwd = meta
            .map(|m| compact_home_path(&m.current_dir))
            .unwrap_or_default();
        let is_agent = meta.is_some_and(|m| m.program.is_agent());
        let status = meta.map(|m| m.status).unwrap_or(ActivityStatus::Idle);
        let mode = meta.map(|m| m.mode).unwrap_or(PaneMode::Blocks);
        let in_alt = self
            .ptys
            .get(&pane_id)
            .is_some_and(|p| p.engine().lock().is_alt_screen());
        let hovered = self.hovered_pane_header == Some(pane_id);

        let mode_label = if in_alt {
            "TUI"
        } else {
            match mode {
                PaneMode::Blocks => "Blocks",
                PaneMode::Stream => "Stream",
            }
        };

        div()
            .id(("mt-pane-hdr", pane_id))
            .h(px(30.0))
            .w_full()
            .flex_none()
            .px(px(10.0))
            .gap(px(8.0))
            .bg(t.surface)
            .border_b_1()
            .border_color(t.border_subtle)
            .flex()
            .items_center()
            .on_hover(cx.listener(move |app, &on, _, cx| {
                app.hovered_pane_header = if on {
                    Some(pane_id)
                } else if app.hovered_pane_header == Some(pane_id) {
                    None
                } else {
                    app.hovered_pane_header
                };
                cx.notify();
            }))
            .child(icon(
                if is_agent {
                    icons::AGENT
                } else {
                    icons::TERMINAL
                },
                13.0,
                if is_focused { t.accent } else { t.fg_subtle },
            ))
            .child(
                div()
                    .id(("mt-pane-title", pane_id))
                    .flex_none()
                    .max_w(px(220.0))
                    .truncate()
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(t.fg)
                    .cursor_pointer()
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.overlay = ActiveOverlay::Rename {
                            target: RenameTarget::Pane(pane_id),
                            draft: custom_draft.clone(),
                        };
                        cx.notify();
                    }))
                    .child(title),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.5))
                    .text_color(t.fg_subtle)
                    .child(cwd),
            )
            .when(status != ActivityStatus::Idle, |el| {
                el.child(status_dot(status, t, false))
            })
            .child(
                div()
                    .id(("mt-pane-mode", pane_id))
                    .px(px(6.0))
                    .h(px(18.0))
                    .rounded(px(5.0))
                    .bg(if mode == PaneMode::Blocks && !in_alt {
                        with_alpha(t.accent, 0.14)
                    } else {
                        t.surface_raised
                    })
                    .flex()
                    .items_center()
                    .text_size(px(10.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(if mode == PaneMode::Blocks && !in_alt {
                        t.accent
                    } else {
                        t.fg_muted
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(t.surface_hover))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.toggle_pane_mode(pane_id);
                        cx.notify();
                    }))
                    .child(mode_label),
            )
            .when(hovered, |el| {
                el.child(
                    pane_hdr_btn(("ph-sr", pane_id), icons::SPLIT_RIGHT, t).on_click(cx.listener(
                        move |app, _, _, cx| {
                            app.split_pane(pane_id, SplitAxis::Vertical);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    pane_hdr_btn(("ph-sd", pane_id), icons::SPLIT_DOWN, t).on_click(cx.listener(
                        move |app, _, _, cx| {
                            app.split_pane(pane_id, SplitAxis::Horizontal);
                            cx.notify();
                        },
                    )),
                )
                .when(pane_count > 1, |el| {
                    el.child(
                        pane_hdr_btn(
                            ("ph-z", pane_id),
                            if is_zoomed {
                                icons::UNZOOM
                            } else {
                                icons::ZOOM
                            },
                            t,
                        )
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.workspace.focus_pane(pane_id);
                            app.workspace.toggle_zoom_active_pane();
                            cx.notify();
                        })),
                    )
                })
                .child(
                    pane_hdr_btn(("ph-x", pane_id), icons::CLOSE, t).on_click(cx.listener(
                        move |app, _, _, cx| {
                            app.close_pane(pane_id);
                            cx.notify();
                        },
                    )),
                )
            })
    }
}

fn pane_hdr_btn(
    id: (&'static str, u64),
    svg_data: &'static [u8],
    t: UiTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(20.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(t.surface_hover))
        .child(icon(svg_data, 12.5, t.fg_muted))
}
