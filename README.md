<div align="center">

<br/>

<img src="Logo.png" alt="Platocord icon" width="180" />

# Platocord

### Lightweight Rust + Tauri 2 YouTube Music Desktop Client for Windows 11

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg?style=for-the-badge)](LICENSE)
[![Platform: Windows 11](https://img.shields.io/badge/Platform-Windows%2011%20x64-0078D4?style=for-the-badge)](https://github.com/aplatogg/Platocord/releases)

</div>

---

**Platocord** is a lightweight, native-feeling YouTube Music desktop player for Windows 11 built with **Rust + Tauri 2 + system WebView2** — delivering an Apple Music-inspired interface without Electron's 400 MB footprint.

### Highlights
- **Ultra-lightweight (~27 MB installer / ~5–10 MB host process RAM in tray, ~143 MB total including WebView2):** Uses Windows 11's built-in WebView2 and trims both WebView2 caches and the Windows working set automatically when minimized or hidden to the tray (`~0.2%` CPU while playing minimized).
- **Native Discord Rich Presence (`\\.\pipe\discord-ipc-0..9`):** Zero Discord login, zero user tokens, zero extra crates — connects directly to Discord Desktop with album art and live progress timestamps, toggleable from the System Tray.
- **Windows 11 SMTC & Dynamic Title Bar:** Native media keys, Quick Settings media card, live seek (`PlaybackPositionChangeRequested`), synced timeline properties, and live Acrylic dark/light title bar syncing.
- **System Tray & Desktop Controls:** Notification-area icon with live track label, Play/Pause, Next, Previous, **Close to Tray**, **Pin on Top**, **Start with Windows** (`--minimized`), Show/Hide, and Quit.
- **Focused Windows Desktop Repo:** Contains only `web/`, `shared/`, and `windows/` (Android/TV/WearOS modules removed for a lean, fast-cloning repository).
- **Full Streaming & Lyrics Experience:** YouTube Music playback, synced word/line lyrics from multiple providers (LRCLIB, BetterLyrics, Musixmatch, LyricsPlus, KuGou, YouTube, Genius fallback), animated artwork, local music folder playback, Google & Spotify sign-in sheets, and Windows 11 Acrylic title bar.
- **Automated Cloud Releases:** GitHub Actions (`.github/workflows/windows.yml`) builds and attaches `Platocord-<tag>-windows-setup.exe` automatically on every GitHub release.

---

### Building Locally (Windows 11)

Requirements: **Node 22+**, **Rust (stable, MSVC)**, and **Visual Studio Build Tools (C++ workload)**.

```powershell
# Optional: cap parallel Cargo jobs to keep CPU temperatures low
$env:CARGO_BUILD_JOBS = "4"

# Build the NSIS installer (windows/src-tauri/target/release/bundle/nsis/)
node windows/scripts/build.mjs

# Run Rust unit & upstream contract tests
cargo test --manifest-path windows/src-tauri/Cargo.toml
```

---

### Credits & License

Platocord is free software licensed under the **GNU General Public License v3.0 (GPL-3.0)** — see [LICENSE](LICENSE).

- Built upon the open-source **[BitChord](https://github.com/kushagrasinghx/BitChord)** web player & extension by **Kushagra Singh** and contributors.
- Windows Tauri 2 / WebView2 shell architecture derived from **[ciaranwhiteside](https://github.com/ciaranwhiteside/BitChord)**'s Windows port (`#1895`).
- Native Windows enhancements (Discord IPC Rich Presence, SMTC Timeline mirroring, System Tray + background memory trim, Platocord branding & release automation) maintained in this repository.
