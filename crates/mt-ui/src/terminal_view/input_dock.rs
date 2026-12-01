//! Floating Material Tonal Input Dock anchored at the bottom of Block Mode panes:
//! context strip, multiline editing with cursor bar, inline ghost-text autocomplete,
//! running-process Stop (^C) control, and Enter keycap button.

use crate::state::MaterialApp;
use crate::theme::with_alpha;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use mt_workspace::compact_home_path;

impl MaterialApp {
    pub(super) fn render_floating_input_dock(
        &self,
        pane_id: u64,
        is_focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let mono = self.config.font.family.clone();
        let font_sz = (self.config.font.size + 0.5).max(13.0);

        let (cwd, git_branch, is_running, shell_name) = match self.ptys.get(&pane_id) {
            Some(pty) => {
                let eng = pty.engine().lock();
                let sh = std::path::Path::new(pty.shell_program())
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("sh")
                    .to_string();
                (
                    compact_home_path(eng.current_dir()),
                    eng.current_git_branch().map(str::to_string),
                    eng.has_running_block(),
                    sh,
                )
            }
            None => ("~".into(), None, false, "sh".into()),
        };

        let editor = self.editors.get(&pane_id);
        let buffer = editor.map(|e| e.buffer.as_str()).unwrap_or("");
        let cursor_byte = editor
            .map(|e| e.cursor_byte.min(e.buffer.len()))
            .unwrap_or(0);
        let ghost = editor
            .filter(|_| !is_running && cursor_byte == buffer.len())
            .and_then(|e| e.ghost_suffix.as_deref());

        let border_col = if is_running {
            t.attention
        } else if is_focused {
            t.border_focus
        } else {
            t.border
        };

        // Top context strip
        let context_strip = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(11.3))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.accent)
                    .child(cwd),
            )
            .when_some(git_branch, |el, branch| {
                el.child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.0))
                        .text_color(t.fg_muted)
                        .child(format!("git:{branch}")),
                )
            })
            .child(
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(5.0))
                    .bg(with_alpha(t.attention, 0.16))
                    .font_family(mono.clone())
                    .text_size(px(10.5))
                    .text_color(t.attention)
                    .child(shell_name),
            )
            .child(div().flex_1())
            .when(is_running, |el| {
                el.child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(10.8))
                        .text_color(t.attention)
                        .child("stdin active"),
                )
                .child(
                    div()
                        .id(("dock-stop", pane_id))
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(5.0))
                        .bg(with_alpha(t.error, 0.18))
                        .cursor_pointer()
                        .font_family(mono.clone())
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.error)
                        .hover(|s| s.bg(with_alpha(t.error, 0.28)))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            if let Some(pty) = app.ptys.get(&pane_id) {
                                pty.send_interrupt();
                                cx.notify();
                            }
                        }))
                        .child("Stop (^C)"),
                )
            })
            .when(!is_running && ghost.is_some(), |el| {
                el.child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(10.8))
                        .text_color(t.fg_muted)
                        .child("Tab accept · Shift+Enter newline"),
                )
            })
            .when(!is_running && ghost.is_none(), |el| {
                el.child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(10.8))
                        .text_color(t.fg_subtle)
                        .child("OSC 133 · Metal GPU"),
                )
            });

        // Input editing line with crisp cursor bar & inline ghost completion
        let before = &buffer[..cursor_byte];
        let after = &buffer[cursor_byte..];
        let prompt_str = if is_running { "stdin>" } else { ">" };
        let prompt_col = if is_running { t.attention } else { t.accent };

        let mut text_row = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .font_family(mono.clone())
            .text_size(px(font_sz));

        if buffer.is_empty() {
            if is_focused {
                text_row = text_row.child(
                    div()
                        .w(px(2.0))
                        .h(px(font_sz + 3.0))
                        .mr(px(2.0))
                        .rounded(px(1.0))
                        .bg(t.accent),
                );
            }
            text_row = text_row.child(
                div().text_color(t.fg_subtle).child(if is_running {
                    "Send input line to running process…"
                } else {
                    "Type a command (Shift+Enter newline, Cmd+K commands)…"
                }),
            );
        } else {
            if !before.is_empty() {
                text_row = text_row.child(div().text_color(t.fg).child(before.to_string()));
            }
            if is_focused {
                text_row = text_row.child(
                    div()
                        .w(px(2.0))
                        .h(px(font_sz + 3.0))
                        .rounded(px(1.0))
                        .bg(t.accent),
                );
            }
            if !after.is_empty() {
                text_row = text_row.child(div().text_color(t.fg).child(after.to_string()));
            }
            if let Some(suf) = ghost {
                text_row = text_row.child(div().text_color(t.fg_subtle).child(suf.to_string()));
            }
        }

        let input_row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .min_h(px(24.0))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(font_sz))
                    .font_weight(FontWeight::BOLD)
                    .text_color(prompt_col)
                    .child(prompt_str),
            )
            .child(text_row)
            .when(!is_running, |el| {
                el.child(
                    div()
                        .id(("dock-enter", pane_id))
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .bg(t.surface_raised)
                        .border_1()
                        .border_color(t.border_subtle)
                        .cursor_pointer()
                        .font_family(mono)
                        .text_size(px(10.8))
                        .text_color(t.fg_muted)
                        .hover(|s| s.bg(t.surface_hover).text_color(t.fg))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            let cmd = app
                                .editors
                                .get_mut(&pane_id)
                                .map(|ed| {
                                    let s = std::mem::take(&mut ed.buffer);
                                    ed.clear();
                                    s
                                })
                                .unwrap_or_default();
                            app.submit_block_command(pane_id, cmd);
                            cx.notify();
                        }))
                        .child("Enter ↵"),
                )
            });

        div()
            .w_full()
            .flex_none()
            .px(px(self.config.window.padding_x))
            .pb(px(10.0))
            .pt(px(4.0))
            .child(
                div()
                    .w_full()
                    .rounded(px(12.0))
                    .bg(t.surface_elevated)
                    .border_1()
                    .border_color(border_col)
                    .px(px(12.0))
                    .py(px(9.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(context_strip)
                    .child(input_row),
            )
            .into_any_element()
    }
}
