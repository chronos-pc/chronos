# Chronos

Open-source Windows app: tracks time per app and per website, soft-blocks apps and sites, keeps a to-do list with Focus sessions, coaches with gentle notifications (daily goal, pause reminders, weekly summary), and syncs between PCs through an end-to-end encrypted account.
Personal notes about the maintainer's machine live in `CLAUDE.local.md` (not versioned).

## Product decisions
- Name: Chronos (since 0.4; first called "Temps d'écran"). The internal identifiers keep the first name so existing data and the Firefox link survive: app identifier `com.tempsecran.desktop` (data folder), native host `com.tempsecran.bridge`, extension id `temps-ecran@tempsecran`. Renaming them later needs a data migration (and a new extension id before Mozilla signing).
- Blocking level is "facile": the user can always switch a block off. No anti-bypass, no parental lockdown.
- Websites: one extension for Firefox, Chrome, Edge and Brave; domain + time only, never full URLs or page titles.
- Data stays on the PC. Two exceptions, both optional: a website's logo, fetched once from that website itself (no cookies, no third-party service, switch in Réglages), and, with an account, records encrypted on the PC before they reach the sync server (the server never sees a password, an email address or any content).
- Interface in French or English (Réglages → Langue; first launch follows Windows). French is the source text.
- Activities: four built in (work, social, video, other) plus the user's own (name + color). Each says whether it counts toward the daily goal; work does not, at first.
- Open source under MIT (copyright holder: "Les contributeurs de Chronos").
- Never commit personal data: no names, emails, machine paths or private links in versioned files.

## Stack
- Tauri 2 (Rust core in `src-tauri/`) + Svelte 5 (runes) + TypeScript + Vite 8 (UI in `src/`).
- TypeScript stays on ^6: svelte-check does not support TypeScript 7 yet.
- Browser extension in `extension/firefox/` (Manifest V2) and `extension/chromium/` (Manifest V3, Chrome, Edge, Brave): plain JavaScript, same files, only the manifests differ. Edit the Firefox copy, then `npm run ext:sync`.
- Sync server in `server/` (Node.js 22.5+, no dependencies, see its README).

