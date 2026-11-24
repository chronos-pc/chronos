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
- Planned: the Firefox extension talks to the app through native messaging.

## How tracking works (src-tauri/src)
- `tracker.rs`: a thread ticks every second. Foreground app via `platform.rs` (Win32: foreground window → process path; Store apps resolved through ApplicationFrameHost's child window). Idle after 3 min without input, unless an app keeps the display on (video), screensaver, or lock screen (LockApp.exe). The app's own visible window is not counted. Sessions are extended in memory and saved every 5 s.
- `db.rs`: SQLite (rusqlite, bundled) at `%APPDATA%\com.tempsecran.desktop\usage.db`. Tables `apps` (path, exe, name, category, PNG icon), `sessions` (app_id, started, ended in unix seconds), `settings`. Migrations through `PRAGMA user_version`. No window titles, ever.
- `stats.rs`: periods in local time (day from midnight, week from Monday, month), rhythm buckets, top 5 apps with icons as data URLs, comparison with the same stretch of the previous period, weekly heatmap 7×24. Unit tests: `cargo test` in `src-tauri`.
- `categories.rs`: first guess by executable name (work, social, video, other). Browsers count as "other" until the extension splits them by site.
- Commands: `get_dashboard(period)`, `get_status`, `get_autostart`, `set_autostart` (refused in debug builds). The UI polls the dashboard every 15 s and the status every 3 s (`src/lib/api.ts`; example data from `mock.ts` in a plain browser).
- Start with Windows: enabled once on the first run of the installed app (`autostart_initialized` setting), launched with `--minimized` so it stays in the tray. Single-instance plugin: a second launch shows the running window.

## Debugging
- `src-tauri\target\debug\temps-ecran.exe --dump-dashboard day|week|month` prints the dashboard JSON (debug builds only).
- Read the database with Node's built-in `node:sqlite` (`DatabaseSync`, `readOnly: true`).
- The window is created `visible: false, focus: false`. With focus, the hidden window grabbed the foreground at launch and the tracker thought the app itself was in front.
- Dev and installed builds share the same database and single-instance lock: stop one before starting the other.

## Design system
- Validated "liquid glass" dark design, Apple-like: frosted glass cards over slow color halos.
- Tokens: `src/styles/tokens.css`. Shared glass, card and background styles: `src/styles/base.css`. Components use tokens, never raw colors.
- Motion: `--spring` for touch feedback (press scale, switches, sliding pills), `--ease` for data (ring, bars, counters).
- Every interaction plays a short synthesized sound: `play()` from `src/lib/sound.ts` (no audio files).
- Ring segments: round caps overlap their neighbours, so arcs are shortened by stroke + gap (see `RingCard.svelte`).
- Window has no native frame: custom title bar in `TitleBar.svelte`, drag with `data-tauri-drag-region`. Closing hides to the tray; "Quitter" in the tray menu quits.
- App icon (also the nav logo): `src/assets/app-icon.svg`, the time ring on a dark glass tile. Regenerate with `npx tauri icon src/assets/app-icon.svg`, then delete `src-tauri/icons/android` and `src-tauri/icons/ios`.

## Commands (run in this folder)
- `npm run dev`: UI only on http://localhost:1420 (window buttons hidden outside Tauri).
- `npm run tauri dev`: the desktop app. Stop any server on port 1420 first.
- `npm run check`: svelte-check (must stay at 0 errors, 0 warnings).
- `npm run tauri build`: NSIS installer in `src-tauri/target/release/bundle/nsis/`.

## Roadmap
1. Skeleton: UI from the prototype with example data, tray icon, close to tray. Done.
2. App tracking: foreground window every second, idle detection, SQLite, real data in the dashboard. Done. Next: let the user change an app's category.
3. Firefox extension: time per domain.
4. Blocking: sites (pause page), apps (closed on launch), schedules, quotas, Focus mode.
5. Installer, GitHub page, code signing (SignPath for open source), then Chrome and Edge.
