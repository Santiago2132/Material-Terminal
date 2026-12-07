//! Cross-platform client-side window controls (Minimize, Maximize/Restore, Close)
//! for Linux (Wayland/X11 CSD) and Windows, integrating with GPUI's `WindowControlArea`
//! hitboxes for native Windows 11 Snap Layouts and Linux compositor ergonomics.

use crate::icons::{self, icon};
use crate::theme::UiTheme;
use gpui::{
    AnyElement, Decorations, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, div, px, rgb, rgb_to_hsla,
};

/// Returns `true` when the current platform and window decoration mode require
/// client-side minimize/maximize/close buttons in the top bar.
pub fn should_show_client_window_controls(window: &Window) -> bool {
    if cfg!(target_os = "macos") {
        return false;
    }
    if cfg!(target_os = "windows") {
        return true;
    }
    matches!(window.window_decorations(), Decorations::Client { .. })
}

/// Renders native-feel Minimize, Maximize/Restore, and Close controls for Linux and Windows.
/// Returns `None` on macOS (which uses system traffic lights) or Linux server-side decorations.
pub fn render_window_controls(window: &Window, t: UiTheme) -> Option<AnyElement> {
    if !should_show_client_window_controls(window) {
        return None;
    }

    let controls = window.window_controls();
    let is_maximized = window.is_maximized();
    let mut group = div()
        .id("mt-win-controls")
        .flex_none()
        .h_full()
        .pl(px(6.0))
        .flex()
        .items_center()
        .gap(px(2.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        });

    if controls.minimize {
        group = group.child(
            win_ctrl_btn("win-ctrl-min", WindowControlArea::Min, t)
                .on_click(|_, window, _| {
                    window.minimize_window();
                })
                .child(icon(icons::WINDOW_MINIMIZE, 13.0, t.fg_muted)),
        );
    }

    if controls.maximize {
        let max_icon = if is_maximized {
            icons::WINDOW_RESTORE
        } else {
            icons::WINDOW_MAXIMIZE
        };
        group = group.child(
            win_ctrl_btn("win-ctrl-max", WindowControlArea::Max, t)
                .on_click(|_, window, _| {
                    window.zoom_window();
                })
                .child(icon(max_icon, 12.5, t.fg_muted)),
        );
    }

    let close_fg_hover = rgb_to_hsla(rgb(0xffffff));
    group = group.child(
        div()
            .id("win-ctrl-close")
            .w(px(34.0))
            .h(px(28.0))
            .rounded(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .window_control_area(WindowControlArea::Close)
            .text_color(t.fg_muted)
            .hover(move |s| s.bg(t.error).text_color(close_fg_hover))
            .on_click(|_, window, _| {
                window.remove_window();
            })
            .child(icon(icons::CLOSE, 13.0, t.fg_muted)),
    );

    Some(group.into_any_element())
}

fn win_ctrl_btn(
    id: &'static str,
    area: WindowControlArea,
    t: UiTheme,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(34.0))
        .h(px(28.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .window_control_area(area)
        .hover(move |s| s.bg(t.surface_hover))
}
