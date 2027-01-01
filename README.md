<div align="center">

<img src="assets/io.github.Ghostyshka.Snowdrift.svg" width="88" height="88" alt="Snowdrift logo" />

# Snowdrift

**A lightweight, native Rust desktop snowfall overlay with realistic crystal snowflakes, window-ledge snowdrifts, and a snowball-rolling winter cat.**

[![Release](https://img.shields.io/github/v/release/Ghostyshka/Snowdrift?style=flat-square&color=38bdf8)](https://github.com/Ghostyshka/Snowdrift/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Ghostyshka/Snowdrift/release.yml?style=flat-square&label=CI%20%26%20Release)](https://github.com/Ghostyshka/Snowdrift/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-3fb950?style=flat-square)](LICENSE)
[![Binary Size](https://img.shields.io/badge/binary-3.6%20MB-818cf8?style=flat-square)](#benchmarks)

<br />

<a href="https://github.com/Ghostyshka/Snowdrift/releases/latest/download/Snowdrift-windows-x86_64.exe">
  <img src="https://img.shields.io/badge/Download%20for%20Windows-.exe%20(portable)-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Download for Windows" />
</a>
&nbsp;
<a href="https://github.com/Ghostyshka/Snowdrift/releases/latest/download/snowdrift-linux-x86_64.tar.gz">
  <img src="https://img.shields.io/badge/Download%20for%20Linux-.tar.gz%20(x86__64)-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Download for Linux" />
</a>

<br /><br />

<img src="assets/demo.gif" width="640" alt="Snowdrift live demo" />

</div>

---

## Why Snowdrift?

Most desktop snow effects are bloated Electron apps (200+ MB RAM) or break on modern **Wayland** desktops. **Snowdrift** is written in native **Rust**:

- **Truly click-through & non-intrusive** — never steals focus or blocks mouse clicks. Switch on the fly between **Always on Top** and **Desktop Background (Behind Windows)**.
- **Real snowdrift physics** — snow piles up naturally at the bottom of your screen, on top of open windows (and the COSMIC floating dock), tapers smoothly at the edges, and sheds dynamically when you drag or close windows.
- **Snow-sweeping winter cat** — when snow reaches 50% height (or whenever you click **Summon Cat**), a cat walks across your screen rolling the snow into a growing snowball.
- **60–144+ FPS smooth** — pre-rendered 6-fold crystal sprite atlas synced to your monitor's VSync (`GTK FrameClock` on Linux).
- **Zero-friction controls** — live settings window (**English** & **Українська**), system tray menu, automatic pause in fullscreen games/videos, and optional login autostart.

---

## Benchmarks

Measured on **Pop!_OS 24.04 (COSMIC Wayland)**, **Intel Core i7-13620H** (16 threads), **Dual Monitor** (`1920×1080` + `2560×1440` running simultaneously):

<div align="center">
  <img src="assets/benchmarks.svg" width="820" alt="Snowdrift Performance Benchmarks" />
</div>

| Profile | Snowflakes (×2 monitors) | Memory (RSS) | Total System CPU | Binary Size |
| :--- | :---: | :---: | :---: | :---: |
| **Default** | 140 (280 total) | **49.6 MB** | **4.32%** | **3.6 MB** |
| **Medium** | 400 (800 total) | **52.2 MB** | **4.64%** | **3.6 MB** |
| **Blizzard** | 1000 (2000 total) | **65.8 MB** | **4.76%** | **3.6 MB** |

> Scaling snowflakes **7×** (from 140 to 1000 per monitor) adds only **+0.44% CPU** thanks to the pre-rendered crystal sprite cache.

---

## Installation

### Windows (10 / 11)

1. Download [**Snowdrift-windows-x86_64.exe**](https://github.com/Ghostyshka/Snowdrift/releases/latest/download/Snowdrift-windows-x86_64.exe).
2. Double-click to run — it starts in your system tray (or run `.\Snowdrift-windows-x86_64.exe --settings` to open settings immediately).

> **Note about Windows SmartScreen / Defender:** Because this open-source binary is not signed with a paid EV code-signing certificate, Windows may show a SmartScreen warning on first launch. Click **More info → Run anyway** (you can verify the binary's hash against `SHA256SUMS.txt` in the release, or build it directly from source via `cargo build --release`).

### Linux (Wayland COSMIC / Sway / KDE / X11)

#### Option 1: Prebuilt binary (recommended)

```bash
curl -LO https://github.com/Ghostyshka/Snowdrift/releases/latest/download/snowdrift-linux-x86_64.tar.gz
tar -xzf snowdrift-linux-x86_64.tar.gz
cd snowdrift-linux-x86_64

install -Dm755 snowdrift ~/.local/bin/snowdrift
install -Dm644 assets/io.github.Ghostyshka.Snowdrift.desktop ~/.local/share/applications/io.github.Ghostyshka.Snowdrift.desktop
install -Dm644 assets/io.github.Ghostyshka.Snowdrift.svg ~/.local/share/icons/hicolor/scalable/apps/io.github.Ghostyshka.Snowdrift.svg
```

Run from your app launcher (**Snowdrift**) or terminal:

```bash
snowdrift --settings
```

> Runtime dependencies on Debian/Ubuntu/Pop!_OS: `sudo apt install libgtk-3-0 libgtk-layer-shell0 libcairo2`

#### Option 2: Build from source

```bash
sudo apt install libgtk-3-dev libgtk-layer-shell-dev libcairo2-dev pkg-config
git clone https://github.com/Ghostyshka/Snowdrift.git
cd Snowdrift
cargo build --release
./target/release/snowdrift --settings
```

#### Option 3: Flatpak (COSMIC Store / Flathub)

```bash
flatpak-builder --user --install --force-clean build-dir packaging/flatpak/io.github.Ghostyshka.Snowdrift.yml
flatpak run io.github.Ghostyshka.Snowdrift
```

---

## Configuration

All settings update live and are saved automatically in TOML format:

- **Linux:** `~/.config/snowdrift/config.toml`
- **Windows:** `%APPDATA%\Ghostyshka\Snowdrift\config\config.toml`

## License

[MIT](LICENSE)
