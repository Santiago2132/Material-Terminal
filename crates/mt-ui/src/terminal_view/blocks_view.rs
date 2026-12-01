//! Material Tonal Craft Command Blocks timeline:
//! elevated cards with 3px left semantic status bar, lazy on-click Copy, Re-run,
//! Collapse/Expand, ANSI TrueColor StyledText output, and search highlights.

use super::block_styled::{
    MAX_RENDERED_LINES_PER_BLOCK, build_block_output_styled_text, render_welcome_card,
};
use crate::icons::{self, icon};
use crate::state::{ActiveOverlay, MaterialApp};
use crate::theme::{UiTheme, with_alpha};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use mt_vt::{CommandBlock, CommandStatus};
use mt_workspace::compact_home_path;

impl MaterialApp {
    pub(super) fn render_blocks_timeline(
        &self,
        pane_id: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let Some(pty) = self.ptys.get(&pane_id) else {
            return div().flex_1().into_any_element();
        };

        let search_query = match &self.overlay {
            ActiveOverlay::Search { query, .. } => query.trim().to_ascii_lowercase(),
            _ => String::new(),
        };

        // Snapshot only lightweight metadata + visible block list so lock is held for microseconds.
        let (blocks_snapshot, cwd_str, git_branch, shell_prog) = {
            let eng = pty.engine().lock();
            (
                eng.blocks().iter().cloned().collect::<Vec<_>>(),
                compact_home_path(eng.current_dir()),
                eng.current_git_branch().map(str::to_string),
                pty.shell_program().to_string(),
            )
        };

        let scroll_handle = self.block_scroll_handles.get(&pane_id).cloned();
        let mut list = div()
            .id(("mt-blocks-scroll", pane_id))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .when_some(scroll_handle, |el, handle| el.track_scroll(&handle))
            .px(px(self.config.window.padding_x))
            .py(px(self.config.window.padding_y))
            .flex()
            .flex_col()
            .gap(px(self.config.window.block_spacing));

        if let Some(code) = self.workspace.panes.get(&pane_id).and_then(|m| m.exited) {
            list = list.child(
                div()
                    .rounded(px(10.0))
                    .bg(with_alpha(t.attention, 0.14))
                    .border_1()
                    .border_color(t.attention)
                    .px(px(12.0))
                    .py(px(8.0))
                    .text_size(px(12.0))
                    .text_color(t.attention)
                    .child(format!(
                        "Shell exited with status {code}. Press Cmd+W to close this pane."
                    )),
            );
        }

        if blocks_snapshot.is_empty() {
            list = list.child(render_welcome_card(
                &cwd_str,
                git_branch.as_deref(),
                &shell_prog,
                self.config.font.family.clone(),
                self.config.font.size,
                t,
            ));
        } else {
            for block in &blocks_snapshot {
                let is_search_hit = !search_query.is_empty() && block.matches_query(&search_query);
                list = list.child(self.render_block_card(
                    pane_id,
                    block,
                    &search_query,
                    is_search_hit,
                    cx,
                ));
            }
        }

        list.into_any_element()
    }

