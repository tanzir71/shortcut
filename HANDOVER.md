# Shortcut: build handover for Codex

A thin line rests at the bottom of Windows. Pointing at it opens a small panel with shortcuts for the focused app. Clicking one sends it to that app. Everything is editable, and 39 apps come filled in.

- **Repo:** `tanzir71/shortcut`, public, MIT. Work in this folder.
- **Stack:** Tauri 2.12, Rust, React 18 + TypeScript + Vite for the Settings window only. Windows 10 1809+ and 11, x64.
- **Design:** PNGs in `handover/design`. Figma file `AAeHG3P7eseSJw4ZUYaWee` is the source; open it only if a PNG is unclear.
- **Behaviour:** this file wins over the PNGs. **Looks:** the PNGs win.

## 1. Decisions already made

1. Hovering only reveals. Running a shortcut always takes a click (or a number key after opening by hotkey).
2. The line and the panel never take focus. If the target window cannot be confirmed, send nothing.
3. The line and panel are native Win32 + DirectComposition. WebView2 is used only for Settings and First run, created when opened and destroyed when closed.
4. The focused app is resolved when the panel opens, not tracked in between.
5. Hover detection uses real mouse messages on our own windows. No cursor polling, no click-through toggling.
6. No network code at all: no updater, no telemetry, no font or icon downloads.
7. Mouse buttons are off by default and are the last feature built. If something has to slip, slip that.
8. Lime (`--signal`) means "it worked" and appears only on the sent check and in the app mark. The landing page also uses it once, for the mapped thumb button.

## 2. Files in this handover

| Path | Goes to |
|---|---|
| `handover/data/seed-shortcuts.json` | `src-tauri/data/seed-shortcuts.json`, embedded with `include_str!` |
| `handover/assets/tokens.css` | `src/styles/tokens.css` and `docs/assets/tokens.css` |
| `handover/assets/icon-1024.png` | `npx tauri icon handover/assets/icon-1024.png` |
| `handover/assets/mark.svg`, `mark-16.svg` | `docs/assets/`, favicon |
| `handover/assets/tray-on-*.png` | `src-tauri/icons/tray/` (named for the taskbar they sit on) |
| `handover/assets/icons/*.svg` | Lucide, ISC. Settings UI and the panel icons |
| `handover/assets/site/*` | `docs/assets/` |
| `handover/design/*.png` | Reference only |

Add `handover/` to `.gitignore` after moving the files. Commit `HANDOVER.md` and `AGENTS.md`.

## 3. Reuse from Nabbit (same author, MIT)

Fetch only what is needed. A normal clone pulls 19,500 evidence files.

```powershell
git clone --depth 1 --filter=blob:none --sparse https://github.com/tanzir71/nabbit ..\nabbit-ref
git -C ..\nabbit-ref sparse-checkout set src-tauri/src/island src-tauri/src/context src/components src/styles src/assets/fonts src/lib src/features/settings spikes/island docs/assets/fonts
```

References below are to commit `9981ac4`.

| Take | From | Change |
|---|---|---|
| D3D/D2D/DComp setup, WARP fallback, rounded clip, shadow, animations | `src-tauri/src/island/renderer.rs` | Drop bubble and alert. Anchor the clip to the bottom. Surface size = panel size, not 32 high |
| D2D text, icons, rounded rectangles | `island/compact_draw.rs` | Draw the panel in section 5 |
| Bundled Geist through DirectWrite | `spikes/island/native_fonts.rs`, `src/assets/fonts` | As is |
| Window creation and flags | `island/native.rs` 1415-1470 (`create_host`), 1576 (`host_proc`) | Remove `WS_EX_TRANSPARENT` |
| Control window, `TaskbarCreated`, display changes | `island/native.rs` 190-310, 1610-1660 | Keep foreground, move-end and minimise hooks only |
| Monitor list with work area and DPI | `island/native.rs` 1734-1831 (`real_desktop`) | As is |
| Foreground facts, full-screen rule | `island/foreground.rs`, `island/visibility.rs` (`classify`) | Use only the `Hidden` result |
| Process name from PID | `context/clipboard.rs` 190-211 (`process_name`) | Return the full path too |
| Settings window creation | `src-tauri/src/settings_window.rs` | 880 x 600, min 760 x 520 |
| Button, Kbd, Toggle, Select, Field, Badge and their CSS | `src/components`, `src/styles/components.css` | Use our tokens and sizes. No Tailwind |
| Key recorder | `src/features/settings/shortcuts.ts` (`recordedShortcut`) | Emit our key names. Allow single keys |