## How tracking works (src-tauri/src)
- `tracker.rs`: a thread ticks every second. Foreground app via `platform.rs` (Win32: foreground window → process path; Store apps resolved through ApplicationFrameHost's child window). Idle after 3 min without input, unless a video plays (display kept on, or the browser tab plays sound), screensaver, or lock screen (LockApp.exe). The app's own visible window is not counted. Sessions are extended in memory and saved every 5 s.
- Websites: when the foreground app is a browser with fresh news from the extension (`browser_tabs`, under 15 s old), the time goes to the website (`site:<domain>` in `apps`, kind `site`) instead of the browser. Browser pages and private windows count as the browser itself.
- `bridge.rs`: native messaging host. Firefox starts the same executable with the extension id as an argument, Chromium browsers with `chrome-extension://<id>/` (through cmd.exe); `lib.rs` detects it before starting Tauri. The browser is told by the arguments (Firefox) or by the parent processes (`chrome`, `edge`, `brave`; `categories::browser_of`). Messages are JSON with a 4-byte length prefix: `{domain, audible}` in, `{ok, version}` out once. The domain is cleaned (`categories::clean_domain`) and written to `browser_tabs` under that browser's name, cleared when it disconnects; setting `bridge_seen:<browser>` keeps the last message time (Réglages → Navigateurs). Release builds register the host at every launch: `%APPDATA%\<identifier>\firefox-bridge.json` plus `HKCU\Software\Mozilla\NativeMessagingHosts\com.tempsecran.bridge`, and `chromium-bridge.json` under the Chrome, Edge and Brave keys. The Chromium extension's id (`njpkpofbeddjkbfjcgolblkafcllcokg`) is fixed by the public `key` in its manifest.
- `identity.rs`: an app's identity (`apps.path`) is its lowercase path with update folders replaced by `*` (`app-1.0.9213`, `131.0.6778.86`), so history and rules survive updates. A Microsoft Store app is its whole package (`…\windowsapps\spotifyab.spotifymusic_*`). `same_app` also matches the other programs of the same installation folder (a launcher and its program, LibreOffice's modules), only below Program Files or AppData and never in folders many apps share.
- `db.rs`: SQLite (rusqlite, bundled) at `%APPDATA%\<identifier>\usage.db`. Tables `apps` (path = identity, kind app|site, exe, name, category, PNG icon), `sessions` (app_id, started, ended in unix seconds), `browser_tabs`, `settings`, `block_rules`, `tasks`, `focus_sessions`, `sync_deleted`, `remote_usage`. Schema version 8 (`PRAGMA user_version`; v4 recomputed the identities and merged the duplicates an update had created, v5 added `tasks`, v6 `focus_sessions`, v7 the sync columns and triggers, v8 `categories`); migrations run in an IMMEDIATE transaction because the app and the bridge can open the database together. No window titles or page addresses, ever.
- `stats.rs`: periods in local time (day from midnight, week from Monday, month), rhythm buckets, top 5 with icons as data URLs, comparison with the same stretch of the previous period, weekly heatmap 7×24; `usage(period)` lists every app and site. Unit tests: `cargo test` in `src-tauri`.
- `categories.rs`: first guess of the activity by executable name or by domain (subdomains included). The user changes it from the dashboard or the history page; a change recolors the whole history.
- `activities.rs` (schema v8, table `categories`): the activities. Built-in ones have no name or color (the interface names them, the style colors them); the user's have an id `c<hex>`, a name (30 characters at most, unique) and a color from `COLORS`, 12 at most. `in_goal` says whether its time counts toward the daily goal. Deleting one sends its apps back to "other". Synced as `category` records.
- `stats.rs` works with any number of activities (`Activities`: ids in order, goal flags): `by_category` is a map id → minutes, the weekly summary's days carry theirs (bars split by color), and the goal compares only the activities in it (`today_goal_seconds`, `goal_counted_minutes`).
- `i18n.rs`: the language for the texts made in Rust (block reasons, notification cards, chart labels, tray menu), setting `language`, a global flag read by every thread; the bridge rereads it. Error messages stay in French: the interface translates them.
- Commands: `get_dashboard(period)`, `get_usage(period)`, `set_category(id, category)`, `get_blocking`, `get_block_candidates`, `save_block_rule(rule)`, `delete_block_rule(id)`, `set_block_rule_enabled(id, enabled)`, `snooze_block_rule(id, minutes)`, `start_focus(minutes, taskId)`, `stop_focus`, `get_tasks`, `add_task(title)`, `set_task_done(id, done)`, `rename_task(id, title)`, `delete_task(id)`, `clear_done_tasks`, `get_status`, `get_autostart`, `set_autostart` (refused in debug builds), `get_site_icons`, `set_site_icons(enabled)`, `get_week_summary(weeksAgo)`, `get_goal`, `set_goal(minutes)`, `get_activities`, `save_activity(activity)`, `delete_activity(id)`, `set_language(lang)`, `get_browsers`, `open_extension_folder(kind)`, `sync_export`, `sync_apply(records)`, `sync_devices`, `sync_forget`, and for the notification window `get_notice`, `notice_layout(id, height)`, `notice_dismiss(id)`, `notice_action(id, action)`. Events: `app-blocked` when a paused program was closed; `open-summary`, `tasks-changed`, `focus-changed` from the notification cards. The UI polls the dashboard every 15 s and the status every 3 s (`src/lib/api.ts`; example data from `mock.ts` in a plain browser).
- `tasks.rs`: the "Tâches" page. A task has a title (spaces tidied, 200 characters at most), `created`, and `done` (unix seconds, NULL while to do). Listed to do first (oldest first), then done (latest first).
- Start with Windows: enabled once on the first run of the installed app (`autostart_initialized_chronos` setting: Windows names the entry after the app, so the name Chronos needed a new one; the old "Temps Ecran" entry is removed at launch), launched with `--minimized` so it stays in the tray. Single-instance plugin: a second launch shows the running window.

