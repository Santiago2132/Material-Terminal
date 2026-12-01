# Material Terminal (`v0.2.0`)

A **100% pure-Rust**, GPU-accelerated developer terminal workspace combining **Material Tonal Craft** visual clarity, **Hybrid Command Blocks + Direct Stream Mode**, **Spaces & CLI Agents**, and a native **Files + Git Changes** inspector — zero WebView, zero Electron, zero telemetry.

Powered by a modular 7-crate Rust workspace (`mt-core`, `mt-vt`, `mt-pty`, `mt-history`, `mt-git`, `mt-workspace`, `mt-ui`) rendered directly on Metal/Vulkan via `gpui-ce 0.3`.

---

## Highlights

- **100% Pure Rust GPU Performance:**
  - **Off-UI-Thread VTE Parsing:** Each PTY reader thread parses escape sequences directly into `Arc<Mutex<TerminalEngine>>` with 120 Hz wake coalescing (no raw byte channel copies on the UI thread).
  - **16-Byte Packed `Cell` + O(1) Ring Buffers:** `VecDeque` scrollback & block line ring buffers, `CSI ?2026h/l` Synchronized Output (zero mid-frame tearing), SGR 1006 mouse tracking, `DECSCUSR` cursor styles, and CoreText/DirectWrite line shaping with coalesced GPU background quads.
  - **Zero-Lag Autocomplete:** Async background SQLite worker + 2,000-entry RAM prefix cache (`<20µs` instant history ghost suffix) + async filesystem path completion.
- **Hybrid Block Mode & Direct Stream Mode (`Cmd+Shift+M`):**
  - **Material Command Blocks (`OSC 133` + `OSC 7`):** Non-invasive `zsh`, `bash`, and `fish` hooks capture each command inside an elevated Material card with CWD, Git branch pill, ANSI TrueColor output, duration, status accent bar, and hover actions (**Copy Command**, **Copy Output**, **Re-run**, **Collapse/Expand**).
  - **Floating Multiline Input Dock:** Supports multiline editing (`Shift+Enter`), word deletion (`Option+Backspace`), history navigation (`Up`/`Down`), inline ghost autocomplete (`Tab`/`Right`), and live stdin forwarding while commands run.
  - **Seamless Alt-Screen & Stream Mode:** Interactive TUIs & CLI agents (`agy`, `claude`, `codex`, `nvim`, `htop`, `less`) automatically take full GPU `CellGrid` ownership on `CSI ?1049h` and restore Block Mode on exit.
- **Spaces, Worktrees & Live CLI Agents Sidebar (`Cmd+B`):**
  - Collapsible **Spaces Tree** (268px ↔ compact icon rail) with deterministic 6-color avatars, automatic linked Git worktree nesting, silent Git branch/status tail, and quick tab/pane switching.
  - **Live Agents Panel:** Native OS foreground process inspection (`tcgetpgrp` + `proc_name`/`/proc`) classifies shells, CLI AI agents, editors, and TUIs and infers `Needs Attention`, `Done`, `Working`, and `Idle` states with elapsed timers.
  - **Quick Launcher (`+`):** Auto-discovers installed CLI agents on `$PATH` with `1–9` instant keyboard shortcuts.
- **Native Files & Git Changes Drawer (`Cmd+Shift+E` / `Cmd+Shift+G`):**
  - **Files Browser:** `.gitignore`-aware lazy directory tree (`ignore`) with bounded UTF-8 file preview.
  - **Git Changes:** Lock-free (`--no-optional-locks`) modified/staged/untracked list, inline unified diff (`similar`), one-click stage/unstage, and built-in commit composer.
- **Material Tonal Craft Themes & Fail-Safe Hot Reload:**
  - 8 curated built-in palettes: **Atom Slate** (default), **Obsidian Craft**, **Tokyo Night**, **Teal Frost**, **Catppuccin Mocha**, **Dracula**, **Gruvbox Dark**, and **Porcelain Light** — plus custom `~/.config/material-terminal/themes/*.toml` themes.
  - Real-time `notify` watching on `~/.config/material-terminal/config.toml` with atomic fallback on syntax errors.

---

## Workspace Architecture

