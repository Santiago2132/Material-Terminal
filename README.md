<div align="center">

<img src="icono-material-terminal.jpg" alt="Material Terminal Icon" width="160" />

# Material Terminal `v0.2.0`

**A 100% pure-Rust, GPU-accelerated developer terminal workspace with Material Tonal Craft clarity, Hybrid Command Blocks + Direct Stream Mode, Spaces & CLI Agents, Quick-Resume Disk Snapshots, and a native Files + Git Changes inspector — zero WebView, zero Electron, zero telemetry.**

<p>
  <a href="https://github.com/Santiago2132/Material-Terminal/releases/tag/v0.2.0">
    <img src="https://img.shields.io/badge/version-v0.2.0-5B8DEF?style=for-the-badge&logo=github" alt="Version v0.2.0" />
  </a>
  <a href="https://www.rust-lang.org/">
    <img src="https://img.shields.io/badge/Rust-Edition_2024-E8894A?style=for-the-badge&logo=rust" alt="Rust Edition 2024" />
  </a>
  <a href="https://crates.io/crates/gpui-ce">
    <img src="https://img.shields.io/badge/GPU-GPUI_(Metal_%7C_Vulkan_%7C_DX12)-8B6CF0?style=for-the-badge" alt="GPUI Native GPU" />
  </a>
  <a href="#license">
    <img src="https://img.shields.io/badge/License-MIT-52B36F?style=for-the-badge" alt="MIT License" />
  </a>
</p>

<p>
  <a href="#highlights">Highlights</a> &bull;
  <a href="#quick-resume-disk-snapshots">Quick-Resume</a> &bull;
  <a href="#workspace-architecture">Architecture</a> &bull;
  <a href="#settings-studio--themes">Settings &amp; Themes</a> &bull;
  <a href="#keyboard-shortcuts">Shortcuts</a> &bull;
  <a href="#configuration">Config</a> &bull;
  <a href="#build--run">Build &amp; Run</a>
</p>

</div>

---

## Tech Stack

| Pillar | What Material Terminal Delivers |
| --- | --- |
| **100% Pure-Rust GPU Engine** | Native **GPUI (`gpui-ce 0.3`)** over Metal / Vulkan / DX12 (~19 MB stripped release binary). Off-UI-thread VTE parsing (~92 MiB/s TrueColor release throughput), 16-byte packed `Cell` grid, O(1) `VecDeque` ring buffers, `CSI ?2026` Synchronized Output, and SGR 1006 mouse tracking. |
| **Hybrid Blocks + Stream (`Cmd+Shift+M`)** | **Block Mode** captures each command in an elevated Material card (`OSC 133` + `OSC 7` hooks for `zsh`, `bash`, `fish`) with TrueColor ANSI output, CWD/Git badges, Copy/Re-run/Collapse, and a floating multiline dock with `<20µs` RAM-cached SQLite + path ghost autocomplete. Interactive TUIs & CLI agents (`agy`, `nvim`, `htop`) switch automatically to the GPU `CellGrid`. |
| **Spaces, Worktrees & Live Agents** | Collapsible **Spaces Tree** (`Cmd+B`) with custom **Space Names, 16 original SVG Icons, and 10 Material Colors**, automatic Git worktree nesting, recursive split panes + zoom, and a live **Agents** list inferring `Needs Attention`, `Done`, `Working`, and `Idle` from native OS foreground processes (`tcgetpgrp` + `proc_name`/`/proc`). |
| **Quick-Resume Disk Snapshots** | Closes and restores **all Spaces, Tabs, Split trees, input drafts, Command Blocks, and Scrollback** lazily from compressed disk snapshots (`MTSN` + pure-Rust DEFLATE) with a **hard 500 MiB storage cap**, smart LRU eviction, and non-blocking bounded quit flush. |
| **Native Files & Git Changes Drawer** | Built-in right-hand **Files** browser (`.gitignore`-aware lazy tree + UTF-8 preview) and **Git Changes** panel (lock-free `--no-optional-locks` status, inline unified diff via `similar`, stage/unstage, and commit) running 100% off the UI thread. |
| **Settings Studio & Cross-Platform Chrome** | Tabbed **Settings Studio** (`Cmd+,`) with **8 curated themes** + custom `.toml` palettes, **10 free open-source monospace fonts + 6 free UI fonts** with live preview, layout presets (`Compact` / `Balanced` / `Spacious`), and native window controls across **macOS, Linux, and Windows**. |

---