    fn render_block_card(
        &self,
        pane_id: u64,
        block: &CommandBlock,
        search_query: &str,
        is_search_hit: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let mono = self.config.font.family.clone();
        let font_sz = self.config.font.size;
        let bid = block.id;

        let status_color = match block.status {
            CommandStatus::Running => t.working,
            CommandStatus::Success(_) => t.done,
            CommandStatus::Error(_) => t.error,
        };
        let border_col = if is_search_hit {
            t.attention
        } else if block.status.is_running() {
            with_alpha(t.accent, 0.55)
        } else {
            t.border_subtle
        };

        let dir_label = compact_home_path(&block.working_dir);
        let duration_str = block.formatted_duration();
        let cmd_for_rerun = block.command_text.clone();
        let has_output = block.has_output();
        let visible_lines = block.visible_line_count();

        let header = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.accent)
                    .child(dir_label),
            )
            .when_some(block.git_branch.as_ref(), |el, branch| {
                el.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(5.0))
                        .bg(t.surface_raised)
                        .font_family(mono.clone())
                        .text_size(px(10.5))
                        .text_color(t.fg_muted)
                        .child(format!("git:{branch}")),
                )
            })
            .when_some(block.status.exit_code().filter(|&c| c != 0), |el, code| {
                el.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(5.0))
                        .bg(with_alpha(t.error, 0.16))
                        .font_family(mono.clone())
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.error)
                        .child(format!("exit {code}")),
                )
            })
            .when(block.status.is_running(), |el| {
                el.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(5.0))
                        .bg(t.accent_soft)
                        .font_family(mono.clone())
                        .text_size(px(10.5))
                        .text_color(t.accent)
                        .child("running"),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(11.0))
                    .text_color(t.fg_subtle)
                    .child(duration_str),
            )
            // Lazy Copy button: computes plain_output_text ONLY when clicked!
            .child(
                block_action_btn(
                    ("blk-cp", bid),
                    icons::COPY,
                    if has_output { "Copy" } else { "Cmd" },
                    t,
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    let text = app.ptys.get(&pane_id).and_then(|pty| {
                        let eng = pty.engine().lock();
                        eng.blocks().iter().find(|b| b.id == bid).map(|b| {
                            if b.has_output() {
                                b.plain_output_text()
                            } else {
                                b.command_text.clone()
                            }
                        })
                    });
                    if let Some(txt) = text {
                        app.copy_to_clipboard(txt, "block output");
                        cx.notify();
                    }
                })),
            )
            .child(
                block_action_btn(("blk-run", bid), icons::PLAY, "Run", t).on_click(cx.listener(
                    move |app, _, _, cx| {
                        app.submit_block_command(pane_id, cmd_for_rerun.clone());
                        cx.notify();
                    },
                )),
            )
            .child(
                block_action_btn(
                    ("blk-col", bid),
                    if block.is_collapsed {
                        icons::CHEVRON_RIGHT
                    } else {
                        icons::CHEVRON_DOWN
                    },
                    if block.is_collapsed { "Expand" } else { "Fold" },
                    t,
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    if let Some(pty) = app.ptys.get(&pane_id) {
                        pty.engine().lock().toggle_block_collapsed(bid);
                        cx.notify();
                    }
                })),
            );

        let mut card = div()
            .id(("mt-block-card", bid))
            .relative()
            .rounded(px(10.0))
            .bg(t.surface_elevated)
            .border_1()
            .border_color(border_col)
            .pl(px(15.0))
            .pr(px(12.0))
            .py(px(10.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(10.0))
                    .bottom(px(10.0))
                    .w(px(3.0))
                    .rounded_r(px(2.0))
                    .bg(status_color),
            )
            .child(header)
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(6.0))
                    .font_family(mono.clone())
                    .text_size(px(font_sz))
                    .child(
                        div()
                            .text_color(t.accent)
                            .font_weight(FontWeight::BOLD)
                            .child(">"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_color(t.fg)
                            .child(block.command_text.clone()),
                    ),
            );

        if block.is_collapsed {
            if visible_lines > 0 {
                card = card.child(
                    div()
                        .id(("blk-unfold", bid))
                        .cursor_pointer()
                        .font_family(mono)
                        .text_size(px(11.5))
                        .text_color(t.fg_subtle)
                        .hover(|s| s.text_color(t.fg_muted))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            if let Some(pty) = app.ptys.get(&pane_id) {
                                pty.engine().lock().toggle_block_collapsed(bid);
                                cx.notify();
                            }
                        }))
                        .child(format!("… {visible_lines} lines collapsed")),
                );
            }
        } else if visible_lines > 0 {
            let styled = build_block_output_styled_text(block, &t, &self.tokens, search_query);
            let truncated = visible_lines > MAX_RENDERED_LINES_PER_BLOCK;
            card = card.child(
                div()
                    .font_family(mono.clone())
                    .text_size(px((font_sz - 0.5).max(11.0)))
                    .line_height(px((font_sz * self.config.font.line_height).round()))
                    .text_color(t.fg)
                    .child(styled),
            );
            if truncated {
                card = card.child(
                    div()
                        .font_family(mono)
                        .text_size(px(11.0))
                        .text_color(t.fg_subtle)
                        .child(format!(
                            "Showing last {MAX_RENDERED_LINES_PER_BLOCK} of {visible_lines} lines · click Copy for full output"
                        )),
                );
            }
        }

        card
    }
}

fn block_action_btn(
    id: (&'static str, u64),
    svg_data: &'static [u8],
    label: &'static str,
    t: UiTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(20.0))
        .px(px(6.0))
        .gap(px(4.0))
        .rounded(px(5.0))
        .bg(t.surface_raised)
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(10.5))
        .text_color(t.fg_muted)
        .hover(|s| s.bg(t.surface_hover).text_color(t.fg))
        .child(icon(svg_data, 11.0, t.fg_muted))
        .child(label)
}
