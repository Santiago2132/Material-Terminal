# Material Terminal — Vision & Architectural Purpose

## Why Material Terminal?

Modern developer workflows bounce constantly between shell commands, multiple project repositories/git worktrees, full-screen CLI AI agents (`agy`, `claude`, `codex`, `gemini`, `opencode`), and quick file/git diff checks. Yet most terminals force a compromise between bare 1970s teletype buffers or heavy Electron/WebView shells burdened by JS bridges, high memory usage, and telemetry.

**Material Terminal 2.0** solves this in **100% pure native Rust** over GPU (`gpui-ce` / Metal / Vulkan):

1. **Material Tonal Craft Design:** Quiet, disciplined surface hierarchy (`canvas` → `sidebar` → `surface` → `surface_elevated` → `popover`), crisp hairline borders, 10px framed terminal cards, frameless macOS traffic-light chrome, original inline GPU-cached SVG icons, and 8 curated palettes (including *Atom Slate*, *Obsidian Craft*, *Tokyo Night*, *Teal Frost*, *Catppuccin Mocha*, *Dracula*, *Gruvbox Dark*, and *Porcelain Light*) plus custom `~/.config/material-terminal/themes/*.toml` support.
2. **Hybrid Terminal Engine (Blocks + Direct GPU Stream):**
   - **Block Mode** for everyday shell commands: Warp-inspired elevated Material command cards with `OSC 133` + `OSC 7` CWD/Git badges, TrueColor ANSI output, hover actions (Copy Command, Copy Output, Re-run, Collapse), and a floating multiline Input Dock with instant `<20µs` RAM-cached SQLite history + async path ghost autocomplete.
   - **Direct GPU `CellGrid` Mode** for interactive TUIs & CLI agents: automatic instant handoff on `CSI ?1049h` (plus 1-click / `Cmd+Shift+M` per-pane toggle between `Blocks` and `Stream`), powered by 16-byte packed `Cell` structs, `VecDeque` O(1) scrollback ring buffers, `CSI ?2026` Synchronized Output, and SGR 1006 mouse tracking.
3. **Spaces, Worktrees, Live Agents & Native Git Inspector:**
   - Collapsible **Spaces Tree** sidebar organizing project roots, nested git worktrees, child terminals, and a live **Agents** panel automatically inferring `Working`, `Done`, `Needs Attention`, or `Idle` status from foreground PTY processes (`tcgetpgrp` + `proc_name` / `/proc`).
   - Built-in right-hand **Files** (`.gitignore`-aware lazy tree + preview) and **Git Changes** (lock-free `--no-optional-locks` status, inline unified diff via `similar`, stage/unstage, and commit) drawer — all strictly off the UI thread.

---

## Core Design Principles

- **Zero WebView, Zero JS Bridge, Zero Telemetry:** Every layer — VT parser, PTY reader, SQLite worker, Git service, workspace model, and Metal/Vulkan GPU UI — is compiled native Rust. All state stays local under `~/.config/material-terminal/` and `~/.local/share/material-terminal/`.
- **Strict Decoupled Workspace Architecture:** Six UI-agnostic core crates (`mt-core`, `mt-vt`, `mt-pty`, `mt-history`, `mt-git`, `mt-workspace`) cleanly separated from the GPUI presentation layer (`mt-ui`), with every source file strictly kept ≤ 400 lines.
- **Fail-Safe Live Customization:** Editing `~/.config/material-terminal/config.toml` reloads live via `notify`; invalid syntax never crashes active sessions and surfaces an inline banner while retaining the last valid configuration.