## Quick-Resume Disk Snapshots

Unlike terminals that only persist a list of past commands, Material Terminal's [`mt-snapshot`](crates/mt-snapshot/src/lib.rs) engine hibernates your actual terminal workspaces to disk:

- **Lazy Rehydration (Zero RAM Bloat):** On startup, all Spaces, Tabs, and recursive Split layouts appear instantaneously, while only the **active visible Tab** loads its compressed `.mtsnap` snapshot and spawns its PTY. Inactive Tabs stay hibernated on disk (0 PTY/VT RAM) until you click them.
- **Hard 500 MiB Storage Cap + Smart Cleanup:** Every write streams through a byte-accurate `BudgetedWriter` strictly capped at **500 MiB**. Before ever hitting the limit, Material Terminal automatically removes orphan files, runs **smart LRU eviction** on oldest inactive snapshots, and trims older lines if a single pane is huge—ensuring app close and OS shutdown are **never blocked** (bounded quit flush + dirty-only background checkpoints every 30s).
- **Full Transparency:** Inspect real disk usage (`Using X.X MB of 500 MB`), trigger **Save Now**, toggle snapshots, or **Clear** directly inside **Settings → Terminal**.

---

## Settings Studio & Themes

Press `Cmd+,` (`Ctrl+,` on Linux/Windows) to open the 3-tab **Settings Studio**:

- **Themes (8 Built-In + Custom `.toml`):** *Atom Slate* (default), *Obsidian Craft*, *Tokyo Night*, *Teal Frost*, *Catppuccin Mocha*, *Dracula*, *Gruvbox Dark*, and *Porcelain Light*. Drop custom palettes into `~/.config/material-terminal/themes/<name>.toml` for instant live reload.
- **Fonts & Format (Free & Open-Source):** Live typography preview with ligature testing (`fn launch() -> Result<bool> { x != 0 && a => b }`), automatic detection of installed system fonts (`Ready` badge or `Free ↗` official download link), **10 free monospace fonts** (*JetBrains Mono, Fira Code, Cascadia Code, IBM Plex Mono, Iosevka, Geist Mono, Source Code Pro, Hack, Ubuntu Mono, DejaVu Sans Mono*), **6 free UI fonts** (*System UI, Inter, IBM Plex Sans, Geist, Plus Jakarta Sans, Noto Sans*), size (`A-`/`A+`), line height, ligatures toggle, card corners (`Sharp`/`Soft`/`Round`), and density presets (`Compact`/`Balanced`/`Spacious`).
- **Terminal:** Default pane mode (`Blocks`/`Stream`), `OSC 133/7` shell hooks, `Max Blocks`, `Scrollback Ring Buffer`, and **Quick-Resume Disk Snapshots** storage controls.

---

## Core Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Structured Command Blocks</h3>
      <ul>
        <li><b>Non-Invasive Hooks (<code>OSC 133</code> + <code>OSC 7</code>):</b> Injected cleanly at session launch for <code>zsh</code> and <code>bash</code> without modifying <code>~/.zshrc</code> or <code>~/.bashrc</code>.</li>
        <li><b>Elevated Material Cards:</b> Displays working directory, async Git branch badge, TrueColor/256-color/SGR output, execution duration pill, and live status bar (<code>Running</code>, <code>Success</code>, <code>Error</code>).</li>
        <li><b>Quick Hover Actions:</b> One-click <b>Copy Command</b>, <b>Copy Output</b>, <b>Re-run</b>, and <b>Collapse / Expand</b>.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>Anchored Multiline Editor</h3>
      <ul>
        <li><b>Rich Composition:</b> Bottom-docked editor supporting multiline input (<code>Shift+Enter</code>), mouse cursor placement, <code>Shift + Arrows</code> selection, and <code>Option/Alt + Backspace</code> word deletion.</li>
        <li><b>Ghost-Text Autocomplete:</b> Inline suggestions (<code>Tab</code> / <code>Right</code>) backed by local SQLite command history and filesystem path matching.</li>
        <li><b>Smart Stdin Forwarding:</b> Automatic forwarding while foreground processes run, with instant <code>Ctrl+C</code> interrupt and <code>Ctrl+D</code> EOF.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Workspaces, Splits & Fuzzy Palette</h3>
      <ul>
        <li><b>Recursive Split Panes:</b> Minimalist tab strip with draggable vertical (<code>Cmd+D</code>) and horizontal (<code>Cmd+Shift+D</code>) splits, each owning an independent PTY.</li>
        <li><b>Command Palette (<code>Cmd+K</code>):</b> Fuzzy-search commands, switch themes on the fly, split panes, clear blocks, or re-run SQLite history.</li>
        <li><b>Inline Block Search (<code>Cmd+F</code>):</b> Real-time match highlighting with Next/Previous navigation.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>Alt Screen & Fail-Safe Config</h3>
      <ul>
        <li><b>Seamless TUI Support (<code>CSI ?1049h/l</code>):</b> Full-pane cell grid with VT key forwarding for <code>vim</code>, <code>nano</code>, <code>htop</code>, and <code>less</code>, restoring your block timeline on exit.</li>
        <li><b>Fail-Safe Hot-Reload:</b> Invalid edits to <code>config.toml</code> never crash active sessions—the last valid state stays active with a diagnostic banner.</li>
        <li><b>6 Built-In Themes:</b> <i>Obsidian</i>, <i>Tokyo Night</i>, <i>Teal Frost</i>, <i>Catppuccin Mocha</i>, <i>Dracula</i>, and <i>Gruvbox Dark</i>.</li>
      </ul>
    </td>
  </tr>