Pin the same versions Nabbit uses: `windows 0.62.2`, `windows-sys 0.59`, `windows-numerics 0.3.1`, `tauri 2.12`, `@tauri-apps/api ^2.12.5`, `@tauri-apps/cli ^2.12.6`, React 18.3, Vite 6. Plugins: `single-instance` and `dialog` only.

### Settled there, so do not test again

1. **A WebView hover surface is out.** Nabbit measured about 90 MB extra memory and 20 dropped frames on first open. The native one cost about 12 MB and no WebView processes.
2. `WS_EX_LAYERED` windows stay invisible until `SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)`.
3. Show with `SW_SHOWNOACTIVATE` and answer `WM_MOUSEACTIVATE` with `MA_NOACTIVATE`. Any Tao or Tauri show, focus or cursor-event call on these windows activates them.
4. Do not install an `EVENT_OBJECT_LOCATIONCHANGE` hook. It alone cost 0.3% of a core. Foreground, move-end and minimise events plus one slow timer are enough.
5. Build WebView windows off the Windows event thread (`spawn_blocking`), or creation deadlocks. Keep the 8 second "show it anyway" fallback.
6. Native check menu items toggle themselves. Set the checked state again after every click.
7. After Explorer restarts (`TaskbarCreated`), re-add the tray icon and re-assert `HWND_TOPMOST`.
8. Read the foreground window, gather facts, read it again. If it changed, discard.
9. Apply DPI once, at the Win32 boundary.
10. When a new hotkey fails to register, keep the old one working and show the problem.
11. In React, subscribe to events before asking for the first snapshot.

### Nabbit bugs not to copy

1. Its `SendInput` code sends `wScan: 0`. Windows Terminal ignores some keys sent that way. Use section 6.
2. It was never tried with real key presses. Section 9 has the one test that matters.
3. It switches startup back on at every launch, which overrides Task Manager. Use section 8.

## 4. Shape of the code

```
src-tauri/src/
  main.rs lib.rs        setup, tray, commands, hotkeys
  store.rs              seed + user file, merge, save (write temp file, then rename)
  keys.rs               parse "Ctrl+K Ctrl+S", format for display, build INPUT events
  target.rs             which app is in front
  send.rs               worker thread: checks, then SendInput
  placement.rs          pure function: monitors + settings -> rectangles
  surface/              line window, panel window, state machine, drawing
  mouse.rs              hook thread (phase 6)
  startup.rs found.rs   Run key; apps on this PC and their icons
src/                    Settings and First run (one HTML entry, two routes)
docs/                   landing page, plain HTML/CSS/JS, no build step
```

### User data

`%APPDATA%\Shortcut\shortcuts.json`. Only apps the user changed are written; everything else comes from the seed. Reset deletes the app's entry.

```json
{ "version": 1, "apps": {
  "figma": { "enabled": true, "shortcuts": [ { "label": "Add auto layout", "keys": "Shift+A" } ] },
  "krita": { "name": "Krita", "exe": ["krita.exe"], "enabled": true, "shortcuts": [] } } }
```

A shortcut has `label` and exactly one of `keys`, `text` (typed as Unicode) or `open` (file, folder or link, through `ShellExecuteW`). The first six entries show on hover. `%APPDATA%\Shortcut\settings.json` holds everything else. A broken file is renamed to `*.broken.json` and defaults load. Importing a file that has `open` entries asks once and says how many.

Key names: `Ctrl Shift Alt Win`, `A-Z`, `0-9`, `F1-F24`, `Enter Esc Tab Space Backspace Delete Insert Home End PageUp PageDown Up Down Left Right` and `, . / ; ' [ ] \ - = backtick`. `+` joins keys, a space separates steps of a chord. Show keys with spaces ("Ctrl Shift P") and chord steps with a comma.

## 5. The line and the panel

PNGs: `geometry`, `at-rest`, `panel-states`, `desktop-*`.

**Two windows**, both `WS_POPUP` with `WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`.

| | Line window | Panel window |
|---|---|---|
| Size | 112 x 16, the hit area | Panel + 24 left, right and top, 14 below |
| Position | Bottom of `rcWork`. Left and right: 12 from the edge | Same anchor. Panel bottom is 14 above the bottom of `rcWork` |
| Shown | Always, unless hidden | Only while open |

Size the panel window for the app's **full** list before showing it, and keep that size while open, so "All" needs no window resize. Test the pointer against the visible panel rectangle plus the 14 px strip below it, not the window. A click in the transparent area closes the panel.

