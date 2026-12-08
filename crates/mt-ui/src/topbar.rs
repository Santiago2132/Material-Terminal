//! Top 42px workspace chrome bar: rounded session tabs, `+` Quick Launcher button,
//! and right-aligned `Files` / `Changes` inspector drawer toggles.

use crate::icons::{self, icon};
use crate::sidebar::status_dot;
use crate::state::{ActiveOverlay, MaterialApp, RenameTarget};
use crate::theme::UiTheme;
use crate::window_controls::render_window_controls;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, div, px,
};
use mt_workspace::{ActivityStatus, InspectorTab};

impl MaterialApp {
    pub fn render_top_bar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let Some(space) = self.workspace.active_space() else {
            return div().h(px(42.0)).bg(t.chrome).into_any_element();
        };
        let active_tab_idx = space.active_tab.min(space.tabs.len().saturating_sub(1));
        let can_close = space.tabs.len() > 1 || self.workspace.spaces.len() > 1;
        let inspector_open = space.inspector_open;
        let inspector_tab = space.inspector_tab;

        // Scrollable tabs strip
        let mut strip = div()
            .id("mt-tab-strip")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(4.0))
            .overflow_x_scroll();

        for (idx, tab) in space.tabs.iter().enumerate() {
            let is_active = idx == active_tab_idx;
            let lead_meta = self.workspace.panes.get(&tab.focused_pane);
            let is_agent = lead_meta.is_some_and(|m| m.program.is_agent());
            let title = tab
                .custom_name
                .clone()
                .or_else(|| lead_meta.map(|m| m.display_title()))
                .unwrap_or_else(|| format!("Terminal {}", idx + 1));
            let display_title = if tab.zoomed_pane.is_some() {
                format!("{title} · Z")
            } else {
                title
            };
            let tab_status = lead_meta.map(|m| m.status).unwrap_or(ActivityStatus::Idle);
            let tid = tab.id;
            let focus_pid = tab.focused_pane;
            let custom_draft = tab.custom_name.clone().unwrap_or_default();

            strip = strip.child(
                div()
                    .id(("mt-tab", tid))
                    .h(px(29.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .border_1()
                    .border_color(if is_active { t.border } else { t.chrome })
                    .bg(if is_active {
                        t.surface_raised
                    } else {
                        t.chrome
                    })
                    .hover(|s| s.bg(t.surface_hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |app, ev: &gpui::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            if ev.click_count >= 2 {
                                app.overlay = ActiveOverlay::Rename {
                                    target: RenameTarget::Tab(tid),
                                    draft: custom_draft.clone(),
                                };
                                cx.notify();
                                return;
                            }
                            if let Some(sp) = app.workspace.active_space_mut() {
                                sp.active_tab = idx;
                            }
                            app.refresh_active_inspector();
                            cx.notify();
                        }),
                    )
                    .child(icon(
                        if is_agent {
                            icons::AGENT
                        } else {
                            icons::TERMINAL
                        },
                        13.0,
                        if is_active { t.accent } else { t.fg_subtle },
                    ))
                    .child(
                        div()
                            .max_w(px(160.0))
                            .truncate()
                            .text_size(px(12.3))
                            .font_weight(if is_active {
                                gpui::FontWeight::MEDIUM
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(if is_active { t.fg } else { t.fg_muted })
                            .child(display_title),
                    )
                    .when(tab_status != ActivityStatus::Idle, |el| {
                        el.child(status_dot(tab_status, t, true))
                    })
                    .when(is_active && can_close, |el| {
                        el.child(
                            div()
                                .id(("mt-tab-close", tid))
                                .size(px(16.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(t.surface_selected))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.close_pane(focus_pid);
                                    cx.notify();
                                }))
                                .child(icon(icons::CLOSE, 10.5, t.fg_subtle)),
                        )
                    }),
            );
        }

        // `+` button for Quick Launcher (New Terminal / CLI Agents / New Space)
        let plus_btn = div()
            .id("mt-tab-new")
            .size(px(26.0))
            .flex_none()
            .rounded(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(t.surface_hover))
            .on_click(cx.listener(|app, _, _, cx| {
                app.overlay = if matches!(app.overlay, ActiveOverlay::QuickLauncher) {
                    ActiveOverlay::None
                } else {
                    ActiveOverlay::QuickLauncher
                };
                cx.notify();
            }))
            .child(icon(icons::PLUS, 14.0, t.fg_muted));

        let files_on = inspector_open && inspector_tab == InspectorTab::Files;
        let changes_on = inspector_open && inspector_tab == InspectorTab::Changes;

        div()
            .id("mt-top-bar")
            .h(px(42.0))
            .w_full()
            .flex_none()
            .px(px(10.0))
            .gap(px(4.0))
            .bg(t.chrome)
            .border_b_1()
            .border_color(t.border)
            .flex()
            .items_center()
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, |ev: &gpui::MouseDownEvent, window, _| {
                if ev.click_count >= 2 {
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
            })
            .child(strip)
            .child(plus_btn.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()))
            .child(
                inspector_toggle_btn("tb-files", icons::FILE, "Files", files_on, t)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.toggle_inspector(InspectorTab::Files);
                        cx.notify();
                    })),
            )
            .child(
                inspector_toggle_btn("tb-changes", icons::GIT_CHANGES, "Changes", changes_on, t)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.toggle_inspector(InspectorTab::Changes);
                        cx.notify();
                    })),
            )
            .when_some(render_window_controls(window, t), |el, ctrls| {
                el.child(ctrls)
            })
            .into_any_element()
    }
}

fn inspector_toggle_btn(
    id: &'static str,
    svg_data: &'static [u8],
    label: &'static str,
    active: bool,
    t: UiTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(26.0))
        .px(px(8.0))
        .gap(px(5.0))
        .flex_none()
        .rounded(px(6.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .bg(if active { t.surface_selected } else { t.chrome })
        .text_size(px(12.0))
        .text_color(if active { t.fg } else { t.fg_muted })
        .hover(|s| s.bg(t.surface_hover))
        .child(icon(
            svg_data,
            13.0,
            if active { t.accent } else { t.fg_muted },
        ))
        .child(label)
}