</table>

---

## Architecture

Every core crate is strictly **UI-agnostic** (zero `gpui` dependencies) and every Rust source file across the repository stays at or below **400 lines**:

```text
Cargo.toml                     # Workspace root + material-terminal desktop binary
src/
├── main.rs                    # Native GPUI desktop binary entrypoint
└── lib.rs                     # Public workspace crate re-exports
crates/
├── mt-core/                   # TOML AppConfig, 8 built-in + custom themes, fail-safe notify hot-reload
├── mt-vt/                     # 16-byte packed Cell grid, O(1) VecDeque ring buffers, OSC 133/7/0/8, CSI ?2026, snapshot export/hydrate
├── mt-pty/                    # portable-pty, reader-thread VTE parser (120Hz coalesced), zsh/bash/fish hooks, fg process probe
├── mt-history/                # Async SQLite worker + 2,000-entry RAM prefix cache (<20µs ghost suffix) + async FS path scan
├── mt-git/                    # Zero-spawn .git/HEAD reader, lock-free status/diff (similar), .gitignore tree, 2-worker GitService
├── mt-snapshot/               # Pure-Rust DEFLATE MTSN snapshot store, 500 MiB BudgetedWriter cap, smart LRU cleanup, async worker
├── mt-workspace/              # Spaces (custom icons/colors, worktree nesting), Tabs, PaneTree + zoom, Agents, V2 session topology
└── mt-ui/                     # Pure-Rust GPUI Material Tonal Craft UI, GPU grid, Blocks, Inspector, Settings Studio, Window Controls
```

See [VISION.md](VISION.md) and [AGENTS.md](AGENTS.md) for engineering invariants and Gitflow conventions.

---

## Customization

| macOS | Linux / Windows | Action |
| --- | --- | --- |
| `Cmd+K` | `Ctrl+Shift+P` | Fuzzy Command Palette (actions, themes, agents, spaces, SQLite history) |
| `Cmd+T` | `Ctrl+Shift+T` | New Terminal Tab in Active Space |
| `Cmd+Shift+N` | `Ctrl+Shift+N` | New Project Space |
| `Cmd+W` | `Ctrl+Shift+W` | Close Active Pane / Tab |
| `Cmd+D` / `Cmd+Shift+D` | `Ctrl+Shift+D` / `Ctrl+Shift+E` | Split Pane Vertically / Horizontally |
| `Cmd+Shift+Enter` | `Ctrl+Shift+Enter` | Toggle Zoom Active Split Pane |
| `Cmd+]` / `Cmd+[` | `Ctrl+Shift+]` / `Ctrl+Shift+[` | Cycle Focus Across Split Panes |
| `Cmd+1` .. `Cmd+9` | `Ctrl+Shift+1` .. `9` | Jump to Tab in Active Space |
| `Cmd+Shift+M` | `Ctrl+Shift+M` | Toggle Active Pane Between **Blocks** and **Stream** Mode |
| `Cmd+B` | `Ctrl+Shift+B` | Collapse / Expand Left Spaces & Agents Sidebar |
| `Cmd+Shift+E` / `Cmd+Shift+G` | `Ctrl+Alt+E` / `Ctrl+Alt+G` | Toggle Right **Files** / **Git Changes** Inspector Drawer |
| `Cmd+F` | `Ctrl+Shift+F` | Find in Command Blocks |
| `Cmd+L` | `Ctrl+Shift+L` | Clear Completed Blocks |
| `Cmd+,` | `Ctrl+,` | Open **Settings Studio** |
| `Cmd+Q` | `Alt+F4` / Close | Flush Snapshots (Bounded) & Quit Cleanly |
| `Enter` / `Shift+Enter` | `Enter` / `Shift+Enter` | Run Command / Insert Newline (Block Dock) |
| `Tab` / `Right Arrow` | `Tab` / `Right Arrow` | Accept Ghost Autocomplete |

