//! Agents & Live Activity monitor inside the sidebar: priority or per-space sorting,
//! pin toggles, elapsed durations, and semantic attention badges.

use super::status_dot;
use crate::icons::{self, icon};
use crate::state::MaterialApp;
use crate::theme::UiTheme;
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};
use mt_workspace::{ActivityStatus, AgentSortMode, format_elapsed};

impl MaterialApp {
    pub(super) fn render_agents_section(
        &self,
        collapsed: bool,
        t: UiTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let entries = self.workspace.agent_entries();
        let sort_label = match self.workspace.agent_sort {
            AgentSortMode::Priority => "Priority",
            AgentSortMode::GroupedBySpace => "Space",
        };

        let mut container = div()
            .flex_1()
            .min_h(px(90.0))
            .border_t_1()
            .border_color(t.border)
            .flex()
            .flex_col();

        if !collapsed {
            container = container.child(
                div()
                    .h(px(34.0))
                    .px(px(14.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(t.fg_subtle)
                            .child("Agents & Activity"),
                    )
                    .child(
                        div()
                            .id("sb-agent-sort")
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .text_size(px(10.5))
                            .text_color(t.fg_subtle)
                            .cursor_pointer()
                            .hover(|s| s.bg(t.surface_hover).text_color(t.fg))
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.workspace.agent_sort = match app.workspace.agent_sort {
                                    AgentSortMode::Priority => AgentSortMode::GroupedBySpace,
                                    AgentSortMode::GroupedBySpace => AgentSortMode::Priority,
                                };
                                app.persist_session();
                                cx.notify();
                            }))
                            .child(sort_label),
                    ),
            );
        }

        let mut list = div()
            .id("sb-agents-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(if collapsed { 6.0 } else { 8.0 }))
            .pb(px(8.0))
            .flex()
            .flex_col()
            .gap(px(2.0));

        if entries.is_empty() && !collapsed {
            list = list.child(
                div()
                    .px(px(6.0))
                    .py(px(6.0))
                    .text_size(px(11.5))
                    .text_color(t.fg_subtle)
                    .child("Active CLI agents & long-running tasks appear here automatically."),
            );
        } else {
            for (idx, item) in entries.into_iter().enumerate() {
                let pid = item.pane_id;
                if collapsed {
                    list = list.child(
                        div()
                            .id(("sb-rail-agent", pid))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(4.0))
                            .cursor_pointer()
                            .when(item.focused, |el| el.bg(t.surface_selected))
                            .hover(|s| s.bg(t.surface_hover))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.workspace.focus_pane(pid);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(if item.focused { t.fg } else { t.fg_muted })
                                    .child(format!("{}", idx + 1)),
                            )
                            .child(status_dot(item.status, t, true)),
                    );
                } else {
                    let hovered = self.hovered_agent == Some(pid);
                    let elapsed = format_elapsed(item.status_since);
                    let pinned = item.pinned;
                    list = list.child(
                        div()
                            .id(("sb-agent", pid))
                            .h(px(29.0))
                            .px(px(8.0))
                            .rounded(px(7.0))
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .cursor_pointer()
                            .when(item.focused, |el| el.bg(t.surface_selected))
                            .hover(|s| s.bg(t.surface_hover))
                            .on_hover(cx.listener(move |app, &on, _, cx| {
                                app.hovered_agent = if on {
                                    Some(pid)
                                } else if app.hovered_agent == Some(pid) {
                                    None
                                } else {
                                    app.hovered_agent
                                };
                                cx.notify();
                            }))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.workspace.focus_pane(pid);
                                app.refresh_active_inspector();
                                cx.notify();
                            }))
                            .child(icon(
                                if item.program.is_agent() {
                                    icons::AGENT
                                } else {
                                    icons::TERMINAL
                                },
                                13.5,
                                if item.focused { t.accent } else { t.fg_muted },
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(
                                        if item.status == ActivityStatus::Idle && !item.focused {
                                            t.fg_muted
                                        } else {
                                            t.fg
                                        },
                                    )
                                    .child(format!("{} · {}", item.space_name, item.title)),
                            )
                            .when(hovered, |el| {
                                el.child(
                                    div()
                                        .id(("sb-pin-agent", pid))
                                        .size(px(18.0))
                                        .rounded(px(4.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .hover(|s| s.bg(t.surface_raised))
                                        .on_click(cx.listener(move |app, _, _, cx| {
                                            if let Some(m) = app.workspace.panes.get_mut(&pid) {
                                                m.pinned = !pinned;
                                                cx.notify();
                                            }
                                        }))
                                        .child(icon(
                                            icons::PIN,
                                            11.5,
                                            if pinned { t.accent } else { t.fg_subtle },
                                        )),
                                )
                            })
                            .when(!hovered, |el| {
                                el.child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(t.fg_subtle)
                                        .child(elapsed),
                                )
                            })
                            .child(status_dot(item.status, t, false)),
                    );
                }
            }
        }

        container = container.child(list);

        if collapsed {
            container = container.child(
                div()
                    .id("sb-expand-rail")
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_size(px(13.0))
                    .text_color(t.fg_subtle)
                    .hover(|s| s.text_color(t.fg))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.workspace.sidebar_collapsed = false;
                        app.persist_session();
                        cx.notify();
                    }))
                    .child("»"),
            );
        }
        container
    }
}
