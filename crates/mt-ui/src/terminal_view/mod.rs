//! Hybrid pane terminal surface host:
//! - Custom GPU `TerminalGridElement` for Alt Screen TUIs (`agy`, `nvim`, `htop`) and Stream Mode
//! - Material Tonal Command Blocks timeline + Floating Input Dock for Block Mode.

pub(crate) mod block_styled;
pub mod blocks_view;
pub mod grid_element;
pub(crate) mod grid_mouse;
pub mod input_dock;

use crate::state::MaterialApp;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div};
use grid_element::TerminalGridElement;
use mt_core::PaneMode;

impl MaterialApp {
    pub fn render_pane_content(
        &self,
        pane_id: u64,
        is_focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(pty) = self.ptys.get(&pane_id) else {
            return div()
                .flex_1()
                .min_h_0()
                .bg(self.theme.surface)
                .into_any_element();
        };

        let (is_alt, mode) = {
            let eng = pty.engine().lock();
            (eng.is_alt_screen(), eng.mode())
        };

        if is_alt || mode == PaneMode::Stream {
            let entity = cx.entity().clone();
            let engine = pty.engine().clone();
            let scroll_offset = self.scroll_offsets.get(&pane_id).copied().unwrap_or(0);
            let selection = self.selections.get(&pane_id).copied();

            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .bg(self.theme.surface)
                .child(TerminalGridElement {
                    pane_id,
                    entity,
                    engine,
                    theme: self.theme,
                    tokens: self.tokens.clone(),
                    font_family: self.config.font.family.clone(),
                    font_size: self.config.font.size,
                    line_height: self.config.font.line_height,
                    ligatures: self.config.font.ligatures,
                    is_focused,
                    scroll_offset,
                    selection,
                })
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .bg(self.theme.surface)
                .flex()
                .flex_col()
                .child(self.render_blocks_timeline(pane_id, cx))
                .child(self.render_floating_input_dock(pane_id, is_focused, cx))
                .into_any_element()
        }
    }
}
