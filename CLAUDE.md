# Temps d'écran (provisional name)

Open-source Windows app: tracks time per app and per website, and soft-blocks apps and sites.
Personal notes about the maintainer's machine live in `CLAUDE.local.md` (not versioned).

## Product decisions
- Blocking level is "facile": the user can always switch a block off. No anti-bypass, no parental lockdown.
- Websites: Firefox extension first (Chrome/Edge later), domain + time only, never full URLs or page titles.
- All data stays on the PC. UI text in French.
- Open source under MIT (copyright holder: "Les contributeurs de Temps d'écran").
- Never commit personal data: no names, emails, machine paths or private links in versioned files.

## Stack
- Tauri 2 (Rust core in `src-tauri/`) + Svelte 5 (runes) + TypeScript + Vite 8 (UI in `src/`).
- TypeScript stays on ^6: svelte-check does not support TypeScript 7 yet.
- Firefox extension in `extension/firefox/` (Manifest V2, plain JavaScript, no build step).

## How tracking works (src-tauri/src)
- `tracker.rs`: a thread ticks every second. Foreground app via `platform.rs` (Win32: foreground window → process path; Store apps resolved through ApplicationFrameHost's child window). Idle after 3 min without input, unless a video plays (display kept on, or the browser tab plays sound), screensaver, or lock screen (LockApp.exe). The app's own visible window is not counted. Sessions are extended in memory and saved every 5 s.
- Websites: when the foreground app is a browser with fresh news from the extension (`browser_tabs`, under 15 s old), the time goes to the website (`site:<domain>` in `apps`, kind `site`) instead of the browser. Browser pages and private windows count as the browser itself.
- `bridge.rs`: native messaging host. Firefox starts the same executable with the extension id as an argument; `lib.rs` detects it before starting Tauri. Messages are JSON with a 4-byte length prefix: `{domain, audible}` in, `{ok, version}` out once. The domain is cleaned (`categories::clean_domain`) and written to `browser_tabs`, cleared when Firefox disconnects. Release builds register the host at every launch: `%APPDATA%\<identifier>\firefox-bridge.json` plus `HKCU\Software\Mozilla\NativeMessagingHosts\com.tempsecran.bridge`.
- `db.rs`: SQLite (rusqlite, bundled) at `%APPDATA%\<identifier>\usage.db`. Tables `apps` (path, kind app|site, exe, name, category, PNG icon), `sessions` (app_id, started, ended in unix seconds), `browser_tabs`, `settings`. Schema version 2 (`PRAGMA user_version`); migrations run in an IMMEDIATE transaction because the app and the bridge can open the database together. No window titles or page addresses, ever.
- `stats.rs`: periods in local time (day from midnight, week from Monday, month), rhythm buckets, top 5 with icons as data URLs, comparison with the same stretch of the previous period, weekly heatmap 7×24; `usage(period)` lists every app and site. Unit tests: `cargo test` in `src-tauri`.
- `categories.rs`: first guess by executable name or by domain (subdomains included). The user changes it from the dashboard or the history page; a change recolors the whole history.
- Commands: `get_dashboard(period)`, `get_usage(period)`, `set_category(id, category)`, `get_blocking`, `get_block_candidates`, `save_block_rule(rule)`, `delete_block_rule(id)`, `set_block_rule_enabled(id, enabled)`, `snooze_block_rule(id, minutes)`, `start_focus(minutes)`, `stop_focus`, `get_status`, `get_autostart`, `set_autostart` (refused in debug builds). Event `app-blocked` when a paused program was closed. The UI polls the dashboard every 15 s and the status every 3 s (`src/lib/api.ts`; example data from `mock.ts` in a plain browser).
- Start with Windows: enabled once on the first run of the installed app (`autostart_initialized` setting), launched with `--minimized` so it stays in the tray. Single-instance plugin: a second launch shows the running window.

## How blocking works
- `block_rules` (schema v3): one rule per app or website (`app_id`), mode `always` | `schedule` (start/end minutes, `end < start` spans midnight and belongs to the evening it starts) | `quota` (minutes per day), `days` bitmask (Monday = 1 … Sunday = 64), `enabled`, `snooze_until`. Focus = setting `focus_until`.
- `blocking.rs` decides what is paused now (`evaluate` is pure and unit-tested): snooze wins, then Focus (pauses every rule's target, even disabled ones), then the rule's mode. Reasons are French sentences shown as is. Windows programs (`c:\windows\…`) and this app are protected.
- `enforcer.rs` (thread, every 2 s): paused apps get WM_CLOSE on their windows, then `TerminateProcess` after 5 s; the main window shows and the UI receives `app-blocked` (at most once a minute per rule).
- Websites: the bridge pushes `{type: "blocked", sites}` to the extension whenever the list changes (checked every 2 s, immediately after a snooze); the extension swaps paused tabs for `blocked.html` and gives the page back when the pause is lifted.
- "Facile" by design: "Débloquer 5 min" everywhere, every rule has a switch, no anti-bypass.

## Development builds
- `npm run dev:app` runs the app with `src-tauri/tauri.dev.conf.json`: identifier `com.tempsecran.desktop.dev`, so it has its own data folder and single-instance lock and runs next to the installed app.
- Direct cargo builds: set `$env:TAURI_CONFIG = Get-Content src-tauri\tauri.dev.conf.json -Raw` first. Never set it for `npm run tauri build`.
- Development builds never register the Firefox bridge: the installed app owns that registry key.

## Debugging
- `src-tauri\target\debug\temps-ecran.exe --dump-dashboard day|week|month` prints the dashboard JSON (debug builds only).
- Read the database with Node's built-in `node:sqlite` (`DatabaseSync`, `readOnly: true`).
- Test the bridge without Firefox: start the executable with `<any manifest path> temps-ecran@tempsecran` and write length-prefixed JSON on its stdin.
- The window is created `visible: false, focus: false`. With focus, the hidden window grabbed the foreground at launch and the tracker thought the app itself was in front.

## Firefox extension (extension/firefox)
- `background.js` reports `{domain, audible}` for the active tab of the focused window on every change and every 5 s. Never for private windows. Reconnects every 30 s while the app is missing.
- `popup.html`: connection status and a privacy note.
- Lint: `npx web-ext lint --source-dir extension/firefox` (must stay at 0 errors, 0 warnings).
- Try it: Firefox → `about:debugging#/runtime/this-firefox` → "Charger un module complémentaire temporaire" → `extension/firefox/manifest.json`. It disappears when Firefox restarts; a permanent install needs Mozilla's signature (`web-ext sign`, unlisted channel).

## Design system
- Validated "liquid glass" dark design, Apple-like: frosted glass cards over slow color halos.
- Tokens: `src/styles/tokens.css`. Shared glass, card and background styles: `src/styles/base.css`. Components use tokens, never raw colors.
- Motion: `--spring` for touch feedback (press scale, switches, sliding pills), `--ease` for data (ring, bars, counters). Sheets use `src/lib/transitions.ts`.
- Every interaction plays a short synthesized sound: `play()` from `src/lib/sound.ts` (no audio files).
- Ring segments: round caps overlap their neighbours, so arcs are shortened by stroke + gap (see `RingCard.svelte`).
- Window has no native frame: custom title bar in `TitleBar.svelte`, drag with `data-tauri-drag-region`. Closing hides to the tray; "Quitter" in the tray menu quits.
- App icon (also the nav logo): `src/assets/app-icon.svg`, the time ring on a dark glass tile. Regenerate with `npx tauri icon src/assets/app-icon.svg`, then delete `src-tauri/icons/android` and `src-tauri/icons/ios`. The extension reuses the 32, 64 and 128 px PNGs.
- Websites have no real icon yet: famous ones get a glyph, others their first letter (`AppIcon.svelte`).

## Commands (run in this folder)
- `npm run dev`: UI only on http://localhost:1420 (window buttons hidden outside Tauri).
- `npm run dev:app`: the desktop app, development identity. Stop any server on port 1420 first.
- `npm run check`: svelte-check (must stay at 0 errors, 0 warnings).
- `npm run tauri build`: NSIS installer in `src-tauri/target/release/bundle/nsis/`.

## Roadmap
1. Skeleton: UI from the prototype with example data, tray icon, close to tray. Done.
2. App tracking: foreground window every second, idle detection, SQLite, real data in the dashboard. Done.
3. Firefox extension: time per website, category editing, history page. Done.
4. Blocking: sites (pause page), apps (closed on launch), schedules, quotas, Focus mode. Done.
5. Installer, GitHub page, code signing (SignPath for open source), extension signing, then Chrome and Edge, then a final polish pass.