## How blocking works
- `block_rules` (schema v3): one rule per app or website (`app_id`), mode `always` | `schedule` (start/end minutes, `end < start` spans midnight and belongs to the evening it starts) | `quota` (minutes per day) | `remind` (never pauses: the coach suggests a break every `quota_min` minutes in a row on the target), `days` bitmask (Monday = 1 … Sunday = 64), `enabled`, `snooze_until`. Focus = setting `focus_until`.
- `blocking.rs` decides what is paused now (`evaluate` is pure and unit-tested): snooze wins, then Focus (pauses every rule's target, even disabled ones), then the rule's mode. Reasons are French sentences shown as is. Windows programs (`c:\windows\…`) and this app are protected.
- `enforcer.rs` (thread, every 2 s): every running process whose identity is `same_app` as a paused app gets WM_CLOSE on its windows, then `TerminateProcess` after 5 s; the main window shows and the UI receives `app-blocked` (at most once a minute per rule). A quota counts the time of the whole app (`same_app`), launcher and helpers included.
- `installed.rs`: the "Ajouter" sheet also offers programs never opened, read from the Start menu's AppsFolder (shell COM on its own STA thread: link target, Squirrel `Update.exe --processStart`, Store package manifest; icons from `IShellItemImageFactory`). Built in the background at launch, cached 10 min. Programs already seen (or the same app) are not listed twice; choosing one registers it in `apps` (`save_block_rule` with `appKey`).
- Websites: the bridge pushes `{type: "blocked", sites}` to the extension whenever the list changes (checked every 2 s, immediately after a snooze); the extension swaps paused tabs for `blocked.html` and gives the page back when the pause is lifted.
- "Facile" by design: "Débloquer 5 min" everywhere, every rule has a switch, no anti-bypass.

## Coach and notifications
- `notices.rs`: Chronos's own notification card, a second webview window (label `notice`, `index.html#notice` → `Notice.svelte`): transparent, always on top, `WS_EX_NOACTIVATE` and shown with `SW_SHOWNOACTIVATE` so it never takes the focus, sized to the card the page measured (`notice_layout`) in the bottom-right corner of the work area. One card at a time, a queue of 4 (same `key` replaces); nothing is shown while `SHQueryUserNotificationState` says the user is busy (full screen, presentation). Both windows use the same WebView2 arguments (`BROWSER_ARGS`: Tauri's defaults plus autoplay, so the card can play its sound).
- `coach.rs` (thread, every 5 s): daily goal (`daily_goal_min`, a card 15 min before and one when reached, once a day: `goal_notified`), pause reminders (`remind` rules: time in a row on the target, reset after 2 min away, "Dans 10 min" keeps it quiet), end of Focus (`focus_announced`; on a task: "Valider la tâche" or a 5-min break, `break_until`), end of the break, and the weekly summary from Sunday 19:00 (`week_notified`). Buttons come back as `notice_action` strings (`task-done:<id>`, `break:<id>`, `focus:<id>`, `later:<rule>`, `summary:<weeksAgo>`).
- Focus sessions are logged in `focus_sessions` (for the weekly summary). A Focus on a task is a Pomodoro: 25 min, then a 5-min break.
- `stats::week_summary`: totals per day, the previous week (same stretch while the week runs), daily goal kept, Focus time, tasks done, top 3.

