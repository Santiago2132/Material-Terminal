//! Spaces Tree section inside the sidebar: tonal avatars, linked git worktree nesting,
//! silent Git tail (`branch ↑N ↓M`), and expandable child terminal rows.

use super::{sidebar_icon_btn, status_dot};
use crate::icons::{self, icon};
use crate::space_style::space_avatar;
use crate::state::{ActiveOverlay, MaterialApp, RenameTarget};
use crate::theme::UiTheme;
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};
use mt_workspace::WorkspaceModel;

impl MaterialApp {
    pub(super) fn render_spaces_section(
        &self,
        collapsed: bool,
        t: UiTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ordered = self.workspace.ordered_spaces();
        let active_space_id = self.workspace.active_space().map(|s| s.id);
        let focused_pane = self.workspace.active_pane_id();

        let header = div()
            .h(px(30.0))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .px(px(if collapsed { 0.0 } else { 14.0 }))
            .when(collapsed, |el| el.justify_center())
            .when(!collapsed, |el| {
                el.child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.fg_subtle)
                        .child("Spaces"),
                )
            })
            .child(
                sidebar_icon_btn("sb-new-space", icons::PLUS, t).on_click(cx.listener(
                    |app, _, _, cx| {
                        let dir = app.active_pane_dir();
                        app.create_space_with_pty(None, dir, None, Vec::new());
                        if let Some(sid) = app.workspace.active_space().map(|s| s.id) {
                            app.open_space_editor(sid);
                        }
                        cx.notify();
                    },
                )),
            );

        let mut list = div()
            .id("sb-spaces-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(if collapsed { 6.0 } else { 8.0 }))
            .pb(px(10.0))
            .flex()
            .flex_col()
            .gap(px(2.0));

        for ord in ordered {
            let Some(space) = self.workspace.spaces.iter().find(|s| s.id == ord.space_id) else {
                continue;
            };
            let is_active = active_space_id == Some(space.id);
            let sid = space.id;
            let is_hovered = self.hovered_space == Some(sid);

            if collapsed {
                list = list.child(
                    div()
                        .id(("sb-rail-space", sid))
                        .h(px(28.0))
                        .w_full()
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .when(is_active, |el| el.bg(t.surface_selected))
                        .when(!is_active, |el| el.hover(|s| s.bg(t.surface_hover)))
                        .on_click(cx.listener(move |app, ev: &gpui::ClickEvent, _, cx| {
                            if ev.click_count() >= 2 {
                                app.open_space_editor(sid);
                            } else if let Some(pos) =
                                app.workspace.spaces.iter().position(|s| s.id == sid)
                            {
                                app.workspace.active_space_idx = pos;
                                app.refresh_active_inspector();
                                app.persist_session();
                            }
                            cx.notify();
                        }))
                        .child(space_avatar(
                            &space.name,
                            space.color_idx,
                            space.icon_idx,
                            20.0,
                        )),
                );
                continue;
            }

            let git_tail = WorkspaceModel::smart_git_tail(space);
            let expanded = space.expanded;

            let mut row = div()
                .id(("sb-space", sid))
                .h(px(30.0))
                .w_full()
                .pl(px(if ord.is_nested_worktree { 20.0 } else { 4.0 }))
                .pr(px(8.0))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .cursor_pointer()
                .when(is_active, |el| el.bg(t.surface_selected))
                .when(!is_active, |el| el.hover(|s| s.bg(t.surface_hover)))
                .on_hover(cx.listener(move |app, &hovered, _, cx| {
                    if hovered {
                        app.hovered_space = Some(sid);
                    } else if app.hovered_space == Some(sid) {
                        app.hovered_space = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |app, ev: &gpui::ClickEvent, _, cx| {
                    if ev.click_count() >= 2 {
                        app.open_space_editor(sid);
                    } else if let Some(pos) = app.workspace.spaces.iter().position(|s| s.id == sid)
                    {
                        app.workspace.active_space_idx = pos;
                        app.refresh_active_inspector();
                        app.persist_session();
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .id(("sb-space-exp", sid))
                        .size(px(18.0))
                        .flex_none()
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(t.surface_raised))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            if let Some(sp) = app.workspace.spaces.iter_mut().find(|s| s.id == sid)
                            {
                                sp.expanded = !sp.expanded;
                                app.persist_session();
                                cx.notify();
                            }
                        }))
                        .child(icon(
                            if expanded {
                                icons::CHEVRON_DOWN
                            } else {
                                icons::CHEVRON_RIGHT
                            },
                            11.0,
                            t.fg_subtle,
                        )),
                );

            if ord.is_nested_worktree {
                row = row.child(icon(icons::GIT_BRANCH, 13.0, t.fg_subtle));
            } else {
                row = row.child(space_avatar(
                    &space.name,
                    space.color_idx,
                    space.icon_idx,
                    18.0,
                ));
            }

            row = row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(if is_active {
                        gpui::FontWeight::MEDIUM
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .text_color(if is_active { t.fg } else { t.fg_muted })
                    .child(space.name.clone()),
            );

            if let Some((branch, ahead, behind)) = git_tail {
                let mut tail = div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(11.0));
                if !branch.is_empty() {
                    tail = tail.child(
                        div()
                            .max_w(px(76.0))
                            .truncate()
                            .text_color(t.fg_subtle)
                            .child(branch),
                    );
                }
                if ahead > 0 {
                    tail = tail.child(div().text_color(t.done).child(format!("↑{ahead}")));
                }
                if behind > 0 {
                    tail = tail.child(div().text_color(t.error).child(format!("↓{behind}")));
                }
                if !is_hovered {
                    row = row.child(tail);
                }
            }

            if is_hovered {
                row = row.child(
                    div()
                        .id(("sb-edit-space", sid))
                        .size(px(20.0))
                        .flex_none()
                        .rounded(px(5.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(t.surface_raised))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            cx.stop_propagation();
                            app.open_space_editor(sid);
                            cx.notify();
                        }))
                        .child(icon(icons::EDIT, 11.5, t.fg_muted)),
                );
            }

            list = list.child(row);

            if expanded {
                let pane_ids = space.all_pane_ids();
                if !pane_ids.is_empty() {
                    list = list.child(self.render_space_child_panes(
                        &pane_ids,
                        ord.is_nested_worktree,
                        is_active,
                        focused_pane,
                        t,
                        cx,
                    ));
                }
            }
        }

        div()
            .flex_1()
            .min_h(px(90.0))
            .flex()
            .flex_col()
            .child(header)
            .child(list)
    }

    fn render_space_child_panes(
        &self,
        pane_ids: &[u64],
        nested_wt: bool,
        space_active: bool,
        focused_pane: Option<u64>,
        t: UiTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut col = div()
            .ml(px(if nested_wt { 28.0 } else { 13.0 }))
            .pl(px(8.0))
            .py(px(2.0))
            .border_l_1()
            .border_color(t.border_subtle)
            .flex()
            .flex_col()
            .gap(px(1.0));

        for &pid in pane_ids {
            let Some(meta) = self.workspace.panes.get(&pid) else {
                continue;
            };
            let pane_active = space_active && focused_pane == Some(pid);
            let is_hovered = self.hovered_tree_pane == Some(pid);
            let prog_icon = if meta.program.is_agent() {
                icons::AGENT
            } else {
                icons::TERMINAL
            };
            let title = meta.display_title();
            let current_custom = meta.custom_title.clone().unwrap_or_default();

            col = col.child(
                div()
                    .id(("sb-tree-pane", pid))
                    .h(px(25.0))
                    .px(px(6.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .when(pane_active, |el| el.bg(t.surface_hover))
                    .when(!pane_active, |el| el.hover(|s| s.bg(t.surface_hover)))
                    .on_hover(cx.listener(move |app, &hovered, _, cx| {
                        app.hovered_tree_pane = if hovered {
                            Some(pid)
                        } else if app.hovered_tree_pane == Some(pid) {
                            None
                        } else {
                            app.hovered_tree_pane
                        };
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.workspace.focus_pane(pid);
                        app.refresh_active_inspector();
                        cx.notify();
                    }))
                    .child(icon(
                        prog_icon,
                        12.5,
                        if pane_active { t.fg } else { t.fg_subtle },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(if pane_active { t.fg } else { t.fg_muted })
                            .child(title),
                    )
                    .when(is_hovered, |el| {
                        let draft = current_custom.clone();
                        el.child(
                            div()
                                .id(("sb-rename-pane", pid))
                                .size(px(18.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(t.surface_raised))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.overlay = ActiveOverlay::Rename {
                                        target: RenameTarget::Pane(pid),
                                        draft: draft.clone(),
                                    };
                                    cx.notify();
                                }))
                                .child(icon(icons::EDIT, 11.0, t.fg_muted)),
                        )
                    })
                    .child(status_dot(meta.status, t, true)),
            );
        }
        col
    }
}
