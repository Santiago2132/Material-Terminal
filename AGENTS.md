# AGENTS.md — Material Terminal Architecture & Engineering Guidelines

## Project Overview

**Material Terminal** (`material-terminal`, v0.2.0) is a 100% pure-Rust, GPU-accelerated workspace terminal emulator combining a **Material Tonal Craft** design system, **Hybrid Command Blocks + Direct Stream Mode**, **Project Spaces & CLI Agents**, and a native **Files + Git Changes** inspector.

- **Repository:** `https://github.com/Santiago2132/Material-Terminal`
- **Primary Language:** Rust (Edition 2024 / `rustc >= 1.95`)
- **Rendering Stack:** Pure Rust native GPU UI (`gpui-ce 0.3` + `gpui_ce_platform 0.3` over Metal on macOS, Vulkan/DX12 elsewhere) — zero WebView, zero JS/IPC bridge.

---

## Cargo Workspace & Crate Architecture

```text
Cargo.toml                     # Workspace root + material-terminal desktop binary
src/
├── main.rs                    # Launches mt_ui::run_material_terminal()
└── lib.rs                     # Public workspace crate re-exports
crates/
├── mt-core/                   # UI-agnostic TOML AppConfig, 8 built-in + custom themes, notify hot-reload
├── mt-vt/                     # 16-byte packed Cell grid, O(1) VecDeque ring buffers, OSC 133/7/0/8, CSI ?2026 & SGR 1006
├── mt-pty/                    # Non-blocking portable-pty, reader-thread VTE parser (120Hz coalesced), zsh/bash/fish hooks, fg process detector
├── mt-history/                # Async SQLite worker + 2,000-entry RAM prefix cache (<20µs ghost suffix) + async FS path scan
├── mt-git/                    # Zero-spawn .git/HEAD reader, lock-free status/diff (similar), .gitignore file browser, 2-worker GitService
├── mt-snapshot/               # Pure-Rust DEFLATE MTSN snapshot store, 500 MiB BudgetedWriter cap, smart LRU cleanup, async worker
├── mt-workspace/              # Spaces (custom icons/colors, worktree nesting), Tabs, recursive PaneTree + zoom, live CLI Agents, V2 session
└── mt-ui/                     # Pure-Rust GPUI Material Tonal Craft interface
    └── src/
        ├── lib.rs             # Window bootstrap (frameless macOS titlebar) & root Render
        ├── state.rs           # MaterialApp state, overlays, inspector state
        ├── theme.rs           # ThemeTokens -> GPUI Hsla surface tokens & font helpers
        ├── icons.rs           # Original inline SVG icon set (GPU-cached)
        ├── actions.rs         # Space/Tab/Pane/Git/Mode mutations & session save
        ├── event_poll.rs      # Non-blocking 120Hz PTY/Git/History/Config event loop
        ├── key_dispatch.rs    # Global shortcuts, PTY VT encoding, clipboard
        ├── block_input_keys.rs# Multiline Block Dock editing, history, ghost autocomplete
        ├── sidebar/           # Collapsible Spaces Tree (nested worktrees) + CLI Agents list
        ├── topbar.rs          # Draggable frameless top tab bar, `+` launcher, Files/Changes toggles
        ├── workspace_view.rs  # Framed 10px-rounded pane cards, recursive split layout, right drawer
        ├── statusbar.rs       # Slim 28px status bar (CWD, Git branch, mode toggle, theme, settings)
        ├── terminal_view/     # Custom GPU TerminalGridElement, mouse/SGR 1006, Material Blocks + Input Dock
        ├── inspector/         # Lazy Files tree + preview & Git Changes stage/unstage/diff/commit
        └── overlays/          # Fuzzy Command Palette (Cmd+K), Quick Launcher, Settings/Themes, Rename, Search
```

---

## Key Architectural Invariants

1. **Never Block the UI Thread:**
   - PTY reads & VTE parsing (`mt-pty-reader`), `notify` file watching, SQLite history writes, filesystem scans, and Git operations MUST run on background threads and communicate via non-blocking channels (`crossbeam_channel`) or lock-free snapshots.
2. **Fail-Safe Configuration:**
   - Invalid TOML edits in `~/.config/material-terminal/config.toml` MUST NOT crash or overwrite user files. Keep the last valid `AppConfig` and surface a non-intrusive diagnostic banner in the UI.
3. **Hybrid OSC 133 + Alt-Screen Robustness:**
   - Shell hooks emit `OSC 133;A` (prompt start), `OSC 133;B` (prompt end), `OSC 133;C` (command start), and `OSC 133;D;<code>` (command end) plus `OSC 7` CWD tracking for `zsh`, `bash`, and `fish`.
   - Alternate screen (`CSI ?1049h` / `?1049l`) immediately hands full pane viewport ownership to the GPU `TerminalGridElement` for interactive TUIs and CLI agents (`agy`, `nvim`, `htop`, `less`), restoring Block Mode cleanly on exit.
   - Synchronized Output (`CSI ?2026h/l`) batches generation updates to eliminate mid-frame tearing.
4. **Zero Telemetry:**
   - Never add network telemetry, analytics, or external reporting. All persistence stays under local OS config/data directories.
5. **Simplicity & 400-Line File Limit:**
   - Every Rust source file (`src/**/*.rs` and `crates/**/*.rs`) MUST stay at or below **400 lines**. Whenever a file approaches or exceeds 400 lines, decompose it into cohesive, single-responsibility submodules.
6. **UI-Agnostic Core:**
   - Core crates (`mt-core`, `mt-vt`, `mt-pty`, `mt-history`, `mt-git`, `mt-snapshot`, `mt-workspace`) MUST NOT depend on any UI framework (`gpui` / `egui`). UI adapters live strictly in `mt-ui`.

---

## Git Branching & Commit Conventions

Strict Gitflow-lite discipline is enforced across all phases:

- **`main`**: Production/release-ready branch only. Never develop directly on `main`.
- **`development`**: Active integration branch. All feature branches branch off and merge back into `development`.
- **`feat/<topic>`**, **`fix/<topic>`**, **`docs/<topic>`**: Short-lived feature branches created from `development`.
- **Commits:** Follow [Conventional Commits](https://www.conventionalcommits.org/):
  - `feat(scope): ...`
  - `fix(scope): ...`
  - `chore(scope): ...`
  - `docs(scope): ...`
  - `test(scope): ...`
- **Verification Gate Before Merging:**
  - `cargo fmt --all -- --check`
  - `cargo check --workspace --all-targets` passes cleanly.
  - `cargo test --workspace --all-targets` passes with all unit and integration tests green.
  - `cargo clippy --workspace --all-targets -- -D warnings` reports zero warnings.
