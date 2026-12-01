//! Right-hand Inspector Drawer (`Files` and `Git Changes`, implemented in full in Phase 5).

use crate::state::MaterialApp;
use gpui::{AnyElement, Context, IntoElement, KeyDownEvent, ParentElement, Styled, div, px};

impl MaterialApp {
    pub fn render_inspector_drawer(&self, _cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        div()
            .w(px(360.0))
            .h_full()
            .flex_none()
            .rounded(px(self.config.window.corner_radius))
            .bg(t.surface)
            .border_1()
            .border_color(t.border)
            .p(px(12.0))
            .text_size(px(12.0))
            .text_color(t.fg_muted)
            .child("Inspector Drawer")
            .into_any_element()
    }

    pub fn handle_commit_input_key(&mut self, _event: &KeyDownEvent, _cx: &mut Context<Self>) {}
}