If the taskbar auto-hides (`SHAppBarMessage(ABM_GETSTATE) & ABS_AUTOHIDE`), move both windows up 6 px so the reveal strip stays free. The Windows 11 taskbar can now sit on any edge, so always use `rcWork`.

**Drawing.** Line: 64 x 6, radius 3, `--panel-bg`, 1 px outside stroke of `--panel-fg` at 28%. Near: 80 x 8. App name look: 24 high pill with a 14 px icon and the name. Panel: 528 wide, radius 20, 1 px `--panel-track` inside stroke, padding 12 (10 at the bottom), gap 10. Tiles: 164 x 46, radius 10, gap 6, three per row, padding 7/10. Label is Geist Medium 12/16, keys are Geist Mono 11/14 in `--panel-muted`. Footer is 26 high: app tab, Windows tab, spacer, "All 12" with a chevron, pencil, gear. Ellipsis on long labels. Show at most 24 shortcuts; the rest are only in Settings.

**Icons.** Use the app's own icon from its exe (`SHGetFileInfoW`, cached by path). If there is none, draw the letter tile from the PNG. The Windows tab always uses the letter tile.

**States**

| State | Enters when | Does |
|---|---|---|
| rest | Default | Nothing runs |
| near | Pointer enters the line window | Line grows over 120 ms. Start the wait timer (`SetTimer`) |
| open | Pointer is still inside after the wait (default 120 ms) | Resolve the app, draw, grow from the line in 200 ms |
| all | "All n" is clicked | Extra rows appear **above** the first six, 160 ms. Nothing under the pointer moves. Label becomes "Fewer" |
| sent | A tile was sent | Lime keys and a check for 600 ms. Stay open if opened by hover; close if opened by hotkey or mouse button |
| hidden | Full screen on that monitor, paused, or the app is switched off | Hide both windows |

Close 280 ms after the pointer leaves, in 140 ms. Curve for everything: `cubic-bezier(.2, 0, 0, 1)`. If Windows animations are off, use a 100 ms fade. **Fallback** if the clip animation fights back: fade in over 120 ms with an 8 px rise.

Footer tabs switch between the app's set and the Windows set. Pencil opens Settings on that app. Right-clicking a tile shows a native menu: Edit, Show on hover / Move to full list, Remove.

**Panel variants:** app not in the list (notice with "Add for Krita", Windows set below), app runs as admin (notice, tiles view-only), no shortcuts left (notice with "Add shortcut"). Text is in `panel-states.png`.

**Hotkey** `Ctrl+Alt+/` through `RegisterHotKey` on the control window. It opens the panel with numbers on the tiles and registers plain `1` to `6` and `Esc` as hotkeys **only while the panel is open**. Always unregister them on close.

