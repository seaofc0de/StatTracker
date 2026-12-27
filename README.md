# StatTracker

A minimal, 100% local-first Windows computer usage statistics tracker built with **Tauri v2 + React + TypeScript + Rust + SQLite**.

## Features

- **Application Time Tracking:** Records active foreground time and last window title per app.
- **Background Allowlist:** Only selected background-first apps (default: `Spotify`, `Discord`, `Slack`, `Microsoft Teams`, `Telegram`, `WhatsApp`) accumulate background time — forgotten open windows won't pollute your stats.
- **Keyboard Statistics:** Counts every key press globally and visualizes usage with an interactive keyboard heatmap.
- **Mouse Button Tracking:** Separately tracks left, right, middle, side buttons (`XButton1/2`), and wheel scroll ticks.
- **Network Usage:** Monitors download / upload bytes (MB/GB) and live speeds across non-loopback interfaces.
- **Idle Detection:** Separates idle time after 3 minutes of inactivity.
- **Time Ranges:** Today, 7 Days, 30 Days, and **All Time**.
- **System Tray & Autostart:** Minimizes to the system tray on close and can launch silently at Windows startup.
- **Theme & Export:** Light/dark mode, JSON export, and one-click data reset.

## Privacy

Typed text and passwords are **never** recorded. Only aggregate per-key counters and usage statistics are stored locally in `%LOCALAPPDATA%\StatTracker\stattracker.db`.

## Development & Build

```powershell
npm install
npm run tauri dev     # Run in development mode
npm run tauri build   # Build Windows executable / installer
```
