<div align="center">

<!-- Guarda la imagen del banner en assets/banner.png dentro de tu repositorio -->
<img src="assets/banner.png" alt="Material Terminal Banner" width="100%" />

# Material Terminal `v0.1.0-beta`

**A native GPU-accelerated, Warp-inspired block terminal emulator written in Rust with Material Design 3 surface clarity, zero bloat, and zero telemetry.**

<p>
  <a href="https://github.com/Santiago2132/Material-Terminal/releases">
    <img src="https://img.shields.io/badge/version-v0.1.0--beta-blue?style=for-the-badge&logo=github" alt="Version" />
  </a>
  <a href="https://www.rust-lang.org/">
    <img src="https://img.shields.io/badge/Rust-2024_Edition-orange?style=for-the-badge&logo=rust" alt="Rust" />
  </a>
  <a href="https://wgpu.rs/">
    <img src="https://img.shields.io/badge/GPU-wgpu_(Metal_%7C_Vulkan_%7C_DX12)-blueviolet?style=for-the-badge" alt="wgpu" />
  </a>
  <a href="#license">
    <img src="https://img.shields.io/badge/License-MIT_%7C_Apache--2.0-green?style=for-the-badge" alt="License" />
  </a>
</p>

<p>
  <a href="#core-features">Features</a> &bull;
  <a href="#architecture">Architecture</a> &bull;
  <a href="#customization">Customization</a> &bull;
  <a href="#keyboard-shortcuts">Shortcuts</a> &bull;
  <a href="#build--run">Build & Run</a>
</p>

</div>

---

## Tech Stack

Built from the ground up for maximum frame-pacing responsiveness and minimal memory footprint:

* **Rendering & UI:** `eframe` + `egui` powered by `wgpu` (native **Metal** on macOS, **Vulkan / DX12** on Linux & Windows)
* **Terminal Emulation:** `portable-pty` + `vte` state-machine parser
* **Persistence & Search:** Bundled `rusqlite` history + `fuzzy-matcher` (`SkimMatcherV2`)
* **Configuration:** Live file-system watching via `notify`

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

```text
src/
├── main.rs                 # Native wgpu/eframe window bootstrap
├── app.rs                  # Workspace tabs, split-pane binary tree, shortcuts, event polling
├── config.rs               # AppConfig TOML schema, validation, themes, notify hot-reload
├── history/
│   └── mod.rs              # Local SQLite persistence (rusqlite bundled) & ghost autocomplete
├── pty/
│   ├── mod.rs              # Non-blocking portable-pty reader/writer/resize threads
│   └── shell_hooks.rs      # Non-invasive zsh & bash OSC 133 (A/B/C/D) + OSC 7 wrappers
├── terminal/
│   └── mod.rs              # SGR parser, Alternate Screen cell grid, VT key encoder
├── blocks/
│   └── mod.rs              # CommandBlock model, vte::Perform parser, async Git detector
└── ui/
    ├── mod.rs              # Tab bar, recursive split layout, search bar, Alt Screen renderer
    ├── block_view.rs       # Material CommandBlock cards & ANSI LayoutJob highlighting
    ├── input_editor.rs     # Anchored multiline editor, selection, history & ghost text
    ├── command_palette.rs  # Fuzzy Command Palette modal (SkimMatcherV2)
    └── theme.rs            # Material Design 3 surface tokens & system font loader


> For architectural invariants and contribution rules, check out [`VISION.md`](VISION.md) and [`AGENTS.md`](AGENTS.md).

---

## Customization

On first launch, Material Terminal automatically generates `~/.config/material-terminal/config.toml`. Any saved changes take effect immediately:

```toml
theme = "obsidian" # "obsidian" | "tokyo-night" | "teal-frost" | "catppuccin-mocha" | "dracula" | "gruvbox-dark"

[font]
family = "JetBrains Mono"
size = 13.5
line_height = 1.38

[window]
opacity = 1.0
padding_x = 18.0
padding_y = 12.0
block_spacing = 12.0
corner_radius = 14.0

[shell]
# program = "/bin/zsh"
args = []
enable_osc133_hooks = true
max_blocks = 500

[keybindings]
new_tab = "Cmd+T"
close_tab = "Cmd+W"
split_vertical = "Cmd+D"
split_horizontal = "Cmd+Shift+D"
command_palette = "Cmd+K"
search = "Cmd+F"
clear_blocks = "Cmd+L"
open_config = "Cmd+,"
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

* **Rust Toolchain:** `rustc >= 1.95` (Edition 2024)
* **macOS:** Xcode Command Line Tools (`xcode-select --install`) — uses **Metal** via `wgpu`
* **Linux:** `pkg-config`, `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libfontconfig1-dev` *(see `.github/workflows/ci.yml`)*

### Quick Start

```bash
# 1. Clone the repository
git clone [https://github.com/Santiago2132/Material-Terminal.git](https://github.com/Santiago2132/Material-Terminal.git)
cd Material-Terminal

# 2. Run test suite & strict linter
cargo test
cargo clippy --all-targets -- -D warnings

# 3. Build optimized release binary
cargo build --release

# 4. Launch Material Terminal
./target/release/material-terminal
```

---

## Contributing

Contributions, bug reports, and feature ideas are welcome. Please review [`AGENTS.md`](AGENTS.md) and [`VISION.md`](VISION.md) before opening a Pull Request to ensure alignment with the project's architectural principles.

## License

Distributed under the **MIT** or **Apache-2.0** license. See `LICENSE` for more information.
