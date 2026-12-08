//! Native pure-Rust GPUI interface for Material Terminal 2.0 ("Material Tonal Craft").

pub mod actions;
pub mod app_icon;
pub mod block_input_keys;
pub mod event_poll;
pub mod icons;
pub mod inspector;
pub mod key_dispatch;
pub mod overlays;
pub mod sidebar;
pub mod snapshot_ctrl;
pub mod space_style;
pub mod state;
pub mod statusbar;
pub mod terminal_view;
pub mod theme;
pub mod topbar;
pub mod window_controls;
pub mod workspace_view;

#[cfg(test)]
mod tests;

use gpui::{
    App, Context, Focusable, InteractiveElement, IntoElement, ParentElement, QuitMode, Render,
    Styled, TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowOptions, bounds, div,
    point, prelude::*, px, size,
};
use state::MaterialApp;

impl Focusable for MaterialApp {
    fn focus_handle(&self, _cx: &App) -> gpui::FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for MaterialApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focus_handle.is_focused(window) {
            window.focus(&self.focus_handle, cx);
        }

        let t = self.theme;
        let ui_font = self.config.font.ui_family.clone();

        div()
            .id("mt-root")
            .size_full()
            .relative()
            .bg(t.canvas)
            .text_color(t.fg)
            .font_family(ui_font)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|app, event, window, cx| {
                app.handle_key_down(event, window, cx);
            }))
            .flex()
            .flex_row()
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(self.render_top_bar(window, cx))
                    .when_some(self.config_error.clone(), |el, err| {
                        el.child(
                            div()
                                .px(px(12.0))
                                .py(px(5.0))
                                .bg(theme::with_alpha(t.error, 0.16))
                                .border_b_1()
                                .border_color(t.error)
                                .text_size(px(11.5))
                                .text_color(t.error)
                                .child(format!(
                                    "Config error (previous valid config active): {err}"
                                )),
                        )
                    })
                    .child(self.render_workspace_body(cx))
                    .child(self.render_status_bar(cx)),
            )
            .when_some(self.render_active_overlay(cx), |el, ov| el.child(ov))
    }
}

/// Launches the native pure-Rust GPUI Material Terminal desktop application.
pub fn run_material_terminal() {
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            // Defer window creation by one main-loop turn so `gpui_ce_macos`'s
            // `did_finish_launching` releases its `MacPlatformState` mutex before
            // `open_window` locks it (avoids a re-entrant deadlock on macOS).
            cx.spawn(async move |cx| {
                cx.update(|cx| {
                    app_icon::apply_native_app_icon();
                    let win_bounds = WindowBounds::Windowed(bounds(
                        point(px(120.0), px(60.0)),
                        size(px(1280.0), px(840.0)),
                    ));
                    let titlebar = TitlebarOptions {
                        title: Some("Material Terminal".into()),
                        appears_transparent: true,
                        traffic_light_position: if cfg!(target_os = "macos") {
                            Some(point(px(12.0), px(15.0)))
                        } else {
                            None
                        },
                    };
                    let options = WindowOptions {
                        window_bounds: Some(win_bounds),
                        titlebar: Some(titlebar),
                        window_decorations: if cfg!(target_os = "macos") {
                            None
                        } else {
                            Some(WindowDecorations::Client)
                        },
                        app_id: Some("material-terminal".to_string()),
                        app_owns_titlebar_drag: true,
                        window_min_size: Some(size(px(720.0), px(460.0))),
                        ..WindowOptions::default()
                    };

                    cx.open_window(options, |window, cx| {
                        let entity = cx.new(MaterialApp::new);
                        let focus = entity.read(cx).focus_handle.clone();
                        let close_ent = entity.clone();
                        window.on_window_should_close(cx, move |_, cx| {
                            close_ent.update(cx, |app, _| {
                                app.flush_before_quit();
                            });
                            true
                        });
                        window.focus(&focus, cx);
                        entity
                    })
                    .expect("Failed to open Material Terminal window");
                    cx.activate(true);
                });
            })
            .detach();
        });
}
