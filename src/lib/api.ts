/*
 * Calls to the Rust side. In a plain browser (npm run dev) there is no tracker:
 * the screens show example data instead.
 */
import type { Activity, CategoryId } from './categories.svelte';
import { mockDashboard, mockTimeline, mockUsage, mockWeek, preview, previewActivities, previewGoal, previewTasks, setMockCategory } from './mock';
import type {
  AppBlocked,
  BlockCandidate,
  BrowserLink,
  BlockingOverview,
  Dashboard,
  Period,
  RuleInput,
  Task,
  Timeline,
  TimeUnit,
  TrackerStatus,
  Unlock,
  UpdateInfo,
  Usage,
  WeekSummary,
} from './types';
import { requestSync } from './sync.svelte';
import { isTauri } from './window';

export const isPreview = !isTauri;

/** A change other PCs should get: once it succeeded, a sync follows. */
function withSync<T>(promise: Promise<T>): Promise<T> {
  return promise.then((value) => {
    requestSync();
    return value;
  });
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(command, args);
}

export function fetchDashboard(period: Period): Promise<Dashboard> {
  return isTauri ? call<Dashboard>('get_dashboard', { period }) : Promise.resolve(mockDashboard(period));
}

export function fetchUsage(period: Period): Promise<Usage> {
  return isTauri ? call<Usage>('get_usage', { period }) : Promise.resolve(mockUsage(period));
}

/** Recolors the app or website and its whole history. */
export function saveCategory(id: number, category: CategoryId): Promise<void> {
  if (!isTauri) {
    setMockCategory(id, category);
    return Promise.resolve();
  }
  return call<void>('set_category', { id, category });
}

export function fetchBlocking(): Promise<BlockingOverview> {
  return isTauri ? call<BlockingOverview>('get_blocking') : Promise.resolve(preview.overview());
}

export function fetchCandidates(): Promise<BlockCandidate[]> {
  return isTauri ? call<BlockCandidate[]>('get_block_candidates') : Promise.resolve(preview.candidates());
}

/** Creates or updates a rule. Rejects with a sentence for the user when something is wrong. */
export function saveRule(rule: RuleInput): Promise<number> {
  return withSync(isTauri ? call<number>('save_block_rule', { rule }) : Promise.resolve(preview.save(rule)));
}

export function deleteRule(id: number): Promise<void> {
  return withSync(isTauri ? call<void>('delete_block_rule', { id }) : Promise.resolve(preview.remove(id)));
}

/** Resolves with when a switch-off that waits will happen (unix seconds), else null. */
export function setRuleEnabled(id: number, enabled: boolean): Promise<number | null> {
  return withSync(isTauri
    ? call<number | null>('set_block_rule_enabled', { id, enabled })
    : Promise.resolve(preview.setEnabled(id, enabled)));
}

/** "Débloquer N min": resolves with when the unblock starts (after the rule's wait) and ends. */
export function snoozeRule(id: number, minutes: number): Promise<Unlock> {
  return isTauri
    ? call<Unlock>('snooze_block_rule', { id, minutes })
    : Promise.resolve(preview.snooze(id, minutes));
}

/** Resolves with the end of the session (unix seconds). A task makes it a Pomodoro. */
export function startFocus(minutes: number, taskId: number | null = null): Promise<number> {
  return isTauri
    ? call<number>('start_focus', { minutes, taskId })
    : Promise.resolve(preview.startFocus(minutes, taskId));
}

export function stopFocus(): Promise<void> {
  return isTauri ? call<void>('stop_focus') : Promise.resolve(preview.stopFocus());
}

/* ---------- Tasks (each call rejects with a sentence for the user when something is wrong) */

/** Runs a preview function as a promise, so its errors become rejections like the app's. */
function previewCall<T>(run: () => T): Promise<T> {
  return Promise.resolve().then(run);
}

/** To do first (oldest first), then done (latest first). */
export function fetchTasks(): Promise<Task[]> {
  return isTauri ? call<Task[]>('get_tasks') : previewCall(() => previewTasks.list());
}

export function addTask(title: string): Promise<Task> {
  return withSync(isTauri ? call<Task>('add_task', { title }) : previewCall(() => previewTasks.add(title)));
}

export function setTaskDone(id: number, done: boolean): Promise<void> {
  return withSync(isTauri ? call<void>('set_task_done', { id, done }) : previewCall(() => previewTasks.setDone(id, done)));
}

export function renameTask(id: number, title: string): Promise<void> {
  return withSync(isTauri ? call<void>('rename_task', { id, title }) : previewCall(() => previewTasks.rename(id, title)));
}

export function deleteTask(id: number): Promise<void> {
  return withSync(isTauri ? call<void>('delete_task', { id }) : previewCall(() => previewTasks.remove(id)));
}

/** Resolves with how many tasks were removed. */
export function clearDoneTasks(): Promise<number> {
  return withSync(isTauri ? call<number>('clear_done_tasks') : previewCall(() => previewTasks.clearDone()));
}

/** Calls `handler` each time the app closes a paused program. Returns the unsubscribe function. */
export async function onAppBlocked(handler: (notice: AppBlocked) => void): Promise<() => void> {
  if (!isTauri) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  return listen<AppBlocked>('app-blocked', (event) => handler(event.payload));
}

export function fetchStatus(): Promise<TrackerStatus> {
  return isTauri ? call<TrackerStatus>('get_status') : Promise.resolve({ state: 'active', app: null });
}

export function fetchAutostart(): Promise<boolean> {
  return isTauri ? call<boolean>('get_autostart') : Promise.resolve(false);
}

