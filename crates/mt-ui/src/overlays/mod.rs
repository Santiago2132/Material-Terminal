//! Overlay router & backdrop for Command Palette, Quick Launcher, Settings, Rename, and Search.

pub mod font_catalog;
pub mod launcher_and_dialogs;
pub mod palette;
pub mod palette_items;
pub mod settings_format;
pub mod settings_modal;
pub mod settings_terminal;
pub mod settings_typography;
pub mod space_editor;

use crate::state::{ActiveOverlay, MaterialApp};
use crate::theme::with_alpha;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

impl MaterialApp {
    pub fn render_active_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.overlay {
            ActiveOverlay::None => None,
            ActiveOverlay::CommandPalette { query, selected } => {
                Some(self.render_command_palette(query, *selected, cx))
            }
            ActiveOverlay::QuickLauncher => Some(self.render_quick_launcher(cx)),
            ActiveOverlay::Settings => Some(self.render_settings_modal(cx)),
            ActiveOverlay::Rename { draft, .. } => Some(self.render_rename_modal(draft, cx)),
            ActiveOverlay::Search { query, active_idx } => {
                Some(self.render_search_overlay(query, *active_idx, cx))
            }
            ActiveOverlay::EditSpace {
                draft, icon, color, ..
            } => Some(self.render_space_editor(draft, *icon, *color, cx)),
        }
    }

    pub fn handle_overlay_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            self.overlay = ActiveOverlay::None;
            cx.notify();
            return;
        }

        match self.overlay.clone() {
            ActiveOverlay::CommandPalette { query, selected } => {
                self.handle_palette_key(query, selected, event, cx);
            }
            ActiveOverlay::QuickLauncher => {
                if !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.control
                    && let Ok(n) = key.parse::<usize>()
                    && (1..=9).contains(&n)
                {
                    let installed: Vec<_> = self
                        .installed_agents
                        .iter()
                        .filter(|a| a.installed)
                        .cloned()
                        .collect();
                    if let Some(agent) = installed.get(n - 1) {
                        self.overlay = ActiveOverlay::None;
                        self.create_tab_in_active_space(
                            Some(agent.name.into()),
                            Some(agent.binary.into()),
                            agent.args.iter().map(|s| (*s).into()).collect(),
                        );
                        cx.notify();
                    }
                }
            }
            ActiveOverlay::Rename { target, mut draft } => {
                match key {
                    "enter" => {
                        self.overlay = ActiveOverlay::Rename { target, draft };
                        self.commit_rename();
                    }
                    "backspace" => {
                        draft.pop();
                        self.overlay = ActiveOverlay::Rename { target, draft };
                    }
                    _ => {
                        if !event.keystroke.modifiers.platform
                            && !event.keystroke.modifiers.control
                            && let Some(ch) = &event.keystroke.key_char
                        {
                            draft.push_str(ch);
                            self.overlay = ActiveOverlay::Rename { target, draft };
                        }
                    }
                }
                cx.notify();
            }
            ActiveOverlay::Search {
                mut query,
                active_idx,
            } => {
                match key {
                    "backspace" => {
                        query.pop();
                        self.overlay = ActiveOverlay::Search {
                            query,
                            active_idx: 0,
                        };
                    }
                    "enter" => {
                        let next = if event.keystroke.modifiers.shift {
                            active_idx.saturating_sub(1)
                        } else {
                            active_idx + 1
                        };
                        self.overlay = ActiveOverlay::Search {
                            query,
                            active_idx: next,
                        };
                    }
                    _ => {
                        if !event.keystroke.modifiers.platform
                            && !event.keystroke.modifiers.control
                            && let Some(ch) = &event.keystroke.key_char
                        {
                            query.push_str(ch);
                            self.overlay = ActiveOverlay::Search {
                                query,
                                active_idx: 0,
                            };
                        }
                    }
                }
                cx.notify();
            }
            ActiveOverlay::EditSpace { .. } => self.handle_space_editor_key(event, cx),
            ActiveOverlay::Settings | ActiveOverlay::None => {}
        }
    }

    pub(super) fn wrap_modal_backdrop(
        &self,
        card: AnyElement,
        top_offset: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id("mt-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(with_alpha(gpui::rgb_to_hsla(gpui::rgb(0x000000)), 0.45))
            .flex()
            .justify_center()
            .items_start()
            .pt(px(top_offset))
            .on_click(cx.listener(|app, _, _, cx| {
                app.overlay = ActiveOverlay::None;
                cx.notify();
            }))
            .child(card)
            .into_any_element()
    }
}
