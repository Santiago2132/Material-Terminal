//! Lazy `.gitignore`-aware workspace Files explorer with virtualized read-only preview.

use crate::icons::{self, icon};
use crate::state::MaterialApp;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, uniform_list,
};
use mt_git::FileEntry;
use mt_workspace::compact_home_path;
use std::path::PathBuf;
use std::rc::Rc;

impl MaterialApp {
    pub(super) fn render_files_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let root = self
            .inspector
            .active_root
            .clone()
            .unwrap_or_else(|| self.active_pane_dir());

        let mut flat_rows: Vec<(usize, FileEntry)> = Vec::new();
        self.flatten_dir(&root, 0, &mut flat_rows);

        let mut tree = div()
            .id("insp-files-tree")
            .flex_1()
            .min_h(px(120.0))
            .overflow_y_scroll()
            .px(px(6.0))
            .py(px(6.0))
            .flex()
            .flex_col()
            .gap(px(1.0));

        if flat_rows.is_empty() {
            tree = tree.child(
                div()
                    .px(px(8.0))
                    .py(px(8.0))
                    .text_size(px(11.5))
                    .text_color(t.fg_subtle)
                    .child(format!("Scanning {}…", compact_home_path(&root))),
            );
        } else {
            for (idx, (depth, entry)) in flat_rows.into_iter().enumerate() {
                let abs = entry.abs_path.clone();
                let is_dir = entry.is_dir;
                let expanded = self.inspector.expanded_dirs.contains(&abs);
                let is_open_preview = self
                    .inspector
                    .preview
                    .as_ref()
                    .is_some_and(|p| p.path == abs);
                let root_clone = root.clone();

                tree = tree.child(
                    div()
                        .id(("file-row", idx))
                        .h(px(24.0))
                        .pl(px(8.0 + (depth as f32) * 14.0))
                        .pr(px(8.0))
                        .rounded(px(5.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .bg(if is_open_preview {
                            t.surface_selected
                        } else {
                            t.surface
                        })
                        .hover(|s| s.bg(t.surface_hover))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            if is_dir {
                                if app.inspector.expanded_dirs.contains(&abs) {
                                    app.inspector.expanded_dirs.remove(&abs);
                                } else {
                                    app.inspector.expanded_dirs.insert(abs.clone());
                                    if !app.inspector.dir_entries.contains_key(&abs) {
                                        app.git.request_list_dir(root_clone.clone(), abs.clone());
                                    }
                                }
                            } else {
                                app.git.request_preview(abs.clone());
                            }
                            cx.notify();
                        }))
                        .child(icon(
                            if is_dir {
                                if expanded {
                                    icons::CHEVRON_DOWN
                                } else {
                                    icons::CHEVRON_RIGHT
                                }
                            } else {
                                icons::FILE
                            },
                            11.5,
                            if is_dir { t.fg_subtle } else { t.fg_muted },
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.0))
                                .text_color(if is_dir { t.fg } else { t.fg_muted })
                                .child(entry.name),
                        ),
                );
            }
        }

        let mut container = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(tree);

        if let Some(preview) = &self.inspector.preview {
            let preview_name = preview
                .path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("file")
                .to_string();
            let path_copy = preview.path.display().to_string();
            let mono = SharedString::from(self.config.font.family.clone());

            let preview_header = div()
                .h(px(26.0))
                .px(px(10.0))
                .border_t_1()
                .border_b_1()
                .border_color(t.border_subtle)
                .bg(t.surface_elevated)
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.3))
                        .text_color(t.fg)
                        .child(preview_name),
                )
                .child(
                    div()
                        .id("preview-copy-path")
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .text_size(px(10.5))
                        .text_color(t.fg_muted)
                        .hover(|s| s.bg(t.surface_hover).text_color(t.fg))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.copy_to_clipboard(path_copy.clone(), "file path");
                            cx.notify();
                        }))
                        .child("Copy path"),
                )
                .child(
                    div()
                        .id("preview-close")
                        .size(px(18.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(t.surface_hover))
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.inspector.preview = None;
                            cx.notify();
                        }))
                        .child(icon(icons::CLOSE, 11.0, t.fg_subtle)),
                );

            let preview_body: AnyElement = if preview.is_binary {
                div()
                    .flex_1()
                    .p(px(12.0))
                    .text_size(px(11.5))
                    .text_color(t.fg_subtle)
                    .child("Binary file preview unavailable.")
                    .into_any_element()
            } else {
                let lines = Rc::new(preview.lines.clone());
                let count = lines.len();
                let fg = t.fg;
                let fg_subtle = t.fg_subtle;
                uniform_list("insp-preview-lines", count, move |range, _, _| {
                    range
                        .map(|ix| {
                            div()
                                .id(ix)
                                .h(px(18.0))
                                .px(px(8.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .font_family(mono.clone())
                                .text_size(px(11.0))
                                .child(
                                    div()
                                        .w(px(32.0))
                                        .flex_none()
                                        .text_color(fg_subtle)
                                        .child(format!("{:>4}", ix + 1)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(fg)
                                        .child(lines[ix].clone()),
                                )
                        })
                        .collect::<Vec<_>>()
                })
                .flex_1()
                .min_h_0()
                .into_any_element()
            };

            container = container.child(
                div()
                    .h(px(300.0))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .child(preview_header)
                    .child(preview_body),
            );
        }

        container.into_any_element()
    }

    fn flatten_dir(&self, dir: &PathBuf, depth: usize, out: &mut Vec<(usize, FileEntry)>) {
        if depth > 6 {
            return;
        }
        let Some(entries) = self.inspector.dir_entries.get(dir) else {
            return;
        };
        for entry in entries {
            out.push((depth, entry.clone()));
            if entry.is_dir && self.inspector.expanded_dirs.contains(&entry.abs_path) {
                self.flatten_dir(&entry.abs_path, depth + 1, out);
            }
        }
    }
}