/** Rejects with a readable message (e.g. in the development version). */
export function saveAutostart(enabled: boolean): Promise<void> {
  return isTauri
    ? call<void>('set_autostart', { enabled })
    : Promise.reject("Disponible dans l'application installée");
}

/** Activities: the four built in, then the user's. */
export function fetchActivities(): Promise<Activity[]> {
  return isTauri ? call<Activity[]>('get_activities') : Promise.resolve(previewActivities.list());
}

/** Creates (no id) or changes an activity; resolves with it as stored. */
export function saveActivity(activity: {
  id?: string;
  name?: string;
  color?: string;
  inGoal: boolean;
}): Promise<Activity> {
  return withSync(isTauri ? call<Activity>('save_activity', { activity }) : previewCall(() => previewActivities.save(activity)));
}

/** Brings back the built-in activities deleted. */
export function restoreActivities(): Promise<number> {
  return withSync(isTauri ? call<number>('restore_activities') : previewCall(() => previewActivities.restore()));
}

/** Its apps and websites go back to "other". */
export function deleteActivity(id: string): Promise<void> {
  return withSync(isTauri ? call<void>('delete_activity', { id }) : previewCall(() => previewActivities.remove(id)));
}

/** "Évolution": `count` steps of screen time ending with the one holding `end` (now when null). */
export function fetchTimeline(unit: TimeUnit, end: number | null, count: number): Promise<Timeline> {
  return isTauri ? call<Timeline>('get_timeline', { unit, end, count }) : Promise.resolve(mockTimeline(unit, end, count));
}

/** "Bilan de la semaine": 0 for this week, 1 for the previous one… */
export function fetchWeekSummary(weeksAgo: number): Promise<WeekSummary> {
  return isTauri ? call<WeekSummary>('get_week_summary', { weeksAgo }) : Promise.resolve(mockWeek(weeksAgo));
}

/** Daily goal in minutes (0: none). */
export function fetchGoal(): Promise<number> {
  return isTauri ? call<number>('get_goal') : Promise.resolve(previewGoal.get());
}

export function saveGoal(minutes: number): Promise<void> {
  return withSync(isTauri ? call<void>('set_goal', { minutes }) : previewCall(() => previewGoal.set(minutes)));
}

/** Events sent by the app: "open-summary", "tasks-changed", "focus-changed". */
export async function onAppEvent<T = unknown>(name: string, handler: (payload: T) => void): Promise<() => void> {
  if (!isTauri) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  return listen<T>(name, (event) => handler(event.payload));
}

/* ---------- Updates of the app ---------- */

let previewAuto = true;

export function fetchUpdateInfo(): Promise<UpdateInfo> {
  return isTauri
    ? call<UpdateInfo>('get_update_info')
    : Promise.resolve({ current: '0.6.2', configured: false, auto: previewAuto, available: null, notes: null });
}

/** Asks the release page; resolves with what it found. */
export function checkUpdate(): Promise<UpdateInfo> {
  return isTauri ? call<UpdateInfo>('check_update') : fetchUpdateInfo();
}

/** Downloads, checks and installs: the app closes and starts again. */
export function installUpdate(): Promise<void> {
  return isTauri ? call<void>('install_update') : Promise.reject("Disponible dans l'application installée");
}

export function saveAutoUpdate(enabled: boolean): Promise<void> {
  return isTauri
    ? call<void>('set_auto_update', { enabled })
    : previewCall(() => {
        previewAuto = enabled;
      });
}

/** Which browser extensions talk to the app. */
export function fetchBrowsers(): Promise<BrowserLink[]> {
  if (isTauri) return call<BrowserLink[]>('get_browsers');
  const now = Math.floor(Date.now() / 1000);
  return Promise.resolve([
    { id: 'firefox', name: 'Firefox', lastSeen: now - 3, connected: true },
    { id: 'chrome', name: 'Google Chrome', lastSeen: null, connected: false },
    { id: 'edge', name: 'Microsoft Edge', lastSeen: now - 26 * 3600, connected: false },
  ]);
}

/** Opens, in the Windows explorer, the extension folder to load in a browser. */
export function openExtensionFolder(kind: 'firefox' | 'chromium'): Promise<void> {
  return isTauri
    ? call<void>('open_extension_folder', { kind })
    : Promise.reject("Disponible dans l'application installée");
}

/** In the browser preview the switch only lives in memory. */
let previewSiteIcons = true;

/** Website logos, downloaded once from each website (on unless switched off). */
export function fetchSiteIcons(): Promise<boolean> {
  return isTauri ? call<boolean>('get_site_icons') : Promise.resolve(previewSiteIcons);
}

/** Switching off also removes the logos already downloaded. */
export function saveSiteIcons(enabled: boolean): Promise<void> {
  return isTauri
    ? call<void>('set_site_icons', { enabled })
    : previewCall(() => {
        previewSiteIcons = enabled;
      });
}

/** Shown until the first answer arrives: everything at zero. */
export function emptyDashboard(): Dashboard {
  return {
    totalMinutes: 0,
    previousMinutes: 0,
    byCategory: { work: 0, social: 0, video: 0, other: 0 },
    rhythmLabel: '',
    axis: [],
    rhythm: [],
    top: [],
    longestMinutes: 0,
    switches: 0,
    appsUsed: 0,
    heatmap: Array.from({ length: 7 }, () => Array<number>(24).fill(0)),
    goalMinutes: null,
    goalCountedMinutes: 0,
  };
}
