# Snowdrift

Cross-platform desktop snowfall overlay written in **Rust** with realistic crystal snowflakes, snowdrift accumulation physics, window-ledge snow, an animated snowball-rolling cat, live settings UI (English / Українська), and system tray integration.

## Features

- **Click-Through Multi-Monitor Overlay**
  - **Linux Wayland (COSMIC, Sway, KDE, Hyprland):** Native `wlr-layer-shell` (`gtk-layer-shell`) transparent surface synced to each monitor's VSync (`GTK FrameClock`), switchable between **Always on Top** and **Desktop Background (Behind Windows)**.
  - **Linux X11:** ARGB visual click-through overlay across all connected monitors.
  - **Windows:** Per-pixel alpha `UpdateLayeredWindow` (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW`) across the virtual screen.
- **Realistic Snowflakes & Smooth Performance**
  - Six-fold crystalline snowflakes (dendrites, star plates, fern stars) with gentle rotation, plus a classic soft-dots mode.
  - Pre-rendered sprite atlas cache for smooth 60–144+ FPS even with 1000+ snowflakes.
- **Snowdrift Accumulation & Window Ledges**
  - Natural 1D heightmap snowdrifts with angle-of-repose slope relaxation and edge-avalanche shedding.
  - Accumulates on top ledges of open windows (and floating docks/panels on COSMIC Wayland) on **COSMIC Wayland**, **Linux X11**, and **Windows (DWM)**, shedding snow dynamically when windows move, resize, or close.
- **Snow-Sweeping Cat**
  - When bottom snowdrifts reach 50% of the configured max height (or on demand via **Summon Cat**), a winter cat walks across the screen rolling all accumulated snow into a growing snowball.
- **Live Settings, Bilingual UI & System Tray**
  - Instant live-reload settings window in **English** and **Ukrainian (Українська)** saved automatically to TOML.
  - Native D-Bus `StatusNotifierItem` tray on Linux (COSMIC / KDE / GNOME AppIndicator) and Win32 tray icon on Windows.
  - Automatic pause on fullscreen apps/games and optional launch at login.

## Installation

### Download Prebuilt Releases (Recommended)

Download the latest release from the [GitHub Releases](https://github.com/Ghostyshka/Snowdrift/releases) page:

- **Windows:** Download `Snowdrift-windows-x86_64.exe` and run it directly (no installer required).
- **Linux (`x86_64`):** Download `snowdrift-linux-x86_64.tar.gz`, extract it, and install locally:

```bash
tar -xzf snowdrift-linux-x86_64.tar.gz
cd snowdrift-linux-x86_64

install -Dm755 snowdrift ~/.local/bin/snowdrift
install -Dm644 assets/io.github.Ghostyshka.Snowdrift.desktop ~/.local/share/applications/io.github.Ghostyshka.Snowdrift.desktop
install -Dm644 assets/io.github.Ghostyshka.Snowdrift.svg ~/.local/share/icons/hicolor/scalable/apps/io.github.Ghostyshka.Snowdrift.svg
```

> Make sure `~/.local/bin` is in your `PATH`, and `libgtk-3-0`, `libgtk-layer-shell0`, and `libcairo2` are installed on your system.

### Build from Source

#### Linux (Pop!_OS 24.04 COSMIC / Ubuntu / Debian)

```bash
sudo apt update
sudo apt install libgtk-3-dev libgtk-layer-shell-dev libcairo2-dev pkg-config

git clone https://github.com/Ghostyshka/Snowdrift.git
cd Snowdrift
cargo build --release
```

Run directly:

```bash
./target/release/snowdrift            # starts in background with system tray icon
./target/release/snowdrift --settings # opens the settings window on launch
```

#### Windows

Requires the [Rust toolchain](https://rustup.rs/) (MSVC):

```powershell
git clone https://github.com/Ghostyshka/Snowdrift.git
cd Snowdrift
cargo build --release
.\target\release\snowdrift.exe --settings
```

#### Flatpak (COSMIC Store / Flathub)

```bash
flatpak-builder --user --install --force-clean build-dir packaging/flatpak/io.github.Ghostyshka.Snowdrift.yml
flatpak run io.github.Ghostyshka.Snowdrift
```

## Configuration

Settings are saved automatically in TOML format:

- **Linux:** `~/.config/snowdrift/config.toml`
- **Windows:** `%APPDATA%\Ghostyshka\Snowdrift\config\config.toml`

## Publishing a Release

GitHub Actions (`.github/workflows/release.yml`) automatically lints, tests, builds Linux (`tar.gz`) and Windows (`.exe`) artifacts, and publishes a GitHub Release when a version tag is pushed:

```bash
git tag v0.1.0
git push origin main --tags
```

## License

[MIT](LICENSE)
