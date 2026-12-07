//! Collapsible Material Tonal Craft left sidebar & compact icon rail.

pub mod agents_list;
pub mod spaces_tree;

use crate::icons::{self, icon};
use crate::state::{ActiveOverlay, MaterialApp};
use crate::theme::{UiTheme, with_alpha};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use mt_workspace::ActivityStatus;

impl MaterialApp {
    pub fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let collapsed = self.workspace.sidebar_collapsed;
        let width = if collapsed {
            if cfg!(target_os = "macos") {
                72.0
            } else {
                48.0
            }
        } else {
            self.workspace.sidebar_width
        };

        div()
            .id("mt-sidebar")
            .w(px(width))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(t.chrome)
            .border_r_1()
            .border_color(t.border)
            .child(self.render_sidebar_header(collapsed, t, cx))
            .child(self.render_spaces_section(collapsed, t, cx))
            .child(self.render_agents_section(collapsed, t, cx))
            .child(self.render_sidebar_footer(collapsed, t, cx))
            .into_any_element()
    }

    fn render_sidebar_header(
        &self,
        collapsed: bool,
        t: UiTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let left_pad = if cfg!(target_os = "macos") && !collapsed {
            76.0
        } else if collapsed {
            6.0
        } else {
            14.0
        };

        let mut row = div()
            .id("mt-sidebar-brand")
            .h(px(44.0))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .pl(px(left_pad))
            .pr(px(10.0))
            .gap(px(6.0))
            .window_control_area(gpui::WindowControlArea::Drag)
            .on_mouse_down(
                gpui::MouseButton::Left,
                |ev: &gpui::MouseDownEvent, window, _| {
                    if ev.click_count >= 2 {
                        window.zoom_window();
                    } else {
                        window.start_window_move();
                    }
                },
            );

        if !collapsed {
            row = row
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .size(px(20.0))
                                .rounded(px(5.0))
                                .bg(t.accent_soft)
                                .border_1()
                                .border_color(with_alpha(t.accent, 0.35))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(icons::BRAND_MARK, 12.0, t.accent)),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(t.fg)
                                .truncate()
                                .child("Material"),
                        ),
                )
                .child(
                    sidebar_icon_btn("sb-palette", icons::SEARCH, t).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.overlay = ActiveOverlay::CommandPalette {
                                query: String::new(),
                                selected: 0,
                            };
                            cx.notify();
                        },
                    )),
                )
                .child(
                    sidebar_icon_btn("sb-collapse", icons::SIDEBAR, t).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.workspace.sidebar_collapsed = !app.workspace.sidebar_collapsed;
                            app.persist_session();
                            cx.notify();
                        },
                    )),
                );
        } else if !cfg!(target_os = "macos") {
            row = row.justify_center().child(
                sidebar_icon_btn("sb-expand-top", icons::SIDEBAR, t).on_click(cx.listener(
                    |app, _, _, cx| {
                        app.workspace.sidebar_collapsed = false;
                        app.persist_session();
                        cx.notify();
                    },
                )),
            );
        }
        row
    }

    fn render_sidebar_footer(
        &self,
        collapsed: bool,
        t: UiTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .h(px(64.0))
            .w_full()
            .flex_none()
            .border_t_1()
            .border_color(t.border)
            .px(px(8.0))
            .py(px(4.0))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(2.0))
            .child(
                footer_row("sb-settings", icons::SETTINGS, "Settings", collapsed, t).on_click(
                    cx.listener(|app, _, _, cx| {
                        app.overlay = ActiveOverlay::Settings;
                        cx.notify();
                    }),
                ),
            )
            .child(
                footer_row(
                    "sb-launcher",
                    icons::PLUS,
                    "New Session / Agent",
                    collapsed,
                    t,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    app.overlay = ActiveOverlay::QuickLauncher;
                    cx.notify();
                })),
            )
    }
}

pub(crate) fn sidebar_icon_btn(
    id: &'static str,
    svg_data: &'static [u8],
    t: UiTheme,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .size(px(24.0))
        .flex_none()
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(t.surface_hover))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(svg_data, 14.0, t.fg_muted))
}

fn footer_row(
    id: &'static str,
    svg_data: &'static [u8],
    label: &'static str,
    collapsed: bool,
    t: UiTheme,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .h(px(26.0))
        .px(px(if collapsed { 0.0 } else { 8.0 }))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .when(collapsed, |el| el.justify_center())
        .hover(|s| s.bg(t.surface_hover))
        .child(icon(svg_data, 13.5, t.fg_muted))
        .when(!collapsed, |el| {
            el.child(
                div()
                    .text_size(px(12.0))
                    .text_color(t.fg_muted)
                    .child(SharedString::from(label)),
            )
        })
}

pub fn status_dot(status: ActivityStatus, t: UiTheme, compact: bool) -> AnyElement {
    match status {
        ActivityStatus::Working => div()
            .size(px(7.0))
            .flex_none()
            .rounded_full()
            .bg(t.working)
            .into_any_element(),
        ActivityStatus::NeedsAttention if !compact => div()
            .px(px(6.0))
            .h(px(17.0))
            .flex_none()
            .rounded(px(5.0))
            .bg(with_alpha(t.attention, 0.18))
            .flex()
            .items_center()
            .text_size(px(10.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(t.attention)
            .child("Needs you")
            .into_any_element(),
        ActivityStatus::NeedsAttention => div()
            .size(px(7.0))
            .flex_none()
            .rounded_full()
            .bg(t.attention)
            .into_any_element(),
        ActivityStatus::Done => div()
            .size(px(7.0))
            .flex_none()
            .rounded_full()
            .bg(t.done)
            .into_any_element(),
        ActivityStatus::Idle => div()
            .size(px(6.0))
            .flex_none()
            .rounded_full()
            .border_1()
            .border_color(t.idle)
            .into_any_element(),
    }
}
