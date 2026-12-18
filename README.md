# Shortcut

Hover over the line at the bottom of your screen to see shortcuts for the app in front. Click a tile to run it. Shortcut includes 468 shortcuts across 39 apps and Windows and keeps your edits on your PC.

[Download for Windows x64](https://github.com/tanzir71/shortcut/releases/latest) · [Website](https://tanzir71.github.io/shortcut/)

## Getting started

Install on Windows 10 (1809+) or 11 with the WebView2 Runtime. The installer is unsigned. Windows may ask for confirmation under **More info** → **Run anyway**.

- Press `Ctrl+Alt+/` to open the panel, then `1`–`6` to run a shortcut or `Esc` to close.
- Open **Settings** from the tray to edit the first six shortcuts or add an app. Changes live in `%APPDATA%\Shortcut\shortcuts.json`.
- Mouse buttons are optional and off by default. Once enabled, Back opens the panel at the pointer. `Ctrl+Alt+End` toggles mouse controls.
- Windows blocks simulated keys in administrator apps. The panel shows the keys to press yourself.

## Development

On Windows 10 1809 or later with WebView2, Node.js, Rust MSVC and the Visual Studio C++ build tools installed, run `npm ci` followed by `npm run tauri dev`. Build the per-user installer with `npm run tauri build`.

MIT. Includes code adapted from [Nabbit](https://github.com/tanzir71/nabbit), Geist (OFL) and Lucide icons (ISC).
