//! Terminal behavior tab inside Settings Studio:
//! default pane mode, OSC 133 shell hooks, max blocks, and scrollback ring buffer size.

use crate::overlays::settings_modal::mode_pill;
use crate::state::MaterialApp;
use crate::theme::UiTheme;
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};
use mt_core::PaneMode;

impl MaterialApp {
    pub(super) fn render_settings_terminal_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let default_mode = self.config.window.default_pane_mode;
        let osc133 = self.config.shell.enable_osc133_hooks;
        let max_blocks = self.config.shell.max_blocks;
        let scrollback = self.config.shell.scrollback_lines;
        let restore_snaps = self.config.session.restore_snapshots;
        let used_mb = self.snapshot_usage_bytes as f64 / (1024.0 * 1024.0);
        let cap_mb = self.snapshots.cap_bytes() as f64 / (1024.0 * 1024.0);

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(term_row(
                "Default Pane Mode",
                "Material Command Blocks or direct GPU stream",
                t,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        mode_pill(
                            "set-mode-blocks",
                            "Blocks",
                            default_mode == PaneMode::Blocks,
                            t,
                        )
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.config.window.default_pane_mode = PaneMode::Blocks;
                            let _ = app.config_manager.save(&app.config);
                            cx.notify();
                        })),
                    )
                    .child(
                        mode_pill(
                            "set-mode-stream",
                            "Stream",
                            default_mode == PaneMode::Stream,
                            t,
                        )
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.config.window.default_pane_mode = PaneMode::Stream;
                            let _ = app.config_manager.save(&app.config);
                            cx.notify();
                        })),
                    ),
            ))
            .child(term_row(
                "Shell Integration (OSC 133 / OSC 7)",
                "Non-invasive zsh/bash/fish prompt & CWD tracking",
                t,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        mode_pill("set-osc-on", "Enabled", osc133, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.config.shell.enable_osc133_hooks = true;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        mode_pill("set-osc-off", "Off", !osc133, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.config.shell.enable_osc133_hooks = false;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            },
                        )),
                    ),
            ))
            .child(term_row(
                "Max Command Blocks",
                "Blocks retained per pane in Block Mode",
                t,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        mode_pill("set-blk-200", "200", max_blocks == 200, t).on_click(
                            cx.listener(|app, _, _, cx| {
                                app.config.shell.max_blocks = 200;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        mode_pill("set-blk-500", "500", max_blocks == 500, t).on_click(
                            cx.listener(|app, _, _, cx| {
                                app.config.shell.max_blocks = 500;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        mode_pill("set-blk-1000", "1000", max_blocks == 1000, t).on_click(
                            cx.listener(|app, _, _, cx| {
                                app.config.shell.max_blocks = 1000;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            }),
                        ),
                    ),
            ))
            .child(term_row(
                "Scrollback Ring Buffer",
                "Lines retained in Stream Mode per pane",
                t,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        mode_pill("set-sb-5k", "5k", scrollback == 5_000, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.config.shell.scrollback_lines = 5_000;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        mode_pill("set-sb-10k", "10k", scrollback == 10_000, t).on_click(
                            cx.listener(|app, _, _, cx| {
                                app.config.shell.scrollback_lines = 10_000;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        mode_pill("set-sb-25k", "25k", scrollback == 25_000, t).on_click(
                            cx.listener(|app, _, _, cx| {
                                app.config.shell.scrollback_lines = 25_000;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            }),
                        ),
                    ),
            ))
            .child(term_row(
                "Quick-Resume Disk Snapshots",
                "Restore terminal blocks, scrollback & splits lazily on startup",
                t,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        mode_pill("set-snap-on", "Enabled", restore_snaps, t).on_click(
                            cx.listener(|app, _, _, cx| {
                                app.config.session.restore_snapshots = true;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        mode_pill("set-snap-off", "Off", !restore_snaps, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.config.session.restore_snapshots = false;
                                let _ = app.config_manager.save(&app.config);
                                cx.notify();
                            },
                        )),
                    ),
            ))
            .child(term_row(
                "Snapshot Storage (500 MB Hard Cap)",
                format!("Using {used_mb:.1} MB of {cap_mb:.0} MB · smart LRU cleanup"),
                t,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        mode_pill("set-snap-now", "Save Now", false, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.checkpoint_dirty_panes(true);
                                app.show_toast("Saved session snapshots");
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        mode_pill("set-snap-clear", "Clear", false, t).on_click(cx.listener(
                            |app, _, _, cx| {
                                app.snapshots.enqueue_clear_all();
                                cx.notify();
                            },
                        )),
                    ),
            ))
            .into_any_element()
    }
}

fn term_row(
    title: &'static str,
    subtitle: impl Into<gpui::SharedString>,
    t: UiTheme,
    right: impl IntoElement,
) -> impl IntoElement {
    div()
        .p(px(10.0))
        .rounded(px(9.0))
        .bg(t.surface)
        .border_1()
        .border_color(t.border_subtle)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(12.2))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.fg)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(10.8))
                        .text_color(t.fg_subtle)
                        .child(subtitle.into()),
                ),
        )
        .child(right)
}