---

## Configuration

Generated automatically on first launch at `~/.config/material-terminal/config.toml` and hot-reloaded live (invalid syntax never crashes active sessions):

```toml
theme = "obsidian" # "obsidian" | "tokyo-night" | "teal-frost" | "catppuccin-mocha" | "dracula" | "gruvbox-dark"

[font]
family = "JetBrains Mono"
ui_family = ".SystemUIFont" # "Segoe UI" on Windows, "Inter" on Linux
size = 13.0
ui_size = 12.5
line_height = 1.38
ligatures = true

[window]
opacity = 1.0
padding_x = 14.0
padding_y = 12.0
block_spacing = 10.0
corner_radius = 10.0
default_pane_mode = "blocks" # "blocks" | "stream"
sidebar_visible = true
sidebar_width = 256.0

[shell]
# program = "/bin/zsh"
args = []
enable_osc133_hooks = true
max_blocks = 500
scrollback_lines = 10000

[session]
restore_snapshots = true
max_storage_mb = 500          # Hard cap: 16..=500 MiB
checkpoint_interval_secs = 30 # Incremental dirty-only checkpoints
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| <kbd>Cmd</kbd> + <kbd>K</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> | Open Fuzzy Command Palette |
| <kbd>Cmd</kbd> + <kbd>T</kbd> | Open New Tab |
| <kbd>Cmd</kbd> + <kbd>W</kbd> | Close Active Pane / Tab |
| <kbd>Cmd</kbd> + <kbd>D</kbd> | Split Pane Vertically (Side by Side) |
| <kbd>Cmd</kbd> + <kbd>Shift</kbd> + <kbd>D</kbd> | Split Pane Horizontally (Top / Bottom) |
| <kbd>Cmd</kbd> + <kbd>]</kbd> / <kbd>Cmd</kbd> + <kbd>[</kbd> | Cycle Focus Across Split Panes |
| <kbd>Cmd</kbd> + <kbd>1</kbd> .. <kbd>9</kbd> | Jump Directly to Tab |
| <kbd>Cmd</kbd> + <kbd>F</kbd> | Search Inside Command Blocks |
| <kbd>Cmd</kbd> + <kbd>L</kbd> | Clear Completed Blocks |
| <kbd>Cmd</kbd> + <kbd>,</kbd> | Open `config.toml` in Default Editor |
| <kbd>Enter</kbd> / <kbd>Shift</kbd> + <kbd>Enter</kbd> | Execute Command / Insert Newline |
| <kbd>Tab</kbd> / <kbd>Right Arrow</kbd> | Accept Ghost-Text Autocomplete |
| <kbd>Up</kbd> / <kbd>Down</kbd> | Navigate SQLite Command History |
| <kbd>Option/Alt</kbd> + <kbd>Backspace</kbd> | Delete Previous Word |
| <kbd>Ctrl</kbd> + <kbd>C</kbd> / <kbd>Ctrl</kbd> + <kbd>D</kbd> | Send Interrupt (`SIGINT`) / `EOF` |

---

## Build & Run

### Prerequisites

- **Rust toolchain:** `rustc >= 1.95` (Edition 2024)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`) — native Metal backend
- **Linux:** Vulkan + Wayland/X11 development headers (see [`.github/workflows/ci.yml`](.github/workflows/ci.yml))
- **Windows:** Visual Studio Build Tools (MSVC) — native DX12/Vulkan backend

### Quick Start

```bash
# 1. Clone the repository
git clone [https://github.com/Santiago2132/Material-Terminal.git](https://github.com/Santiago2132/Material-Terminal.git)
cd Material-Terminal

# Format, strict lint, and run all workspace unit + integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets

# 3. Build optimized release binary
cargo build --release

# 4. Launch Material Terminal
./target/release/material-terminal
```

---

## License

Licensed under the [MIT License](LICENSE). Zero telemetry, zero accounts, 100% local.
