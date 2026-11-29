# Presence Studio

A lightweight Windows desktop utility built with **Tauri v2** and **Rust** for customizing your Discord Rich Presence without Chromium bloat.

![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6?style=flat-square)
![Framework](https://img.shields.io/badge/Built%20With-Tauri%20v2%20%2B%20Rust-orange?style=flat-square)
![Installer](https://img.shields.io/badge/Installer-2.11%20MiB-23a55a?style=flat-square)

---

## Features

* **Ultra-Light Footprint:** Ships as a **2.11 MiB** NSIS installer using Windows' built-in Edge WebView2 instead of bundling Electron.
* **Destroy-to-Tray Lifecycle:** Closing the dashboard window (`X`) completely destroys the WebView2 UI process, leaving only the Rust core running in the system tray at roughly **10–15 MB RAM** and near **0% CPU**.
* **Live Discord Preview:** Compact `780 × 520` dark-mode dashboard with a real-time profile card preview before pushing updates.
* **Direct Image & GIF URLs:** Paste direct PNG, WebP, or animated GIF links for large images and small corner badges—no Developer Portal asset uploads required.
* **Timers & Clickable Buttons:** Supports **Elapsed** and **Countdown** timers plus up to **2 clickable profile buttons**.
* **Presets & Auto-Switch Rules:** Save multiple custom profiles and automatically switch your status based on active Windows foreground window titles (e.g., `YouTube`, `GTA5`, `VALORANT`).
* **Start with Windows:** Launches quietly in the system tray (`--minimized`) and restores your last Rich Presence automatically.

---

## Installation (Windows)

1. Open the [**Releases**](https://github.com/tsanjeev07/Presence-Studio/releases) page and download **`Presence Studio_0.1.0_x64-setup.exe`**.
2. Run the installer. *(Because the binary is unsigned, Windows SmartScreen may show a warning—click **More info → Run anyway**.)*
3. Launch **Presence Studio** from the Start Menu.

---

## First-Time Setup

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and click **New Application**.
2. Name the application whatever bold title you want shown at the top of your Discord profile.
3. Copy the **Application ID** from **General Information** and paste it into Presence Studio's setup prompt.
4. Enter your status lines, image URLs, and buttons, then click **Apply & Update**.

> **Note:** Discord hides Rich Presence buttons from your own view. Ask a friend or check from another account to see and click your profile buttons.

---

## System Tray Controls

* **Left-Click Tray Icon:** Reopens the dashboard window.
* **Right-Click Tray Icon:** Open Dashboard, Pause / Resume RPC, or Quit Completely.
* **Config Location:** Saved presets, Application ID, and Auto-Switch rules are stored locally at:
  ```text
  %APPDATA%\com.presencestudio.app\config.json
  ```

---

## Build From Source

### Prerequisites
* [Node.js](https://nodejs.org/) (v18+)
* [Rust (`rustup`)](https://rustup.rs/)
* [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (Desktop development with C++)

### Commands
```powershell
git clone [https://github.com/tsanjeev07/Presence-Studio.git](https://github.com/tsanjeev07/Presence-Studio.git)
cd Presence-Studio
npm install

# Run in development mode
npm run tauri dev

# Build release installers (.exe and .msi)
npm run tauri build
```

Compiled installers are output to `src-tauri/target/release/bundle/`.

---

## Project Structure

```text
Presence-Studio/
├── src/                    # Vanilla HTML/CSS/JS dashboard UI
│   ├── index.html
│   ├── styles.css
│   └── main.js
└── src-tauri/              # Rust backend & Tauri v2 configuration
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/
    └── src/
        ├── lib.rs          # Tauri commands, tray menu & Destroy-to-Tray lifecycle
        ├── rpc.rs          # Local Discord IPC client & payload builder
        ├── storage.rs      # Config persistence & preset models
        └── watcher.rs      # Foreground window watcher for Auto-Switch rules
```