**Display:** follow the monitor of the focused window, or primary only. Re-place on `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, `WM_SETTINGCHANGE` and foreground change. Check full screen on those events plus one 1 second timer (F11 raises no foreground event).

## 6. Which app, and sending keys

### Resolve (on open)

1. `GetForegroundWindow`. Null, cloaked, our own process, or a taskbar class (`Shell_TrayWnd`, `Shell_SecondaryTrayWnd`): use the last real app.
2. Exe name from the PID, lower case. For `applicationframehost.exe`, use the first child window whose PID differs (retry up to 10 times, 5 ms apart).
3. `explorer.exe` matches only when the window class is in the entry's `windowClass`. `Progman` and `WorkerW` (the desktop) use the Windows set.
4. If the exe is `chrome`, `msedge`, `brave` or `firefox`: split the title on ` - `, ` – `, ` — ` and ` | `. If any part **except the first** equals an entry's `webTitle`, use that entry. This covers Figma and Canva in a tab. Never store or log titles.
5. Otherwise match `exe`. No match: the "app not in the list" variant, named from the exe's `FileDescription`.
6. Elevated check: `OpenProcessToken(TOKEN_QUERY)` + `TokenElevation`. Access denied counts as elevated. Windows gives no error when it blocks simulated keys, so this check is the only signal.

Remember the window handle and PID as the target.

### Send (worker thread)

1. If the foreground window is not the target, call `SetForegroundWindow` once and read again. Still different: stop, no check mark.
2. Wait up to 300 ms for physical Ctrl, Alt, Shift and Win to be released (`GetAsyncKeyState`). Not released: stop.
3. If the entry has `followsPointer` (Blender, Unity), those apps send keys to whatever is under the pointer. Move the pointer to where the mouse button opened the panel, or to the centre of the target's client area, then wait 30 ms.
4. One `SendInput` array per chord step, 40 ms between steps, checking the foreground each time. Press Win, Ctrl, Alt, Shift, then the key. Release in reverse.
5. Every event carries `wVk` **and** `wScan = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC)`. Add `KEYEVENTF_EXTENDEDKEY` for Insert, Delete, Home, End, PageUp, PageDown, arrows, Win, media and volume keys.
6. Letters and digits use their fixed virtual keys. Punctuation goes through `VkKeyScanExW` with the target thread's keyboard layout; use the low byte.
7. Tag our events with a private `dwExtraInfo` so our mouse hook ignores them.
8. If fewer events went in than asked, release the keys that were pressed.

`Win+L` cannot be simulated: call `LockWorkStation()`. The editor refuses `Ctrl+Alt+Delete`.

## 7. Mouse buttons (phase 6)

PNG: `settings-mouse`. Written from this description only.

- Buttons: middle, back, forward, wheel tilt left and right. Never left click, right click or normal scrolling.
- Actions: Normal, Show shortcuts here, Press keys, Volume up, Volume down, Play or pause, Do nothing.
- Per app, with "All apps" as the fallback. Same matching as section 6, refreshed on foreground change.
- When first switched on: Back = Show shortcuts here, tilt = volume, the rest Normal.
- "Show shortcuts here" opens the panel up and to the right of the pointer, flipped at screen edges and kept inside `rcWork`.

Rules:

1. `WH_MOUSE_LL` on its own thread with its own message loop. The hook only decides and posts; it never sends keys. Windows silently drops slow hooks.
2. Install it only while the feature is on and at least one button is mapped. Reinstall after resume and session unlock.
3. Swallow a button-up only if its button-down was swallowed. Keep doing so even if the app changes, the feature is paused or Settings opens in between, or the app behind may go Back.
4. Decide the action at press and stick to it until release. Clear pressed state on session lock.
5. Ignore injected events, ours included.
6. Collect tilt movement and act once per 120 units.
7. Pause hotkey `Ctrl+Alt+End` toggles all of it and shows the notice pill for 3 seconds. Same switch in the tray menu.
8. While the Mouse page is focused, buttons do nothing except highlight their row.

## 8. Settings, first run, tray, startup

PNGs: `settings-*`, `first-run`, `add-app`, `tray-menu`. The OS draws the title bar; it is not in the PNGs. Dark mode is the same layout with `data-theme="dark"`.

- **Shortcuts.** App list: Windows first, then apps found on this PC, then "Not on this PC" (collapsed, with a count). Search matches `name` and `aka`. Rows edit in place, reorder by drag, and also by Alt+Up and Alt+Down. Moving a row across the "On hover" line changes the first six. Duplicate keys inside one app show the warning but can be saved. The T icon switches the recorder to typing, because Windows catches most Win combinations before we see them.
- **Add an app.** Lists visible top-level windows whose exe is not in the list, or pick an exe.
- **General.** As drawn. Wait options: 0, 120, 250, 500 ms. "Click" mode opens on click, not hover.
- **Found on this PC.** Match seed exe names against Start menu shortcuts (`.lnk` target **and** arguments, because Slack and Discord start through `Update.exe`), the names in `%LOCALAPPDATA%\Microsoft\WindowsApps`, and running processes. Cache for the session.
- **First run.** Shown once, 560 wide. Startup is on by default and is written only when Done is pressed.
- **Tray.** Native menu, text from the PNG. Left click opens the panel. Choose the icon from `SystemUsesLightTheme`.
- **Second launch** opens Settings. `--autostart` starts with the line only.

**Startup**, about 40 lines of registry code, no plugin:

- On: set `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `Shortcut` = `"<full exe path>" --autostart` (quoted), and delete our value under `...\Explorer\StartupApproved\Run`.
- Off: delete the Run value.
- The toggle shows on only if the Run value exists **and** `StartupApproved` does not mark it off (any of its last eight bytes is not zero).
- Write only when the user flips the switch. One exception: if the stored path differs from the current exe, update the path and leave `StartupApproved` alone.

## 9. Tests: all of them

Unit tests, plain Rust, no mocks of Windows:

