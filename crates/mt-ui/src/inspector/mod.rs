//! Right-hand Workspace Inspector Drawer hosting `Files` and `Git Changes` panels.

pub mod changes_panel;
pub mod files_panel;

use crate::icons::{self, icon};
use crate::state::MaterialApp;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use mt_workspace::InspectorTab;

impl MaterialApp {
    pub fn render_inspector_drawer(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let active_tab = self
            .workspace
            .active_space()
            .map(|s| s.inspector_tab)
            .unwrap_or(InspectorTab::Files);

        let header = div()
            .h(px(30.0))
            .w_full()
            .flex_none()
            .px(px(8.0))
            .gap(px(4.0))
            .border_b_1()
            .border_color(t.border_subtle)
            .flex()
            .items_center()
            .child(
                div()
                    .id("insp-tab-files")
                    .px(px(8.0))
                    .h(px(22.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .cursor_pointer()
                    .bg(if active_tab == InspectorTab::Files {
                        t.surface_selected
                    } else {
                        t.surface
                    })
                    .text_size(px(11.5))
                    .text_color(if active_tab == InspectorTab::Files {
                        t.fg
                    } else {
                        t.fg_muted
                    })
                    .hover(|s| s.bg(t.surface_hover))
                    .on_click(cx.listener(|app, _, _, cx| {
                        if let Some(sp) = app.workspace.active_space_mut() {
                            sp.inspector_tab = InspectorTab::Files;
                        }
                        app.refresh_active_inspector();
                        cx.notify();
                    }))
                    .child(icon(icons::FILE, 12.0, t.fg_muted))
                    .child("Files"),
            )
            .child(
                div()
                    .id("insp-tab-changes")
                    .px(px(8.0))
                    .h(px(22.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .cursor_pointer()
                    .bg(if active_tab == InspectorTab::Changes {
                        t.surface_selected
                    } else {
                        t.surface
                    })
                    .text_size(px(11.5))
                    .text_color(if active_tab == InspectorTab::Changes {
                        t.fg
                    } else {
                        t.fg_muted
                    })
                    .hover(|s| s.bg(t.surface_hover))
                    .on_click(cx.listener(|app, _, _, cx| {
                        if let Some(sp) = app.workspace.active_space_mut() {
                            sp.inspector_tab = InspectorTab::Changes;
                        }
                        app.refresh_active_inspector();
                        cx.notify();
                    }))
                    .child(icon(icons::GIT_CHANGES, 12.0, t.fg_muted))
                    .child("Changes")
                    .when(!self.inspector.changed_files.is_empty(), |el| {
                        el.child(
                            div()
                                .px(px(4.0))
                                .rounded(px(4.0))
                                .bg(t.surface_raised)
                                .text_size(px(10.0))
                                .text_color(t.accent)
                                .child(format!("{}", self.inspector.changed_files.len())),
                        )
                    }),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("insp-refresh")
                    .size(px(20.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(t.surface_hover))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.refresh_active_inspector();
                        cx.notify();
                    }))
                    .child(icon(icons::REFRESH, 12.0, t.fg_subtle)),
            )
            .child(
                div()
                    .id("insp-close")
                    .size(px(20.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(t.surface_hover))
                    .on_click(cx.listener(|app, _, _, cx| {
                        if let Some(sp) = app.workspace.active_space_mut() {
                            sp.inspector_open = false;
                        }
                        app.inspector.commit_editing = false;
                        app.persist_session();
                        cx.notify();
                    }))
                    .child(icon(icons::CLOSE, 12.0, t.fg_subtle)),
            );

        let body = match active_tab {
            InspectorTab::Files => self.render_files_panel(cx),
            InspectorTab::Changes => self.render_changes_panel(cx),
        };

        div()
            .id("mt-inspector-drawer")
            .w(px(368.0))
            .h_full()
            .flex_none()
            .rounded(px(self.config.window.corner_radius))
            .bg(t.surface)
            .border_1()
            .border_color(t.border)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(header)
            .child(body)
            .into_any_element()
    }
}
