//! Pane terminal content host (upgraded to custom GPU CellGrid + virtualized Block Mode in Phase 4).

use crate::state::MaterialApp;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

impl MaterialApp {
    pub fn render_pane_content(
        &self,
        _pane_id: u64,
        _is_focused: bool,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .bg(self.theme.surface)
            .p(px(12.0))
            .text_size(px(12.5))
            .text_color(self.theme.fg_muted)
            .child("Terminal surface ready")
            .into_any_element()
    }
}
