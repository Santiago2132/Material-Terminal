//! UI-agnostic keyboard and SGR mouse event encoders for PTY stdin.

/// UI-independent keyboard modifier flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TermModifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
}

impl TermModifiers {
    /// Returns xterm CSI modifier parameter (`1 + shift + 2*alt + 4*ctrl`) when > 1.
    #[inline]
    fn xterm_param(self) -> Option<u8> {
        let mut mask = 0u8;
        if self.shift {
            mask |= 1;
        }
        if self.alt {
            mask |= 2;
        }
        if self.ctrl {
            mask |= 4;
        }
        if mask > 0 { Some(mask + 1) } else { None }
    }
}

/// UI-independent key variants encoded to VT/ANSI sequences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermKey {
    Char(char),
    Enter,
    Backspace,
    Tab,
    Escape,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
}

/// Mouse button for SGR 1006 terminal mouse reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
    None,
}

/// Mouse event phase for SGR 1006 reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEventKind {
    Press,
    Release,
    Drag,
    Move,
}

/// Encodes a mouse event into SGR 1006 escape bytes (`\x1b[<btn;col;rowM/m`), 1-based coords.
pub fn encode_mouse_sgr(
    button: MouseButton,
    kind: MouseEventKind,
    col_zero_based: usize,
    row_zero_based: usize,
    modifiers: TermModifiers,
) -> Vec<u8> {
    let mut code: u8 = match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
        MouseButton::None => 3,
        MouseButton::WheelUp => 64,
        MouseButton::WheelDown => 65,
    };
    if matches!(kind, MouseEventKind::Drag | MouseEventKind::Move) {
        code |= 32;
    }
    if modifiers.shift {
        code |= 4;
    }
    if modifiers.alt {
        code |= 8;
    }
    if modifiers.ctrl {
        code |= 16;
    }
    let suffix = if matches!(kind, MouseEventKind::Release) {
        'm'
    } else {
        'M'
    };
    format!(
        "\x1b[<{code};{};{}{suffix}",
        col_zero_based + 1,
        row_zero_based + 1
    )
    .into_bytes()
}

/// Encodes a UI-agnostic keyboard event into VT/ANSI escape bytes for PTY stdin.
pub fn encode_term_key(
    key: TermKey,
    modifiers: TermModifiers,
    application_cursor_keys: bool,
) -> Option<Vec<u8>> {
    if modifiers.ctrl
        && !modifiers.super_key
        && let Some(ctrl_byte) = key_to_ctrl_byte(key)
    {
        return if modifiers.alt {
            Some(vec![0x1b, ctrl_byte])
        } else {
            Some(vec![ctrl_byte])
        };
    }

    if modifiers.alt
        && !modifiers.ctrl
        && !modifiers.super_key
        && let TermKey::Char(ch) = key
    {
        let mut bytes = vec![0x1b];
        let mut buf = [0u8; 4];
        bytes.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        return Some(bytes);
    }

    let mod_param = modifiers.xterm_param();
    let csi_prefix = if application_cursor_keys && mod_param.is_none() {
        "\x1bO"
    } else {
        "\x1b["
    };

    let arrow = |letter: char| -> Vec<u8> {
        match mod_param {
            Some(m) => format!("\x1b[1;{m}{letter}").into_bytes(),
            None => format!("{csi_prefix}{letter}").into_bytes(),
        }
    };

    let tilde = |num: u8| -> Vec<u8> {
        match mod_param {
            Some(m) => format!("\x1b[{num};{m}~").into_bytes(),
            None => format!("\x1b[{num}~").into_bytes(),
        }
    };

    let seq = match key {
        TermKey::Enter => {
            if modifiers.alt {
                b"\x1b\r".to_vec()
            } else {
                b"\r".to_vec()
            }
        }
        TermKey::Backspace => {
            if modifiers.alt {
                b"\x1b\x7f".to_vec()
            } else {
                b"\x7f".to_vec()
            }
        }
        TermKey::Tab => {
            if modifiers.shift {
                b"\x1b[Z".to_vec()
            } else {
                b"\t".to_vec()
            }
        }
        TermKey::Escape => b"\x1b".to_vec(),
        TermKey::ArrowUp => arrow('A'),
        TermKey::ArrowDown => arrow('B'),
        TermKey::ArrowRight => arrow('C'),
        TermKey::ArrowLeft => arrow('D'),
        TermKey::Home => arrow('H'),
        TermKey::End => arrow('F'),
        TermKey::Insert => tilde(2),
        TermKey::Delete => tilde(3),
        TermKey::PageUp => tilde(5),
        TermKey::PageDown => tilde(6),
        TermKey::F1 => arrow('P'),
        TermKey::F2 => arrow('Q'),
        TermKey::F3 => arrow('R'),
        TermKey::F4 => arrow('S'),
        TermKey::F5 => tilde(15),
        TermKey::F6 => tilde(17),
        TermKey::F7 => tilde(18),
        TermKey::F8 => tilde(19),
        TermKey::F9 => tilde(20),
        TermKey::F10 => tilde(21),
        TermKey::F11 => tilde(23),
        TermKey::F12 => tilde(24),
        TermKey::Char(_) => return None,
    };

    Some(seq)
}

fn key_to_ctrl_byte(key: TermKey) -> Option<u8> {
    let TermKey::Char(ch) = key else {
        return None;
    };
    match ch.to_ascii_lowercase() {
        'a'..='z' => Some((ch.to_ascii_lowercase() as u8) - b'a' + 1),
        ' ' | '@' => Some(0),
        '[' => Some(27),
        '\\' => Some(28),
        ']' => Some(29),
        '^' => Some(30),
        '_' => Some(31),
        _ => None,
    }
}
