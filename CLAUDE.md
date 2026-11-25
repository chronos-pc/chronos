# Chronos

Open-source Windows app: tracks time per app and per website, soft-blocks apps and sites, and keeps a to-do list.
Personal notes about the maintainer's machine live in `CLAUDE.local.md` (not versioned).

## Product decisions
- Name: Chronos (since 0.4; first called "Temps d'écran"). The internal identifiers keep the first name so existing data and the Firefox link survive: app identifier `com.tempsecran.desktop` (data folder), native host `com.tempsecran.bridge`, extension id `temps-ecran@tempsecran`. Renaming them later needs a data migration (and a new extension id before Mozilla signing).
- Blocking level is "facile": the user can always switch a block off. No anti-bypass, no parental lockdown.
- Websites: Firefox extension first (Chrome/Edge later), domain + time only, never full URLs or page titles.
- All data stays on the PC. UI text in French.
- Open source under MIT (copyright holder: "Les contributeurs de Chronos").
- Never commit personal data: no names, emails, machine paths or private links in versioned files.

## Stack
- Tauri 2 (Rust core in `src-tauri/`) + Svelte 5 (runes) + TypeScript + Vite 8 (UI in `src/`).
- TypeScript stays on ^6: svelte-check does not support TypeScript 7 yet.
- Firefox extension in `extension/firefox/` (Manifest V2, plain JavaScript, no build step).

## How tracking works (src-tauri/src)
- `tracker.rs`: a thread ticks every second. Foreground app via `platform.rs` (Win32: foreground window → process path; Store apps resolved through ApplicationFrameHost's child window). Idle after 3 min without input, unless a video plays (display kept on, or the browser tab plays sound), screensaver, or lock screen (LockApp.exe). The app's own visible window is not counted. Sessions are extended in memory and saved every 5 s.
- Websites: when the foreground app is a browser with fresh news from the extension (`browser_tabs`, under 15 s old), the time goes to the website (`site:<domain>` in `apps`, kind `site`) instead of the browser. Browser pages and private windows count as the browser itself.
- `bridge.rs`: native messaging host. Firefox starts the same executable with the extension id as an argument; `lib.rs` detects it before starting Tauri. Messages are JSON with a 4-byte length prefix: `{domain, audible}` in, `{ok, version}` out once. The domain is cleaned (`categories::clean_domain`) and written to `browser_tabs`, cleared when Firefox disconnects. Release builds register the host at every launch: `%APPDATA%\<identifier>\firefox-bridge.json` plus `HKCU\Software\Mozilla\NativeMessagingHosts\com.tempsecran.bridge`.
- `identity.rs`: an app's identity (`apps.path`) is its lowercase path with update folders replaced by `*` (`app-1.0.9213`, `131.0.6778.86`), so history and rules survive updates. A Microsoft Store app is its whole package (`…\windowsapps\spotifyab.spotifymusic_*`). `same_app` also matches the other programs of the same installation folder (a launcher and its program, LibreOffice's modules), only below Program Files or AppData and never in folders many apps share.
- `db.rs`: SQLite (rusqlite, bundled) at `%APPDATA%\<identifier>\usage.db`. Tables `apps` (path = identity, kind app|site, exe, name, category, PNG icon), `sessions` (app_id, started, ended in unix seconds), `browser_tabs`, `settings`, `block_rules`, `tasks`. Schema version 5 (`PRAGMA user_version`; v4 recomputed the identities and merged the duplicates an update had created, v5 added `tasks`); migrations run in an IMMEDIATE transaction because the app and the bridge can open the database together. No window titles or page addresses, ever.
- `stats.rs`: periods in local time (day from midnight, week from Monday, month), rhythm buckets, top 5 with icons as data URLs, comparison with the same stretch of the previous period, weekly heatmap 7×24; `usage(period)` lists every app and site. Unit tests: `cargo test` in `src-tauri`.
- `categories.rs`: first guess by executable name or by domain (subdomains included). The user changes it from the dashboard or the history page; a change recolors the whole history.
- Commands: `get_dashboard(period)`, `get_usage(period)`, `set_category(id, category)`, `get_blocking`, `get_block_candidates`, `save_block_rule(rule)`, `delete_block_rule(id)`, `set_block_rule_enabled(id, enabled)`, `snooze_block_rule(id, minutes)`, `start_focus(minutes)`, `stop_focus`, `get_tasks`, `add_task(title)`, `set_task_done(id, done)`, `rename_task(id, title)`, `delete_task(id)`, `clear_done_tasks`, `get_status`, `get_autostart`, `set_autostart` (refused in debug builds). Event `app-blocked` when a paused program was closed. The UI polls the dashboard every 15 s and the status every 3 s (`src/lib/api.ts`; example data from `mock.ts` in a plain browser).
- `tasks.rs`: the "Tâches" page. A task has a title (spaces tidied, 200 characters at most), `created`, and `done` (unix seconds, NULL while to do). Listed to do first (oldest first), then done (latest first).
- Start with Windows: enabled once on the first run of the installed app (`autostart_initialized_chronos` setting: Windows names the entry after the app, so the name Chronos needed a new one; the old "Temps Ecran" entry is removed at launch), launched with `--minimized` so it stays in the tray. Single-instance plugin: a second launch shows the running window.