1. `keys`: every `keys` value in the seed file parses, and parse then format gives the same string.
2. `target`: exe match ignores case; Explorer needs its window class; `"Checkout – Figma - Google Chrome"` resolves to Figma; `"Figma - Google Search - Google Chrome"` does not.
3. `placement`: left, centre and right at 100% and 150%; second monitor with a negative origin; taskbar on top; auto-hide; panel at the pointer near each edge.
4. `mouse`: down swallowed then app change still swallows up; unmapped passes through; tilt adds up to 120.

One real send test, `shortcut.exe --selftest`: open a small window with an edit control, send `Shift+A`, `Ctrl+A` and a `text` entry through the normal worker, check the result, exit 0 or 1. Run it once after phase 2 and once on the release build.

## 10. Phases

One commit and push each. Tick the box in the same commit.

- [x] **1. Repo.** `git init -b main`, scaffold, move files, MIT `LICENSE`, short `README.md`, then `gh repo create tanzir71/shortcut --public --source . --push`. If the name is taken, use `shortcut-line` and change the links. If `gh` is not signed in, keep committing locally and say so at the end.
- [ ] **2. Line, panel, send.** Sections 5 and 6 with the seed data. Run the self test.
- [ ] **3. Settings and data.** Shortcuts and General pages, add app, import and export.
- [ ] **4. Daily use.** Tray, startup, first run, hotkey with number keys, full-screen hiding.
- [ ] **5. Landing page.** Section 11.
- [ ] **6. Mouse.** Section 7 and its page.
- [ ] **7. Ship.** Section 12.

## 11. Landing page

`docs/`, plain HTML, CSS and one small script. PNGs: `landing-desktop`, `landing-mobile`, `landing-page-line`. Content width 1120, side padding 160, then 20 on mobile; breakpoints at 1200, 900 and 600. Sizes are in `tokens.css`. Fonts: the two Latin `woff2` files from Nabbit's `docs/assets/fonts`. No third-party requests. No gradients, no italics.

- **Hero scene.** Flat `--ground-stone`. The app window is an image (`window-figma.webp`, `window-vscode.webp`, `window-excel.webp`, 900 x 520 at 2x). The panel and taskbar are real HTML. Tabs swap the image and the panel content; take the labels and keys from the seed file. Tiles respond to hover, show the check on click, and "All 12" opens upward.
- **Editor.** `settings.webp`, 880 x 600 at 2x, with `--shadow-popover`.
- **Apps table.** Copy the names and counts from the PNG. If the seed file changes, change the table and the "468 shortcuts across 39 apps" line.
- **Page line.** After the hero scene leaves the viewport, a working line sits at the bottom centre. Hover or focus opens the panel with the six page commands. Their letter keys work only while it is open. Leave it out on touch screens.
- **Meta.** Title "Shortcut", description from the hero, canonical `https://tanzir71.github.io/shortcut/`, `og.png`, favicon. Add `.nojekyll`. Keep asset paths relative.
- Download goes to `https://github.com/tanzir71/shortcut/releases/latest`. Nabbit goes to `https://tanzir71.github.io/nabbit/`. Footer name goes to `https://tanziro.com`.

Turn on Pages: `gh api -X POST repos/tanzir71/shortcut/pages -f "source[branch]=main" -f "source[path]=/docs"`. GitHub runs its own deploy for this. That is expected, and it is the only Actions run allowed.

## 12. Ship

1. `tauri.conf.json`: product name `Shortcut`, identifier `com.tanziro.shortcut`, version `1.0.0`, bundle target `nsis` with `installMode: "currentUser"`, no updater.
2. `npm run tauri build`, run the self test on the release exe, write `SHA256SUMS.txt`.
3. `gh release create v1.0.0 <setup exe> SHA256SUMS.txt --title "Shortcut 1.0.0"`. Notes: what it does, and that the unsigned installer makes Windows ask for confirmation (More info, Run anyway).
4. Check that the Pages URL and the download link both answer.
5. Finish with a short message: links, any fallback taken, and the list below for Tanzir.

### For Tanzir, five minutes

- Click one shortcut in Figma, one in Windows Terminal and one in a browser.
- Restart the PC and see the line come back. Turn Shortcut off in Task Manager, restart, and see it stay off.
- Look at where the line sits next to notifications, the volume pop-up and your editor's status bar.
- In Task Manager's Details tab, check the exe names of Photoshop, Illustrator, Resolve, OneNote, Notepad, Canva and WhatsApp if you have them. These could not be confirmed from documentation. A wrong name means that app never matches.

## 13. Not in version 1

Hold a button and scroll, tap and hold, macros, turbo, held keys, the Interception driver, search in the panel, themes for the panel, sync, signing, the Store, winget, ARM64, macOS, Linux.
