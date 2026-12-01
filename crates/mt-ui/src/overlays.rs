//! Floating overlays: Command Palette, Quick Launcher, Settings, Rename, and Search (fleshed out in Phase 5).

use crate::state::{ActiveOverlay, MaterialApp};
use gpui::{AnyElement, Context, KeyDownEvent, Window};

impl MaterialApp {
    pub fn render_active_overlay(&self, _cx: &mut Context<Self>) -> Option<AnyElement> {
        None
    }

    pub fn handle_overlay_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key.as_str() == "escape" {
            self.overlay = ActiveOverlay::None;
            cx.notify();
        }
    }
}