## How blocking works
- `block_rules` (schema v3): one rule per app or website (`app_id`), mode `always` | `schedule` (start/end minutes, `end < start` spans midnight and belongs to the evening it starts) | `quota` (minutes per day), `days` bitmask (Monday = 1 … Sunday = 64), `enabled`, `snooze_until`. Focus = setting `focus_until`.
- `blocking.rs` decides what is paused now (`evaluate` is pure and unit-tested): snooze wins, then Focus (pauses every rule's target, even disabled ones), then the rule's mode. Reasons are French sentences shown as is. Windows programs (`c:\windows\…`) and this app are protected.
- `enforcer.rs` (thread, every 2 s): every running process whose identity is `same_app` as a paused app gets WM_CLOSE on its windows, then `TerminateProcess` after 5 s; the main window shows and the UI receives `app-blocked` (at most once a minute per rule). A quota counts the time of the whole app (`same_app`), launcher and helpers included.
- `installed.rs`: the "Ajouter" sheet also offers programs never opened, read from the Start menu's AppsFolder (shell COM on its own STA thread: link target, Squirrel `Update.exe --processStart`, Store package manifest; icons from `IShellItemImageFactory`). Built in the background at launch, cached 10 min. Programs already seen (or the same app) are not listed twice; choosing one registers it in `apps` (`save_block_rule` with `appKey`).
- Websites: the bridge pushes `{type: "blocked", sites}` to the extension whenever the list changes (checked every 2 s, immediately after a snooze); the extension swaps paused tabs for `blocked.html` and gives the page back when the pause is lifted.
- "Facile" by design: "Débloquer 5 min" everywhere, every rule has a switch, no anti-bypass.

## Development builds
- `npm run dev:app` runs the app with `src-tauri/tauri.dev.conf.json`: identifier `com.tempsecran.desktop.dev`, so it has its own data folder and single-instance lock and runs next to the installed app.
- Direct cargo builds: set `$env:TAURI_CONFIG = Get-Content src-tauri\tauri.dev.conf.json -Raw` first. Never set it for `npm run tauri build`.
- Development builds never register the Firefox bridge: the installed app owns that registry key.

## Debugging
- `src-tauri\target\debug\chronos.exe --dump-dashboard day|week|month` prints the dashboard JSON (debug builds only).
- `--list-installed` prints the programs the "Ajouter" sheet offers (name, icon size, identity); `--probe-app <exe>…` times reading an executable's name and icon. Debug builds only.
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
- Color styles (Réglages → Apparence): Aurore (default), Noir & blanc, Océan, Crépuscule, Forêt. Each is a block of `src/styles/themes.css` applied with `data-theme` on `<html>` (list in `src/lib/theme.ts`, choice in localStorage, applied in `main.ts` before the first paint, cross-faded with a view transition). The settings previews use the same attribute on themselves, so every style defines every variable of that file. Noir & blanc's switches have a dark knob (`--knob-on`).
- Motion: `--spring` for touch feedback (press scale, switches, sliding pills), `--ease` for data (ring, bars, counters). Sheets use `src/lib/transitions.ts`.
- Every interaction plays a short synthesized sound: `play()` from `src/lib/sound.ts` (no audio files). Muted and low on purpose (the user found high sine beeps sharp and "AI-like"): knocks on wood and marimba-like notes around 250–500 Hz, through a 2.2 kHz low-pass. Volume 0–100 in Réglages (default 70, gain = volume²; the header button mutes and restores). Peaks stay below -3 dBFS at 100, so no limiter (Chromium's compressor dulled the attack of short sounds). Check a sound's level and pitch without speakers: `render(name)` in the dev console.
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
4b. Name Chronos, tasks page, color styles, warmer sounds with a volume slider. Done (0.4).
5. Installer, GitHub page, code signing (SignPath for open source), extension signing, then Chrome and Edge, then a final polish pass.