## Online account and sync
- End-to-end encrypted. `src/lib/sync-core.ts` (protocol, no Svelte, no Tauri) derives three keys from the password and email (PBKDF2-SHA-256 600 000 rounds, then HKDF): `auth` to log in (the server stores a scrypt hash), `enc` (AES-256-GCM, every record), `id` (HMAC, opaque record ids). The server knows the email only as its SHA-256. A forgotten password cannot be reset.
- `src/lib/sync.svelte.ts` keeps the session in localStorage, syncs at launch, every 2 min and 4 s after a change (`withSync` in `api.ts`), and fires `chronos-synced` so the screens reload.
- `sync.rs` is the database half: records `task` (uid), `rule` (target `apps.path`), `setting` (daily goal) and `usage` (each PC's daily total, 14 days). Triggers (schema v7) stamp `updated` (unix ms) on local changes and log deletions in `sync_deleted`; a merge keeps the most recent change, and reports older records so the interface sends the local one again. Other PCs' totals go to `remote_usage` (Réglages → Compte).
- `server/server.mjs`: accounts, tokens, records with a per-account sequence; rate-limited sign-up and log-in; CORS for the app's origins.
- Accounts are put aside for now (owner's decision, 2026-11): no official server, `DEFAULT_SERVER` is empty, so `ACCOUNTS_AVAILABLE` is false and Réglages → Compte only says they are coming. Setting `DEFAULT_SERVER` brings the sign-in back. Hosting options studied: Cloudflare Workers + D1, the users' own cloud storage (OneDrive, Google Drive), local network, peer-to-peer.
- `npm run test:sync`: real server on a free port, two databases merged by the debug build (`--sync-export`, `--sync-apply`), the interface's protocol code; checks that nothing readable reaches the server.

## Development builds
- `npm run dev:app` runs the app with `src-tauri/tauri.dev.conf.json`: identifier `com.tempsecran.desktop.dev`, so it has its own data folder and single-instance lock and runs next to the installed app.
- Direct cargo builds: set `$env:TAURI_CONFIG = Get-Content src-tauri\tauri.dev.conf.json -Raw` first. Never set it for `npm run tauri build`.
- Development builds never register the Firefox bridge: the installed app owns that registry key.

## Debugging
- `src-tauri\target\debug\chronos.exe --dump-dashboard day|week|month` prints the dashboard JSON (debug builds only).
- `--list-installed` prints the programs the "Ajouter" sheet offers (name, icon size, identity); `--probe-app <exe>…` times reading an executable's name and icon. Debug builds only.
- `--fetch-icon <folder> <domain>…` saves websites' logo tiles as PNG files (debug builds only); set `CHRONOS_ICON_TRACE=1` to print every request.
- Read the database with Node's built-in `node:sqlite` (`DatabaseSync`, `readOnly: true`).
- `--sync-export <db>` and `--sync-apply <db> <records.json>` run the sync's database half on any database file (debug builds only, used by `npm run test:sync`).
- The notification window logs `notice <id> shown` in development builds.
- Test the bridge without Firefox: start the executable with `<any manifest path> temps-ecran@tempsecran` and write length-prefixed JSON on its stdin.
- The window is created `visible: false, focus: false`. With focus, the hidden window grabbed the foreground at launch and the tracker thought the app itself was in front.

## Browser extension (extension/firefox, extension/chromium)
- The same scripts run everywhere: `ext` is `browser` (Firefox) or `chrome`; messages to the background page are answered with `sendResponse`; only Firefox filters `tabs.onUpdated`. In Chrome the background is a service worker kept alive by the native port.
- The installer ships both folders (`extensions/firefox`, `extensions/chromium` in its resources); Réglages → Navigateurs opens them and explains how to load them. Signing for Firefox: `docs/publier-extensions.md`.
- `background.js` reports `{domain, audible}` for the active tab of the focused window on every change and every 5 s. Never for private windows. Reconnects every 30 s while the app is missing.
- `popup.html`: connection status and a privacy note.
- Lint: `npm run ext:lint` (must stay at 0 errors, 0 warnings); `npm run ext:sync -- --check` tells whether the Chromium copy is up to date.
- Try it: Firefox → `about:debugging#/runtime/this-firefox` → "Charger un module complémentaire temporaire" → `extension/firefox/manifest.json`. It disappears when Firefox restarts; a permanent install needs Mozilla's signature (`web-ext sign`, unlisted channel).

## Languages
- `src/lib/i18n.svelte.ts`: `t('Texte en français', { name })` gives the text in the chosen language; the French sentence is the key of `src/lib/locales/en.ts`. `plural(n, one, many)` for counts. Dates and times through `dateLocale()` and `format.ts` (English: "6:30 PM", "1h 05").
- Every visible text goes through `t()`: in templates, attributes, toasts (`Toast.svelte` translates what it shows, so French errors from Rust become English), lists (views, periods, styles, rule modes) translated where shown. New text: add its English to `en.ts`. In development, `missing` (i18n.svelte.ts) collects the texts asked in English without a translation.
- The extension follows the browser's language (`_locales/fr|en/messages.json`, `data-i18n` in its pages); the block reasons on its pause page come from the app, in the app's language.

## Design system
- Validated "liquid glass" dark design, Apple-like: frosted glass cards over slow color halos.
- Tokens: `src/styles/tokens.css`. Shared glass, card and background styles: `src/styles/base.css`. Components use tokens, never raw colors.
- Color styles (Réglages → Apparence): Aurore (default), Noir & blanc, Océan, Crépuscule, Forêt. Each is a block of `src/styles/themes.css` applied with `data-theme` on `<html>` (list in `src/lib/theme.ts`, choice in localStorage, applied in `main.ts` before the first paint, cross-faded with a view transition). The settings previews use the same attribute on themselves, so every style defines every variable of that file. Noir & blanc's switches have a dark knob (`--knob-on`).
- Motion: `--spring` for touch feedback (press scale, switches, sliding pills), `--ease` for data (ring, bars, counters). Sheets use `src/lib/transitions.ts`.
- Every interaction plays a short synthesized sound: `play()` from `src/lib/sound.ts` (no audio files). Muted and low on purpose (the user found high sine beeps sharp and "AI-like"): knocks on wood and marimba-like notes around 250–500 Hz, through a 2.2 kHz low-pass. Volume 0–100 in Réglages (default 70, gain = volume²; the header button mutes and restores). Peaks stay below -3 dBFS at 100, so no limiter (Chromium's compressor dulled the attack of short sounds). Check a sound's level and pitch without speakers: `render(name)` in the dev console.
- Ring segments: round caps overlap their neighbours, so arcs are shortened by stroke + gap (see `RingCard.svelte`).
- Black & white style: the four built-in activities are four clearly separate grey levels (lightness alone must tell them apart); the user's colors lose their hue (`oklch(from … l 0 0)`).
- Activity colors: `src/lib/categories.svelte.ts` (`categoryOf`, `categoryList`): built-in ones use `--cat-*` / `--tile-*`, the user's their own color.
- Window has no native frame: custom title bar in `TitleBar.svelte`, drag with `data-tauri-drag-region`. Closing hides to the tray; "Quitter" in the tray menu quits.
- App icon (also the nav logo): `src/assets/app-icon.svg`, the time ring on a dark glass tile. Regenerate with `npx tauri icon src/assets/app-icon.svg`, then delete `src-tauri/icons/android` and `src-tauri/icons/ios`. The extension reuses the 32, 64 and 128 px PNGs.
- Website logos (`site_icons.rs`, a thread checking every 20 s): the home page's `<link rel="icon" | "apple-touch-icon" | "fluid-icon">` (largest first; SVG and inline images skipped), then `/apple-touch-icon.png` and `/favicon.ico`, 6 requests at most. Downloaded with WinINet (no cookies, no cache, browser user agent because some sites refuse unknown programs), decoded with WIC (largest frame of an icon), stored in `apps.icon` as a 96 px opaque tile: an icon with opaque corners fills it, any other logo sits at 64 % on white. `AppIcon.svelte` shows site tiles full size. Setting `site_icons` = "off" stops downloads and clears the sites' icons; a site that failed is tried again at the next launch. Without a logo: a glyph for famous sites, otherwise the first letter.

## Commands (run in this folder)
- `npm run dev`: UI only on http://localhost:1420 (window buttons hidden outside Tauri).
- `npm run dev:app`: the desktop app, development identity. Stop any server on port 1420 first.
- `npm run check`: svelte-check (must stay at 0 errors, 0 warnings).
- `npm run tauri build`: NSIS installer in `src-tauri/target/release/bundle/nsis/`.
- `npm run server`: the sync server on http://localhost:8787; `npm run test:sync`: the end-to-end sync test.
- `npm run ext:sync`, `npm run ext:lint`, `npm run ext:sign:firefox`: the browser extension.

## Roadmap
1. Skeleton: UI from the prototype with example data, tray icon, close to tray. Done.
2. App tracking: foreground window every second, idle detection, SQLite, real data in the dashboard. Done.
3. Firefox extension: time per website, category editing, history page. Done.
4. Blocking: sites (pause page), apps (closed on launch), schedules, quotas, Focus mode. Done.
4b. Name Chronos, tasks page, color styles, warmer sounds with a volume slider. Done (0.4).
4d. Custom activities, goal per activity, summary bars by activity, French and English (0.6).
4c. Website logos (0.4.1); notifications and coach (daily goal, pause reminders, Focus on a task, weekly summary), Chrome/Edge/Brave extension, extension status, online account with encrypted sync (0.5). Next for sync: host the server, then a dashboard for all the PCs together.
5. Installer, GitHub page, code signing (SignPath for open source), extension signing, then Chrome and Edge, then a final polish pass.
