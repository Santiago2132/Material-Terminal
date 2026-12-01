//! Git Changes inspector panel: working-tree status list, stage/unstage toggles,
//! virtualized line-numbered unified diff (`uniform_list`), and inline commit box.

use crate::state::MaterialApp;
use crate::theme::with_alpha;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, px, uniform_list,
};
use mt_git::DiffLineKind;
use std::rc::Rc;

impl MaterialApp {
    pub(super) fn render_changes_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let repo_root = self.inspector.repo_root.clone();

        let mut files_list = div()
            .id("insp-changes-files")
            .max_h(px(210.0))
            .overflow_y_scroll()
            .px(px(6.0))
            .py(px(6.0))
            .flex()
            .flex_col()
            .gap(px(2.0));

        if let Some(err) = &self.inspector.status_error {
            files_list = files_list.child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .text_size(px(11.5))
                    .text_color(t.error)
                    .child(err.clone()),
            );
        } else if self.inspector.changed_files.is_empty() {
            files_list = files_list.child(
                div()
                    .px(px(8.0))
                    .py(px(10.0))
                    .text_size(px(11.5))
                    .text_color(t.fg_subtle)
                    .child("Working tree is clean."),
            );
        } else {
            for (idx, file) in self.inspector.changed_files.iter().enumerate() {
                let selected =
                    self.inspector.selected_diff_path.as_deref() == Some(file.path.as_str());
                let badge = file.status_badge();
                let badge_col = match badge {
                    "A" | "U" => t.done,
                    "D" => t.error,
                    _ => t.attention,
                };
                let is_staged = file.is_staged();
                let rel = file.path.clone();
                let rel_stage = file.path.clone();
                let root_diff = repo_root.clone();
                let root_stage = repo_root.clone();

                files_list = files_list.child(
                    div()
                        .id(("chg-file", idx))
                        .h(px(26.0))
                        .px(px(8.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .cursor_pointer()
                        .bg(if selected {
                            t.surface_selected
                        } else {
                            t.surface
                        })
                        .hover(|s| s.bg(t.surface_hover))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.inspector.selected_diff_path = Some(rel.clone());
                            if let Some(r) = &root_diff {
                                app.git.request_diff(r.clone(), rel.clone());
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(14.0))
                                .text_size(px(10.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(badge_col)
                                .child(badge),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.8))
                                .text_color(t.fg)
                                .child(file.path.clone()),
                        )
                        .child(
                            div()
                                .id(("chg-stage", idx))
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .bg(if is_staged {
                                    t.accent_soft
                                } else {
                                    t.surface_raised
                                })
                                .text_size(px(10.0))
                                .text_color(if is_staged { t.accent } else { t.fg_muted })
                                .hover(|s| s.bg(t.surface_hover))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    if let Some(r) = &root_stage {
                                        if is_staged {
                                            app.git.request_unstage(r.clone(), rel_stage.clone());
                                        } else {
                                            app.git.request_stage(r.clone(), rel_stage.clone());
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child(if is_staged { "Staged" } else { "Stage" }),
                        ),
                );
            }
        }

        // Virtualized unified diff viewport
        let diff_area: AnyElement = if self.inspector.diff_lines.is_empty() {
            div()
                .flex_1()
                .border_t_1()
                .border_color(t.border_subtle)
                .p(px(12.0))
                .text_size(px(11.5))
                .text_color(t.fg_subtle)
                .child("Select a changed file above to inspect its diff.")
                .into_any_element()
        } else {
            let rows = Rc::new(self.inspector.diff_lines.clone());
            let count = rows.len();
            let mono = SharedString::from(self.config.font.family.clone());
            let add_bg = with_alpha(t.done, 0.14);
            let del_bg = with_alpha(t.error, 0.15);
            let hunk_bg = with_alpha(t.accent, 0.10);
            uniform_list("insp-diff-rows", count, move |range, _, _| {
                range
                    .map(|ix| {
                        let r = &rows[ix];
                        let (bg, fg, prefix) = match r.kind {
                            DiffLineKind::Added => (add_bg, t.done, "+"),
                            DiffLineKind::Removed => (del_bg, t.error, "-"),
                            DiffLineKind::HunkHeader => (hunk_bg, t.accent, ""),
                            DiffLineKind::Context => (t.surface, t.fg_muted, " "),
                        };
                        let num = r
                            .new_line
                            .or(r.old_line)
                            .map(|n| format!("{n:>4}"))
                            .unwrap_or_else(|| "    ".into());
                        div()
                            .id(ix)
                            .h(px(19.0))
                            .px(px(6.0))
                            .bg(bg)
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .font_family(mono.clone())
                            .text_size(px(11.0))
                            .child(
                                div()
                                    .w(px(30.0))
                                    .flex_none()
                                    .text_color(t.fg_subtle)
                                    .child(num),
                            )
                            .child(div().w(px(10.0)).flex_none().text_color(fg).child(prefix))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(fg)
                                    .child(r.text.clone()),
                            )
                    })
                    .collect::<Vec<_>>()
            })
            .flex_1()
            .min_h_0()
            .border_t_1()
            .border_color(t.border_subtle)
            .into_any_element()
        };

        // Inline Commit Bar
        let can_commit = !self.inspector.commit_message.trim().is_empty() && repo_root.is_some();
        let editing = self.inspector.commit_editing;
        let commit_bar = div()
            .flex_none()
            .p(px(8.0))
            .border_t_1()
            .border_color(t.border_subtle)
            .bg(t.surface_elevated)
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .id("insp-commit-input")
                    .h(px(30.0))
                    .px(px(8.0))
                    .rounded(px(7.0))
                    .bg(t.surface)
                    .border_1()
                    .border_color(if editing { t.border_focus } else { t.border })
                    .flex()
                    .items_center()
                    .cursor_text()
                    .text_size(px(12.0))
                    .text_color(if self.inspector.commit_message.is_empty() {
                        t.fg_subtle
                    } else {
                        t.fg
                    })
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.inspector.commit_editing = true;
                        cx.notify();
                    }))
                    .child(if self.inspector.commit_message.is_empty() {
                        "Commit message (click to type, Enter to commit)".to_string()
                    } else if editing {
                        format!("{}|", self.inspector.commit_message)
                    } else {
                        self.inspector.commit_message.clone()
                    }),
            )
            .child(
                div()
                    .id("insp-commit-btn")
                    .h(px(28.0))
                    .rounded(px(7.0))
                    .bg(if can_commit {
                        t.accent
                    } else {
                        t.surface_raised
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if can_commit { t.accent_fg } else { t.fg_subtle })
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if let Some(root) = app.inspector.repo_root.clone() {
                            let msg = app.inspector.commit_message.clone();
                            if !msg.trim().is_empty() {
                                app.git.request_commit(root, msg);
                                cx.notify();
                            }
                        }
                    }))
                    .child("Commit staged changes"),
            );

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(files_list)
            .child(diff_area)
            .child(commit_bar)
            .into_any_element()
    }

    pub fn handle_commit_input_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        match ks.key.as_str() {
            "escape" => self.inspector.commit_editing = false,
            "backspace" => {
                self.inspector.commit_message.pop();
            }
            "enter" => {
                if let Some(root) = self.inspector.repo_root.clone() {
                    let msg = self.inspector.commit_message.clone();
                    if !msg.trim().is_empty() {
                        self.git.request_commit(root, msg);
                    }
                }
            }
            _ => {
                if !ks.modifiers.platform
                    && !ks.modifiers.control
                    && let Some(ch) = &ks.key_char
                {
                    self.inspector.commit_message.push_str(ch);
                }
            }
        }
        cx.notify();
    }
}
