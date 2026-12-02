//! Foreground PTY process inspection and CLI agent / TUI program classifier.

use std::path::Path;

/// Semantic category of the active foreground process inside a PTY.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramKind {
    Shell,
    Agent,
    Editor,
    Tui,
    Command,
}

/// Snapshot of a detected foreground process running in a terminal pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramInfo {
    pub raw_name: String,
    pub display_name: String,
    pub kind: ProgramKind,
}

impl ProgramInfo {
    pub fn classify(raw_name: &str) -> Self {
        let base = Path::new(raw_name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(raw_name)
            .trim()
            .trim_start_matches('-');
        let lower = base.to_ascii_lowercase();

        let (display, kind) = match lower.as_str() {
            "zsh" | "bash" | "fish" | "sh" | "dash" | "nu" | "nushell" | "pwsh" | "powershell" => {
                (lower.clone(), ProgramKind::Shell)
            }
            "agy" | "antigravity" => ("Antigravity".into(), ProgramKind::Agent),
            "claude" => ("Claude Code".into(), ProgramKind::Agent),
            "codex" => ("Codex".into(), ProgramKind::Agent),
            "gemini" => ("Gemini CLI".into(), ProgramKind::Agent),
            "opencode" => ("OpenCode".into(), ProgramKind::Agent),
            "aider" => ("Aider".into(), ProgramKind::Agent),
            "goose" => ("Goose".into(), ProgramKind::Agent),
            "amp" => ("Amp".into(), ProgramKind::Agent),
            "pi" => ("Pi".into(), ProgramKind::Agent),
            "crush" => ("Crush".into(), ProgramKind::Agent),
            "hermes" => ("Hermes".into(), ProgramKind::Agent),
            "kimi" => ("Kimi".into(), ProgramKind::Agent),
            "kiro-cli" | "kiro" => ("Kiro".into(), ProgramKind::Agent),
            "cursor-agent" | "agent" => ("Agent".into(), ProgramKind::Agent),
            "vim" | "nvim" | "vi" | "nano" | "hx" | "helix" | "emacs" | "micro" => {
                (lower.clone(), ProgramKind::Editor)
            }
            "htop" | "btop" | "top" | "lazygit" | "lazydocker" | "less" | "man" | "tmux"
            | "fzf" | "yazi" | "ranger" | "k9s" => (lower.clone(), ProgramKind::Tui),
            _ => (
                if base.is_empty() {
                    "shell".into()
                } else {
                    base.to_string()
                },
                ProgramKind::Command,
            ),
        };

        Self {
            raw_name: base.to_string(),
            display_name: display,
            kind,
        }
    }

    pub fn is_agent(&self) -> bool {
        self.kind == ProgramKind::Agent
    }

    pub fn is_shell(&self) -> bool {
        self.kind == ProgramKind::Shell
    }
}

/// Inspects the foreground process group of a POSIX PTY master fd (non-blocking).
#[cfg(target_os = "macos")]
pub fn inspect_foreground_process(master_fd: Option<i32>) -> Option<ProgramInfo> {
    let fd = master_fd?;
    if fd < 0 {
        return None;
    }
    // SAFETY: `tcgetpgrp` is a standard read-only POSIX ioctl on the PTY master fd.
    let pgid = unsafe { libc::tcgetpgrp(fd) };
    if pgid <= 0 {
        return None;
    }
    let name = macos_proc_name(pgid)?;
    Some(ProgramInfo::classify(&name))
}

#[cfg(target_os = "macos")]
fn macos_proc_name(pid: libc::pid_t) -> Option<String> {
    unsafe extern "C" {
        fn proc_name(pid: libc::c_int, buffer: *mut libc::c_void, buffersize: u32) -> libc::c_int;
    }
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is valid for `buf.len()` bytes; `proc_name` writes a NUL-terminated string.
    let len = unsafe { proc_name(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if len <= 0 {
        return None;
    }
    let slice = &buf[..(len as usize).min(buf.len())];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let name = std::str::from_utf8(&slice[..end]).ok()?.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

#[cfg(target_os = "linux")]
pub fn inspect_foreground_process(master_fd: Option<i32>) -> Option<ProgramInfo> {
    let fd = master_fd?;
    if fd < 0 {
        return None;
    }
    // SAFETY: `tcgetpgrp` is a read-only POSIX query on the PTY fd.
    let pgid = unsafe { libc::tcgetpgrp(fd) };
    if pgid <= 0 {
        return None;
    }
    let comm = std::fs::read_to_string(format!("/proc/{pgid}/comm")).ok()?;
    let trimmed = comm.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(ProgramInfo::classify(trimmed))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn inspect_foreground_process(_master_fd: Option<i32>) -> Option<ProgramInfo> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_shells_agents_editors_and_tuis() {
        assert_eq!(ProgramInfo::classify("/bin/zsh").kind, ProgramKind::Shell);
        let agy = ProgramInfo::classify("agy");
        assert_eq!(agy.kind, ProgramKind::Agent);
        assert_eq!(agy.display_name, "Antigravity");
        assert_eq!(ProgramInfo::classify("claude").kind, ProgramKind::Agent);
        assert_eq!(ProgramInfo::classify("nvim").kind, ProgramKind::Editor);
        assert_eq!(ProgramInfo::classify("htop").kind, ProgramKind::Tui);
        assert_eq!(ProgramInfo::classify("cargo").kind, ProgramKind::Command);
    }
}
