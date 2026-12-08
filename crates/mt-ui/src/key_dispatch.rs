//! Global workspace shortcut dispatch and top-level keyboard event routing.

use crate::state::{ActiveOverlay, MaterialApp};
use gpui::{Context, KeyDownEvent, Window};
use mt_core::PaneMode;
use mt_workspace::{InspectorTab, SplitAxis};

impl MaterialApp {
    pub fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        let cmd = if cfg!(target_os = "macos") {
            ks.modifiers.platform
        } else {
            ks.modifiers.control && ks.modifiers.shift
        };
        let key = ks.key.as_str();

        // 1. Global workspace shortcuts
        if cmd {
            match key {
                "k" => {
                    self.overlay = match self.overlay {
                        ActiveOverlay::CommandPalette { .. } => ActiveOverlay::None,
                        _ => ActiveOverlay::CommandPalette {
                            query: String::new(),
                            selected: 0,
                        },
                    };
                    cx.notify();
                    return;
                }
                "b" => {
                    self.workspace.sidebar_collapsed = !self.workspace.sidebar_collapsed;
                    self.persist_session();
                    cx.notify();
                    return;
                }
                "t" => {
                    self.create_tab_in_active_space(None, None, Vec::new());
                    cx.notify();
                    return;
                }
                "w" => {
                    if let Some(pid) = self.workspace.active_pane_id() {
                        self.close_pane(pid);
                        cx.notify();
                    }
                    return;
                }
                "d" => {
                    if let Some(pid) = self.workspace.active_pane_id() {
                        let axis = if ks.modifiers.shift {
                            SplitAxis::Horizontal
                        } else {
                            SplitAxis::Vertical
                        };
                        self.split_pane(pid, axis);
                        cx.notify();
                    }
                    return;
                }
                "e" if ks.modifiers.shift => {
                    self.toggle_inspector(InspectorTab::Files);
                    cx.notify();
                    return;
                }
                "g" if ks.modifiers.shift => {
                    self.toggle_inspector(InspectorTab::Changes);
                    cx.notify();
                    return;
                }
                "m" if ks.modifiers.shift => {
                    if let Some(pid) = self.workspace.active_pane_id() {
                        self.toggle_pane_mode(pid);
                        cx.notify();
                    }
                    return;
                }
                "enter" if ks.modifiers.shift => {
                    self.workspace.toggle_zoom_active_pane();
                    cx.notify();
                    return;
                }
                "n" if ks.modifiers.shift => {
                    let dir = self.active_pane_dir();
                    self.create_space_with_pty(None, dir, None, Vec::new());
                    cx.notify();
                    return;
                }
                "f" => {
                    self.overlay = match self.overlay {
                        ActiveOverlay::Search { .. } => ActiveOverlay::None,
                        _ => ActiveOverlay::Search {
                            query: String::new(),
                            active_idx: 0,
                        },
                    };
                    cx.notify();
                    return;
                }
                "l" => {
                    if let Some(pid) = self.workspace.active_pane_id()
                        && let Some(pty) = self.ptys.get(&pid)
                    {
                        pty.engine().lock().clear_blocks();
                        cx.notify();
                    }
                    return;
                }
                "," => {
                    self.overlay = ActiveOverlay::Settings;
                    cx.notify();
                    return;
                }
                "q" => {
                    self.flush_before_quit();
                    cx.quit();
                    return;
                }
                "]" | "[" => {
                    let forward = key == "]";
                    if let Some(sp) = self.workspace.active_space_mut()
                        && let Some(tab) = sp.active_tab_mut()
                        && let Some(next) = tab.root.cycle_leaf(tab.focused_pane, forward)
                    {
                        tab.focused_pane = next;
                        cx.notify();
                    }
                    return;
                }
                "v" => {
                    self.paste_clipboard_into_active_pane(cx);
                    return;
                }
                "c" => {
                    if let Some(pid) = self.workspace.active_pane_id()
                        && let Some(&(a, b)) = self.selections.get(&pid)
                        && let Some(pty) = self.ptys.get(&pid)
                    {
                        let text = pty.engine().lock().active_grid().extract_selection(a, b);
                        if !text.is_empty() {
                            self.copy_to_clipboard(text, "selection");
                            self.selections.remove(&pid);
                            cx.notify();
                            return;
                        }
                    }
                }
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    if let Ok(n) = key.parse::<usize>()
                        && let Some(sp) = self.workspace.active_space_mut()
                        && n <= sp.tabs.len()
                    {
                        sp.active_tab = n - 1;
                        self.refresh_active_inspector();
                        cx.notify();
                        return;
                    }
                }
                _ => {}
            }
        }

        // 2. Active modal / overlay input routing
        if !matches!(self.overlay, ActiveOverlay::None) {
            self.handle_overlay_key(event, window, cx);
            return;
        }

        // 3. Inline Git commit input inside Inspector drawer
        if self.inspector.commit_editing {
            self.handle_commit_input_key(event, cx);
            return;
        }

        // 4. Focused pane input routing (Block Input Dock vs Stream / Alt Screen PTY)
        let Some(pid) = self.workspace.active_pane_id() else {
            return;
        };
        let (is_alt, mode, app_cursor) = match self.ptys.get(&pid) {
            Some(pty) => {
                let eng = pty.engine().lock();
                (
                    eng.is_alt_screen(),
                    eng.mode(),
                    eng.active_grid().application_cursor_keys,
                )
            }
            None => return,
        };

        if !is_alt && mode == PaneMode::Blocks {
            self.handle_block_editor_key(pid, event, cx);
        } else {
            self.forward_key_to_pty(pid, event, app_cursor);
            cx.notify();
        }
    }
}