```text
src/
├── main.rs                    # Native GPUI desktop binary entrypoint
└── lib.rs                     # Workspace crate re-exports
crates/
├── mt-core/                   # AppConfig schema, 8 curated + custom TOML themes, notify hot-reload
├── mt-vt/                     # 16-byte Cell grid, O(1) ring buffers, OSC 133/7/0/8, CSI ?2026, SGR 1006
├── mt-pty/                    # portable-pty, reader-thread VTE parser, zsh/bash/fish hooks, fg process probe
├── mt-history/                # Async SQLite store + RAM prefix cache + background path autocomplete
├── mt-git/                    # Fast .git/HEAD reader, lock-free status/diff, .gitignore tree, GitService
├── mt-workspace/              # Spaces, Tabs, recursive PaneTree + zoom, Agent activity, JSON session save/restore
└── mt-ui/                     # Pure-Rust GPUI Material Tonal Craft shell, GPU grid, Blocks, Inspector, Overlays
```

See [VISION.md](VISION.md) and [AGENTS.md](AGENTS.md) for engineering invariants (including the strict ≤ 400-line file limit and UI-agnostic core guarantees).

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Cmd+K` / `Ctrl+Shift+P` | Fuzzy Command Palette (actions, themes, agents, spaces, SQLite history) |
| `Cmd+T` | New Terminal Tab in Active Space |
| `Cmd+Shift+N` | New Project Space |
| `Cmd+W` | Close Active Pane / Tab |
| `Cmd+D` / `Cmd+Shift+D` | Split Pane Vertically / Horizontally |
| `Cmd+Shift+Enter` | Toggle Zoom Active Split Pane |
| `Cmd+]` / `Cmd+[` | Cycle Focus Across Split Panes |
| `Cmd+1` .. `Cmd+9` | Switch Tab in Active Space |
| `Cmd+Shift+M` | Toggle Active Pane Between **Blocks** and **Stream** Mode |
| `Cmd+B` | Collapse / Expand Left Spaces & Agents Sidebar |
| `Cmd+Shift+E` | Toggle Right **Files** Inspector Drawer |
| `Cmd+Shift+G` | Toggle Right **Git Changes** Inspector Drawer |
| `Cmd+F` | Find in Command Blocks |
| `Cmd+L` | Clear Completed Blocks |
| `Cmd+,` | Open Settings & Theme Picker Modal |
| `Enter` / `Shift+Enter` | Run Command / Insert Newline (Block Dock) |
| `Tab` / `Right Arrow` | Accept Ghost Autocomplete |
| `Up` / `Down` | Navigate Command History |
| `Option + Backspace` | Delete Previous Word |
| `Ctrl+C` / `Ctrl+D` | Interrupt / EOF Running Process |

---

## Configuration (`~/.config/material-terminal/config.toml`)

Generated automatically on first launch and hot-reloaded on save:

```toml
theme = "atom-slate" # "atom-slate" | "obsidian" | "tokyo-night" | "teal-frost" | "catppuccin-mocha" | "dracula" | "gruvbox-dark" | "porcelain-light"

[font]
family = "JetBrains Mono"
ui_family = "Inter"
size = 13.5
line_height = 1.42

[window]
opacity = 1.0
padding_x = 12.0
padding_y = 10.0
block_spacing = 10.0
corner_radius = 10.0
default_pane_mode = "blocks" # "blocks" | "stream"
sidebar_width = 268.0
inspector_width = 368.0

[shell]
# program = "/bin/zsh"
args = []
enable_osc133_hooks = true
max_blocks = 500
scrollback_lines = 10000
```

---

## Build & Run

### Prerequisites

- **Rust toolchain** (`rustc >= 1.95`, Edition 2024)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`) — native Metal GPU backend
- **Linux:** Vulkan + Wayland/X11 dev headers (see `.github/workflows/ci.yml`)

### Commands

```bash
# Clone repository
git clone https://github.com/Santiago2132/Material-Terminal.git
cd Material-Terminal

# Format, lint, and run full workspace unit + integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets

# Build optimized release binary
cargo build --release

# Launch Material Terminal
./target/release/material-terminal
```
