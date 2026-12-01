//! Slim 26px bottom status strip showing host, active Git branch, live agent count,
//! theme indicator, and clickable Command Palette shortcut hint.

use crate::icons::{self, icon};
use crate::state::{ActiveOverlay, MaterialApp};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};
use mt_workspace::ActivityStatus;

impl MaterialApp {
    pub fn render_status_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let active_git = self
            .workspace
            .active_space()
            .and_then(|s| s.git_info.as_ref());
        let agents = self.workspace.agent_entries();
        let needs_count = agents
            .iter()
            .filter(|a| a.status == ActivityStatus::NeedsAttention)
            .count();
        let working_count = agents
            .iter()
            .filter(|a| a.status == ActivityStatus::Working)
            .count();

        let palette_hint = if cfg!(target_os = "macos") {
            "⌘K  commands"
        } else {
            "Ctrl+Shift+P  commands"
        };

        let mut bar = div()
            .id("mt-status-bar")
            .h(px(26.0))
            .w_full()
            .flex_none()
            .px(px(12.0))
            .gap(px(14.0))
            .bg(t.chrome)
            .border_t_1()
            .border_color(t.border)
            .flex()
            .items_center()
            .text_size(px(11.3))
            .text_color(t.fg_muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .child(icon(icons::MONITOR, 12.0, t.fg_subtle))
                    .child("Local"),
            );

        if let Some(g) = active_git {
            let mut branch_el = div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(icon(icons::GIT_BRANCH, 12.0, t.fg_subtle))
                .child(g.branch.clone());
            if g.ahead > 0 {
                branch_el = branch_el.child(div().text_color(t.done).child(format!("↑{}", g.ahead)));
            }
            if g.behind > 0 {
                branch_el =
                    branch_el.child(div().text_color(t.error).child(format!("↓{}", g.behind)));
            }
            bar = bar.child(branch_el);
        }

        let agent_label = if agents.len() == 1 {
            "1 active".to_string()
        } else {
            format!("{} active", agents.len())
        };
        let mut activity = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .size(px(6.0))
                    .rounded_full()
                    .bg(if working_count > 0 { t.working } else { t.idle }),
            )
            .child(agent_label);

        if needs_count > 0 {
            activity = activity.child(
                div()
                    .text_color(t.attention)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(format!("· {needs_count} needs you")),
            );
        }

        bar = bar
            .child(activity)
            .child(div().flex_1())
            .when_some(self.toast.as_ref(), |el, (msg, _)| {
                el.child(
                    div()
                        .px(px(8.0))
                        .py(px(1.0))
                        .rounded(px(5.0))
                        .bg(t.surface_raised)
                        .text_color(t.fg)
                        .child(msg.clone()),
                )
            })
            .child(
                div()
                    .id("sb-theme-pill")
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .text_color(t.fg_subtle)
                    .hover(|s| s.bg(t.surface_hover).text_color(t.fg))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.overlay = ActiveOverlay::Settings;
                        cx.notify();
                    }))
                    .child(self.tokens.name.clone()),
            )
            .child(
                div()
                    .id("sb-palette-hint")
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .text_color(t.fg_subtle)
                    .hover(|s| s.bg(t.surface_hover).text_color(t.fg))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.overlay = ActiveOverlay::CommandPalette {
                            query: String::new(),
                            selected: 0,
                        };
                        cx.notify();
                    }))
                    .child(palette_hint),
            );

        bar.into_any_element()
    }
}
