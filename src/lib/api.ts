/*
 * Calls to the Rust side. In a plain browser (npm run dev) there is no tracker:
 * the screens show example data instead.
 */
import type { CategoryId } from './categories';
import { mockDashboard, mockUsage, preview, previewTasks, setMockCategory } from './mock';
import type {
  AppBlocked,
  BlockCandidate,
  BlockingOverview,
  Dashboard,
  Period,
  RuleInput,
  Task,
  TrackerStatus,
  Usage,
} from './types';
import { isTauri } from './window';

export const isPreview = !isTauri;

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
  return isTauri ? call<number>('save_block_rule', { rule }) : Promise.resolve(preview.save(rule));
}

export function deleteRule(id: number): Promise<void> {
  return isTauri ? call<void>('delete_block_rule', { id }) : Promise.resolve(preview.remove(id));
}

export function setRuleEnabled(id: number, enabled: boolean): Promise<void> {
  return isTauri
    ? call<void>('set_block_rule_enabled', { id, enabled })
    : Promise.resolve(preview.setEnabled(id, enabled));
}

/** "Débloquer N min". */
export function snoozeRule(id: number, minutes: number): Promise<void> {
  return isTauri
    ? call<void>('snooze_block_rule', { id, minutes })
    : Promise.resolve(preview.snooze(id, minutes));
}

/** Resolves with the end of the session (unix seconds). */
export function startFocus(minutes: number): Promise<number> {
  return isTauri ? call<number>('start_focus', { minutes }) : Promise.resolve(preview.startFocus(minutes));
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
  return isTauri ? call<Task>('add_task', { title }) : previewCall(() => previewTasks.add(title));
}

export function setTaskDone(id: number, done: boolean): Promise<void> {
  return isTauri ? call<void>('set_task_done', { id, done }) : previewCall(() => previewTasks.setDone(id, done));
}

export function renameTask(id: number, title: string): Promise<void> {
  return isTauri ? call<void>('rename_task', { id, title }) : previewCall(() => previewTasks.rename(id, title));
}

export function deleteTask(id: number): Promise<void> {
  return isTauri ? call<void>('delete_task', { id }) : previewCall(() => previewTasks.remove(id));
}

/** Resolves with how many tasks were removed. */
export function clearDoneTasks(): Promise<number> {
  return isTauri ? call<number>('clear_done_tasks') : previewCall(() => previewTasks.clearDone());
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
  };
}
