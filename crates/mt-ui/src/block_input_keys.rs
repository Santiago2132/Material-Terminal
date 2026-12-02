//! Keyboard editing handler for the Block Mode floating multiline input dock
//! (history navigation, ghost-text acceptance, word deletion, Ctrl+C/Ctrl+D, and PTY forwarding).

use crate::state::MaterialApp;
use gpui::{Context, KeyDownEvent};
use mt_core::PaneMode;
use mt_vt::{TermKey, TermModifiers, encode_term_key};

impl MaterialApp {
    pub(crate) fn handle_block_editor_key(
        &mut self,
        pane_id: u64,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        let key = ks.key.as_str();

        if ks.modifiers.control && !ks.modifiers.platform && !ks.modifiers.alt {
            if key == "c" {
                if let Some(pty) = self.ptys.get(&pane_id) {
                    pty.send_interrupt();
                }
                if let Some(ed) = self.editors.get_mut(&pane_id) {
                    ed.clear();
                }
                cx.notify();
                return;
            }
            if key == "d" {
                if let Some(pty) = self.ptys.get(&pane_id) {
                    pty.write_bytes(&[0x04]);
                }
                cx.notify();
                return;
            }
        }

        let recent: Vec<String> = self
            .history
            .recent_snapshot(200)
            .into_iter()
            .map(|h| h.command)
            .collect();

        match key {
            "enter" => {
                if ks.modifiers.shift {
                    if let Some(ed) = self.editors.get_mut(&pane_id) {
                        ed.insert_str("\n");
                    }
                } else {
                    let cmd = self
                        .editors
                        .get_mut(&pane_id)
                        .map(|ed| {
                            let s = std::mem::take(&mut ed.buffer);
                            ed.clear();
                            s
                        })
                        .unwrap_or_default();
                    self.submit_block_command(pane_id, cmd);
                }
            }
            "backspace" => {
                if let Some(ed) = self.editors.get_mut(&pane_id) {
                    if ks.modifiers.alt {
                        ed.delete_word_back();
                    } else {
                        ed.backspace();
                    }
                }
                self.refresh_ghost_for_pane(pane_id);
            }
            "tab" => {
                if let Some(ed) = self.editors.get_mut(&pane_id)
                    && ed.accept_ghost()
                {
                    self.refresh_ghost_for_pane(pane_id);
                }
            }
            "right" => {
                let accepted = self
                    .editors
                    .get_mut(&pane_id)
                    .is_some_and(|ed| ed.cursor_byte == ed.buffer.len() && ed.accept_ghost());
                if accepted {
                    self.refresh_ghost_for_pane(pane_id);
                } else if let Some(ed) = self.editors.get_mut(&pane_id) {
                    ed.move_right();
                }
            }
            "left" => {
                if let Some(ed) = self.editors.get_mut(&pane_id) {
                    ed.move_left();
                }
            }
            "home" => {
                if let Some(ed) = self.editors.get_mut(&pane_id) {
                    ed.move_home();
                }
            }
            "end" => {
                if let Some(ed) = self.editors.get_mut(&pane_id) {
                    ed.move_end();
                }
            }
            "up" => {
                if let Some(ed) = self.editors.get_mut(&pane_id)
                    && !recent.is_empty()
                {
                    match ed.history_idx {
                        None => {
                            ed.draft_backup = ed.buffer.clone();
                            ed.history_idx = Some(0);
                            ed.buffer = recent[0].clone();
                        }
                        Some(idx) if idx + 1 < recent.len() => {
                            ed.history_idx = Some(idx + 1);
                            ed.buffer = recent[idx + 1].clone();
                        }
                        _ => {}
                    }
                    ed.cursor_byte = ed.buffer.len();
                    ed.ghost_suffix = None;
                }
            }
            "down" => {
                if let Some(ed) = self.editors.get_mut(&pane_id) {
                    match ed.history_idx {
                        Some(0) => {
                            ed.history_idx = None;
                            ed.buffer = std::mem::take(&mut ed.draft_backup);
                        }
                        Some(idx) => {
                            ed.history_idx = Some(idx - 1);
                            ed.buffer = recent.get(idx - 1).cloned().unwrap_or_default();
                        }
                        None => {}
                    }
                    ed.cursor_byte = ed.buffer.len();
                    ed.ghost_suffix = None;
                }
            }
            _ => {
                if !ks.modifiers.platform
                    && !ks.modifiers.control
                    && let Some(ch) = &ks.key_char
                    && !ch.is_empty()
                {
                    if let Some(ed) = self.editors.get_mut(&pane_id) {
                        ed.insert_str(ch);
                    }
                    self.refresh_ghost_for_pane(pane_id);
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn forward_key_to_pty(
        &mut self,
        pane_id: u64,
        event: &KeyDownEvent,
        app_cursor: bool,
    ) {
        let Some(pty) = self.ptys.get(&pane_id) else {
            return;
        };
        let ks = &event.keystroke;
        self.scroll_offsets.insert(pane_id, 0);

        let mods = TermModifiers {
            ctrl: ks.modifiers.control,
            alt: ks.modifiers.alt,
            shift: ks.modifiers.shift,
            super_key: ks.modifiers.platform,
        };

        if let Some(term_key) = map_gpui_key(ks.key.as_str())
            && let Some(bytes) = encode_term_key(term_key, mods, app_cursor)
        {
            pty.write_bytes(&bytes);
            return;
        }
        if !mods.ctrl
            && !mods.super_key
            && let Some(text) = &ks.key_char
            && !text.is_empty()
        {
            if mods.alt {
                let mut payload = vec![0x1b];
                payload.extend_from_slice(text.as_bytes());
                pty.write_bytes(&payload);
            } else {
                pty.write_bytes(text.as_bytes());
            }
        }
    }

    pub(crate) fn paste_clipboard_into_active_pane(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.clipboard.as_mut().and_then(|c| c.get_text().ok()) else {
            return;
        };
        let Some(pid) = self.workspace.active_pane_id() else {
            return;
        };
        let (is_alt, mode, bracketed) = match self.ptys.get(&pid) {
            Some(pty) => {
                let eng = pty.engine().lock();
                (
                    eng.is_alt_screen(),
                    eng.mode(),
                    eng.active_grid().bracketed_paste,
                )
            }
            None => return,
        };
        if !is_alt && mode == PaneMode::Blocks {
            if let Some(ed) = self.editors.get_mut(&pid) {
                ed.insert_str(&text);
            }
            self.refresh_ghost_for_pane(pid);
        } else if let Some(pty) = self.ptys.get(&pid) {
            if bracketed {
                let mut payload = Vec::with_capacity(text.len() + 12);
                payload.extend_from_slice(b"\x1b[200~");
                payload.extend_from_slice(text.as_bytes());
                payload.extend_from_slice(b"\x1b[201~");
                pty.write_bytes(&payload);
            } else {
                pty.write_bytes(text.as_bytes());
            }
        }
        cx.notify();
    }
}

fn map_gpui_key(key: &str) -> Option<TermKey> {
    Some(match key {
        "enter" => TermKey::Enter,
        "backspace" => TermKey::Backspace,
        "tab" => TermKey::Tab,
        "escape" => TermKey::Escape,
        "up" => TermKey::ArrowUp,
        "down" => TermKey::ArrowDown,
        "left" => TermKey::ArrowLeft,
        "right" => TermKey::ArrowRight,
        "home" => TermKey::Home,
        "end" => TermKey::End,
        "pageup" => TermKey::PageUp,
        "pagedown" => TermKey::PageDown,
        "insert" => TermKey::Insert,
        "delete" => TermKey::Delete,
        "f1" => TermKey::F1,
        "f2" => TermKey::F2,
        "f3" => TermKey::F3,
        "f4" => TermKey::F4,
        "f5" => TermKey::F5,
        "f6" => TermKey::F6,
        "f7" => TermKey::F7,
        "f8" => TermKey::F8,
        "f9" => TermKey::F9,
        "f10" => TermKey::F10,
        "f11" => TermKey::F11,
        "f12" => TermKey::F12,
        "space" => TermKey::Char(' '),
        s if s.len() == 1 => TermKey::Char(s.chars().next()?),
        _ => return None,
    })
}
