/*
 * Example data for the browser preview (npm run dev), where there is no tracker
 * and nothing to block. Fixed seed: the screens look the same on every reload.
 */
import type { Activity, CategoryId } from './categories.svelte';

const CATEGORY_ORDER: CategoryId[] = ['work', 'social', 'video', 'other'];
import type {
  BlockCandidate,
  BlockingOverview,
  BlockRule,
  Bucket,
  Dashboard,
  Period,
  RuleInput,
  Slot,
  Task,
  Timeline,
  TimeUnit,
  TopApp,
  Unlock,
  Usage,
  WeekSummary,
} from './types';
import { loweringWait, waitBelow } from './levels';
import { stepNumber, stepStart } from './timeline';

/* ---------- Blocking (preview: a simplified copy of src-tauri/src/blocking.rs) ---------- */

const seen = (id: number, name: string, kind: 'app' | 'site', category: CategoryId, minutes: number): BlockCandidate => ({
  id,
  key: null,
  name,
  kind,
  category,
  icon: null,
  minutes,
  hasRule: false,
});
/** A program installed but never opened: known by its identity only. */
const installed = (key: string, name: string, category: CategoryId): BlockCandidate => ({
  id: null,
  key,
  name,
  kind: 'app',
  category,
  icon: null,
  minutes: 0,
  hasRule: false,
});

const CANDIDATES: BlockCandidate[] = [
  seen(101, 'youtube.com', 'site', 'video', 415),
  seen(102, 'tiktok.com', 'site', 'social', 302),
  seen(103, 'Discord', 'app', 'social', 150),
  seen(104, 'instagram.com', 'site', 'social', 96),
  seen(105, 'Steam', 'app', 'other', 64),
  seen(106, 'Firefox', 'app', 'other', 58),
  seen(107, 'Visual Studio Code', 'app', 'work', 380),
  installed('c:\\program files\\blender foundation\\blender 5.3\\blender.exe', 'Blender 5.3', 'other'),
  installed('c:\\program files\\windowsapps\\spotifyab.spotifymusic_*', 'Spotify', 'other'),
  installed('c:\\program files (x86)\\epic games\\launcher\\portal\\binaries\\win32\\epicgameslauncher.exe', 'Epic Games Launcher', 'other'),
  installed('c:\\program files\\libreoffice\\program\\swriter.exe', 'LibreOffice Writer', 'work'),
];
let nextAppId = 300;

type StoredRule = Pick<BlockRule, 'id' | 'appId' | 'mode' | 'startMin' | 'endMin' | 'days' | 'quotaMin' | 'enabled' | 'unlockWaitMin'> & {
  moreSlots?: Slot[];
  snoozeUntil: number;
  snoozeFrom: number;
  disableAt: number;
  waitLowerTo: number;
  waitLowerAt: number;
};

let rules: StoredRule[] = [
  { id: 1, appId: 104, mode: 'always', startMin: 0, endMin: 0, days: 127, quotaMin: 0, enabled: true, snoozeUntil: 0, snoozeFrom: 0, unlockWaitMin: 1, disableAt: 0, waitLowerTo: 0, waitLowerAt: 0 },
  { id: 2, appId: 102, mode: 'schedule', startMin: 9 * 60, endMin: 12 * 60, moreSlots: [{ startMin: 14 * 60, endMin: 18 * 60 }], days: 31, quotaMin: 0, enabled: true, snoozeUntil: 0, snoozeFrom: 0, unlockWaitMin: 0, disableAt: 0, waitLowerTo: 0, waitLowerAt: 0 },
  { id: 3, appId: 103, mode: 'quota', startMin: 0, endMin: 0, days: 127, quotaMin: 30, enabled: true, snoozeUntil: 0, snoozeFrom: 0, unlockWaitMin: 0, disableAt: 0, waitLowerTo: 0, waitLowerAt: 0 },
  { id: 4, appId: 105, mode: 'schedule', startMin: 21 * 60, endMin: 7 * 60, days: 127, quotaMin: 0, enabled: false, snoozeUntil: 0, snoozeFrom: 0, unlockWaitMin: 0, disableAt: 0, waitLowerTo: 0, waitLowerAt: 0 },
];
let nextId = 5;
let focusUntil = 0;
let focusTaskId: number | null = null;
const USED_TODAY: Record<number, number> = { 103: 12, 102: 48, 104: 0, 105: 0 };

const nowSec = () => Math.floor(Date.now() / 1000);
function clockOf(minute: number): string {
  const m = ((minute % 1440) + 1440) % 1440;
  return m % 60 ? `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}` : `${Math.floor(m / 60)} h`;
}

/** Switched on, and not switched off by a wait that is over (like blocking.rs). */
function isOn(rule: StoredRule, at = nowSec()): boolean {
  return rule.enabled && !(rule.disableAt > 0 && rule.disableAt <= at);
}

/** The rule's wait right now: a lower level asked may be in force already. */
function waitOf(rule: StoredRule, at = nowSec()): number {
  return rule.waitLowerAt > 0 && rule.waitLowerAt <= at ? rule.waitLowerTo : rule.unlockWaitMin;
}

function view(rule: StoredRule): BlockRule {
  const target = CANDIDATES.find((c) => c.id === rule.appId)!;
  const now = new Date();
  const minute = now.getHours() * 60 + now.getMinutes();
  const todayBit = 1 << ((now.getDay() + 6) % 7);
  const at = nowSec();
  const on = isOn(rule, at);
  const snoozed = rule.snoozeFrom <= at && at < rule.snoozeUntil;
  let reason: string | null = null;
  if (snoozed) reason = null;
  else if (focusUntil > nowSec()) reason = `Mode Focus jusqu'à ${clockOf(Math.round((focusUntil - nowSec()) / 60) + minute)}`;
  else if (rule.mode === 'remind') reason = null;
  else if (on && rule.mode === 'always') reason = 'En pause toute la journée';
  else if (on && rule.mode === 'quota' && (USED_TODAY[rule.appId] ?? 0) >= rule.quotaMin)
    reason = `Quota de ${rule.quotaMin} min atteint pour aujourd'hui`;
  else if (on && rule.mode === 'schedule' && rule.days & todayBit) {
    const slot = [{ startMin: rule.startMin, endMin: rule.endMin }, ...(rule.moreSlots ?? [])].find((s) =>
      s.startMin < s.endMin ? minute >= s.startMin && minute < s.endMin : minute >= s.startMin || minute < s.endMin,
    );
    if (slot) reason = `En pause jusqu'à ${clockOf(slot.endMin)}`;
  }
  return {
    ...rule,
    moreSlots: rule.moreSlots ?? [],
    name: target.name,
    kind: target.kind,
    category: target.category,
    icon: target.icon,
    usedMinutes: USED_TODAY[rule.appId] ?? 0,
    active: reason !== null,
    reason,
    until: null,
    enabled: on,
    snoozedUntil: snoozed ? rule.snoozeUntil : null,
    unlockAt: rule.snoozeFrom > at && rule.snoozeUntil > at ? rule.snoozeFrom : null,
    disableAt: on && rule.disableAt > at ? rule.disableAt : null,
    unlockWaitMin: waitOf(rule, at),
    waitLowerTo: rule.waitLowerAt > at ? rule.waitLowerTo : null,
    waitLowerAt: rule.waitLowerAt > at ? rule.waitLowerAt : null,
  };
}

const LOCKED_EDIT = "Ce blocage demande d'attendre : désactive-le d'abord, puis modifie-le.";
const LOCKED_DELETE = "Ce blocage demande d'attendre : désactive-le d'abord, puis supprime-le.";

export const preview = {
  overview(): BlockingOverview {
    const running = focusUntil > nowSec();
    const task = running && focusTaskId !== null ? tasks.find((t) => t.id === focusTaskId) : undefined;
    return {
      rules: rules.map(view),
      focusUntil: running ? focusUntil : null,
      focusTask: task ? { id: task.id, title: task.title } : null,
      breakUntil: null,
    };
  },
  /** Most used first, then by name, like the app. */
  candidates(): BlockCandidate[] {
    return CANDIDATES.map((c) => ({ ...c, hasRule: rules.some((r) => r.appId === c.id) })).sort(
      (a, b) => b.minutes - a.minutes || a.name.localeCompare(b.name),
    );
  },
  save(input: RuleInput): number {
    let appId = input.appId;
    if (input.domain) {
      const domain = input.domain.trim().toLowerCase().replace(/^www\./, '');
      let site = CANDIDATES.find((c) => c.name === domain);
      if (!site) {
        site = seen(nextAppId++, domain, 'site', 'other', 0);
        CANDIDATES.push(site);
      }
      appId = site.id!;
    } else if (input.appKey) {
      // A program never opened gets its id once blocked, like in the app.
      const program = CANDIDATES.find((c) => c.key === input.appKey);
      if (!program) throw "Ce logiciel n'est plus installé";
      program.id ??= nextAppId++;
      program.key = null;
      appId = program.id;
    }
    const existing = rules.find((r) => r.appId === appId);
    const fields = {
      mode: input.mode,
      startMin: input.startMin,
      endMin: input.endMin,
      moreSlots: input.moreSlots ?? [],
      days: input.days,
      quotaMin: input.quotaMin,
      unlockWaitMin: input.unlockWaitMin ?? 0,
    };
    if (existing) {
      // Like blocking::save: a rule with a wait, while on, can only change level.
      const at = nowSec();
      const current = waitOf(existing, at);
      if (isOn(existing, at) && current > 0) {
        const same =
          existing.mode === fields.mode &&
          existing.startMin === fields.startMin &&
          existing.endMin === fields.endMin &&
          JSON.stringify(existing.moreSlots ?? []) === JSON.stringify(fields.moreSlots) &&
          existing.days === fields.days &&
          existing.quotaMin === fields.quotaMin;
        if (!same) throw LOCKED_EDIT;
        if (fields.unlockWaitMin === current) {
          existing.waitLowerAt = 0;
          return existing.id;
        }
        if (fields.unlockWaitMin < current) {
          if (waitBelow(current) !== fields.unlockWaitMin) throw "Tu ne peux baisser le niveau que d'un cran à la fois.";
          if (!(existing.waitLowerAt > at && existing.waitLowerTo === fields.unlockWaitMin)) {
            existing.waitLowerTo = fields.unlockWaitMin;
            existing.waitLowerAt = at + loweringWait(current) * 60;
          }
          return existing.id;
        }
      }
      Object.assign(existing, fields, { enabled: true, snoozeUntil: 0, snoozeFrom: 0, disableAt: 0, waitLowerTo: 0, waitLowerAt: 0 });
      return existing.id;
    }
    rules.push({ id: nextId, appId: appId!, ...fields, enabled: true, snoozeUntil: 0, snoozeFrom: 0, disableAt: 0, waitLowerTo: 0, waitLowerAt: 0 });
    return nextId++;
  },
  remove(id: number): void {
    const rule = rules.find((r) => r.id === id);
    if (rule && isOn(rule) && waitOf(rule) > 0) throw LOCKED_DELETE;
    rules = rules.filter((r) => r.id !== id);
  },
  /** Like blocking::switch: switching off waits, switching on (or cancelling) does not. */
  setEnabled(id: number, enabled: boolean): number | null {
    const rule = rules.find((r) => r.id === id);
    if (!rule) return null;
    const at = nowSec();
    if (enabled || waitOf(rule, at) === 0 || !isOn(rule, at)) {
      Object.assign(rule, { enabled, snoozeUntil: 0, snoozeFrom: 0, disableAt: 0, waitLowerTo: 0, waitLowerAt: 0 });
      return null;
    }
    if (rule.disableAt > at) return rule.disableAt;
    rule.disableAt = at + waitOf(rule, at) * 60;
    return rule.disableAt;
  },
  /** Like blocking::ask_unlock: after the rule's wait, for `minutes`. */
  snooze(id: number, minutes: number): Unlock {
    const rule = rules.find((r) => r.id === id);
    const at = nowSec();
    if (!rule) return { from: at, until: at };
    if (rule.snoozeUntil > at) return { from: rule.snoozeFrom, until: rule.snoozeUntil };
    rule.snoozeFrom = at + waitOf(rule, at) * 60;
    rule.snoozeUntil = rule.snoozeFrom + minutes * 60;
    return { from: rule.snoozeFrom, until: rule.snoozeUntil };
  },
  startFocus(minutes: number, taskId: number | null): number {
    focusUntil = nowSec() + minutes * 60;
    focusTaskId = taskId;
    return focusUntil;
  },
  stopFocus(): void {
    focusUntil = 0;
    focusTaskId = null;
  },
};

/* ---------- Tasks (preview: a simplified copy of src-tauri/src/tasks.rs) ---------- */

const MAX_TITLE = 200;
let tasks: Task[] = [
  { id: 1, title: 'Monter la vidéo de demain', created: nowSec() - 7200, done: null },
  { id: 2, title: 'Répondre aux commentaires', created: nowSec() - 5400, done: null },
  { id: 3, title: 'Choisir la musique du montage', created: nowSec() - 3600, done: null },
  { id: 4, title: 'Écrire le script', created: nowSec() - 90_000, done: nowSec() - 1800 },
];
let nextTaskId = 5;

function cleanTitle(title: string): string {
  const clean = title.split(/\s+/).filter(Boolean).join(' ');
  if (!clean) throw "Écris d'abord ta tâche";
  if ([...clean].length > MAX_TITLE) throw `Une tâche fait ${MAX_TITLE} caractères au plus`;
  return clean;
}

function findTask(id: number): Task {
  const task = tasks.find((t) => t.id === id);
  if (!task) throw 'Tâche introuvable';
  return task;
}

export const previewTasks = {
  list(): Task[] {
    return tasks
      .map((t) => ({ ...t }))
      .sort((a, b) =>
        a.done === null || b.done === null
          ? Number(a.done !== null) - Number(b.done !== null) || a.created - b.created
          : b.done - a.done,
      );
  },
  add(title: string): Task {
    const task = { id: nextTaskId++, title: cleanTitle(title), created: nowSec(), done: null };
    tasks.push(task);
    return { ...task };
  },
  setDone(id: number, done: boolean): void {
    const task = findTask(id);
    task.done = done ? (task.done ?? nowSec()) : null;
  },
  rename(id: number, title: string): void {
    findTask(id).title = cleanTitle(title);
  },
  remove(id: number): void {
    findTask(id);
    tasks = tasks.filter((t) => t.id !== id);
  },
  clearDone(): number {
    const before = tasks.length;
    tasks = tasks.filter((t) => t.done === null);
    return before - tasks.length;
  },
};

/* ---------- Dashboard and history ---------- */

let seed = 11;
function random(): number {
  seed = (seed * 9301 + 49297) % 233280;
  return seed / 233280;
}

function pickCategory(): CategoryId {
  return CATEGORY_ORDER[Math.min(3, Math.floor(random() * random() * 3.2))];
}

/** Today: quiet night, busy afternoon, "now" around 19 h. */
function dayBars(): Bucket[] {
  return Array.from({ length: 24 }, (_, hour) => {
    if (hour < 8) return { minutes: 0, category: null, future: false };
    if (hour > 19) return { minutes: 0, category: null, future: true };
    const shape = Math.max(0.08, Math.sin((Math.PI * (hour - 8)) / 15) * 0.9 + random() * 0.35 - 0.1);
    return { minutes: Math.min(1, shape) * 52, category: pickCategory(), future: false };
  });
}

function dayList(count: number, perDay: number): Bucket[] {
  return Array.from({ length: count }, () => ({
    minutes: (0.35 + random() * 0.6) * perDay,
    category: pickCategory(),
    future: false,
  }));
}

/** Stable ids, so an app keeps its identity from one period to another. */
const IDS = new Map<string, number>();

function top(entries: [string, CategoryId, number][]): TopApp[] {
  return entries.map(([name, category, minutes]) => {
    if (!IDS.has(name)) IDS.set(name, IDS.size + 1);
    const kind = name.includes('.') ? 'site' : 'app';
    return { id: IDS.get(name)!, name, kind, category, minutes, icon: null };
  });
}

const HEATMAP = Array.from({ length: 7 }, (_, day) =>
  Array.from({ length: 24 }, (_, hour) => {
    if (hour < 8) return 0;
    const busy = hour > 9 && hour < 18 ? random() * 1.25 : random() * (day > 4 ? 1.1 : 0.6);
    return Math.min(4, Math.floor(busy * 4));
  }),
);

const PREVIEW: Record<Period, Omit<Dashboard, 'goalMinutes' | 'goalCountedMinutes'>> = {
  day: {
    totalMinutes: 252,
    previousMinutes: 270,
    byCategory: { work: 112, social: 75, video: 54, other: 11 },
    rhythmLabel: 'par heure',
    axis: ['0 h', '6 h', '12 h', '18 h', '23 h'],
    rhythm: dayBars(),
    top: top([
      ['youtube.com', 'video', 70],
      ['tiktok.com', 'social', 48],
      ['Visual Studio Code', 'work', 35],
      ['Notion', 'work', 29],
      ['Discord', 'social', 21],
    ]),
    longestMinutes: 52,
    switches: 64,
    appsUsed: 9,
    heatmap: HEATMAP,
  },
  week: {
    totalMinutes: 1780,
    previousMinutes: 1845,
    byCategory: { work: 820, social: 540, video: 330, other: 90 },
    rhythmLabel: 'par jour',
    axis: ['Lun', 'Mar', 'Mer', 'Jeu', 'Ven', 'Sam', 'Dim'],
    rhythm: dayList(7, 300),
    top: top([
      ['youtube.com', 'video', 415],
      ['Visual Studio Code', 'work', 380],
      ['tiktok.com', 'social', 302],
      ['Notion', 'work', 240],
      ['Discord', 'social', 150],
    ]),
    longestMinutes: 96,
    switches: 410,
    appsUsed: 17,
    heatmap: HEATMAP,
  },
  month: {
    totalMinutes: 7140,
    previousMinutes: 7340,
    byCategory: { work: 3300, social: 2280, video: 1260, other: 300 },
    rhythmLabel: 'par jour',
    axis: ['1', '8', '15', '22', '30'],
    rhythm: dayList(30, 280),
    top: top([
      ['Visual Studio Code', 'work', 1620],
      ['youtube.com', 'video', 1490],
      ['tiktok.com', 'social', 1210],
      ['Notion', 'work', 980],
      ['Discord', 'social', 640],
    ]),
    longestMinutes: 131,
    switches: 1702,
    appsUsed: 31,
    heatmap: HEATMAP,
  },
};

/** The history page lists more than the top five. */
const EXTRA: Record<Period, [string, CategoryId, number][]> = {
  day: [
    ['Firefox', 'other', 12],
    ['github.com', 'work', 9],
    ['Explorateur de fichiers', 'other', 6],
    ['instagram.com', 'social', 4],
  ],
  week: [
    ['Firefox', 'other', 64],
    ['github.com', 'work', 58],
    ['instagram.com', 'social', 41],
    ['Explorateur de fichiers', 'other', 33],
  ],
  month: [
    ['Firefox', 'other', 250],
    ['github.com', 'work', 236],
    ['instagram.com', 'social', 180],
    ['Explorateur de fichiers', 'other', 140],
  ],
};

const USAGE: Record<Period, Usage> = {
  day: { totalMinutes: PREVIEW.day.totalMinutes, items: [...PREVIEW.day.top, ...top(EXTRA.day)] },
  week: { totalMinutes: PREVIEW.week.totalMinutes, items: [...PREVIEW.week.top, ...top(EXTRA.week)] },
  month: { totalMinutes: PREVIEW.month.totalMinutes, items: [...PREVIEW.month.top, ...top(EXTRA.month)] },
};

export function mockDashboard(period: Period): Dashboard {
  const dash = structuredClone(PREVIEW[period]);
  const counted = Object.entries(dash.byCategory)
    .filter(([id]) => previewActivities.list().find((a) => a.id === id)?.inGoal ?? true)
    .reduce((sum, [, minutes]) => sum + minutes, 0);
  return { ...dash, goalMinutes: goal > 0 ? goal : null, goalCountedMinutes: counted };
}

/* ---------- "Évolution" (preview): made-up but steady figures ---------- */

export function mockTimeline(unit: TimeUnit, end: number | null, count: number): Timeline {
  const now = Math.floor(Date.now() / 1000);
  const last = stepNumber(unit, end !== null && end < now ? end : now);
  const edges = Array.from({ length: count + 1 }, (_, i) => stepStart(unit, last - count + 1 + i));
  const first = now - 400 * 86_400;
  const list = previewActivities.list();
  const activities = list.map((activity) => ({ id: activity.id, seconds: [] as number[] }));
  for (let i = 0; i < count; i++) {
    const n = stepNumber(unit, edges[i]);
    // Slow swings: one app for a while in the seconds view, busy afternoons in the hours one…
    const slow = n / (unit === 'second' ? 40 : unit === 'minute' ? 14 : 3.2);
    const wave = 0.55 + 0.3 * Math.sin(slow) + 0.15 * Math.sin(slow * 2.3);
    const base = unit === 'second' ? 1.4 : unit === 'minute' ? 0.95 : unit === 'hour' ? 0.5 : 0.2;
    // Only the part of the step already gone by (the current one is still filling up).
    const elapsed = Math.max(0, Math.min(edges[i + 1], now) - edges[i]);
    const onScreen = Math.round(elapsed * Math.max(0, Math.min(1, base * wave)));
    // Split between the activities, whole seconds only (largest remainders first).
    const weights = list.map((_, k) => 0.2 + Math.sin(slow * 0.7 + k * 1.9) ** 2);
    const sum = weights.reduce((a, b) => a + b, 0);
    const exact = weights.map((w) => (onScreen * w) / sum);
    const whole = exact.map(Math.floor);
    let left = onScreen - whole.reduce((a, b) => a + b, 0);
    const order = exact.map((x, k) => [x - Math.floor(x), k] as const).sort((a, b) => b[0] - a[0]);
    for (const [, k] of order) {
      if (left-- <= 0) break;
      whole[k] += 1;
    }
    whole.forEach((seconds, k) => activities[k].seconds.push(seconds));
  }
  const total = edges.slice(0, -1).map((_, i) => activities.reduce((sum, a) => sum + a.seconds[i], 0));
  const counted = edges
    .slice(0, -1)
    .map((_, i) => activities.reduce((sum, a, k) => sum + (list[k].inGoal ? a.seconds[i] : 0), 0));
  return { edges, activities, total, counted, now, first, hasEarlier: first < edges[0] };
}

/* ---------- Activities (preview) ---------- */

let activityList: Activity[] = [
  { id: 'work', name: null, color: null, inGoal: false, builtin: true },
  { id: 'social', name: null, color: null, inGoal: true, builtin: true },
  { id: 'video', name: null, color: null, inGoal: true, builtin: true },
  { id: 'other', name: null, color: null, inGoal: true, builtin: true },
];
let nextActivity = 1;

export const previewActivities = {
  list: (): Activity[] => activityList.map((a) => ({ ...a })),
  save(input: { id?: string; name?: string; color?: string; inGoal: boolean }): Activity {
    const existing = activityList.find((a) => a.id === input.id);
    if (existing?.builtin) {
      existing.inGoal = input.inGoal;
      return { ...existing };
    }
    const name = (input.name ?? '').split(/\s+/).filter(Boolean).join(' ');
    if (!name) throw 'Donne un nom à cette activité';
    if (activityList.some((a) => a.id !== input.id && a.name?.toLowerCase() === name.toLowerCase())) {
      throw 'Une activité porte déjà ce nom';
    }
    if (existing) {
      Object.assign(existing, { name, color: input.color ?? existing.color, inGoal: input.inGoal });
      return { ...existing };
    }
    const created: Activity = { id: `c${nextActivity++}`, name, color: input.color ?? '#ff9f0a', inGoal: input.inGoal, builtin: false };
    activityList.push(created);
    return { ...created };
  },
  remove(id: string): void {
    if (id === 'other') throw "« Autre » reste toujours : c'est là que vont les logiciels et sites sans activité";
    activityList = activityList.filter((a) => a.id !== id);
    for (const list of [...Object.values(PREVIEW).map((d) => d.top), ...Object.values(USAGE).map((u) => u.items)]) {
      for (const item of list) if (item.category === id) item.category = 'other';
    }
  },
  restore(): number {
    const defaults: Activity[] = [
      { id: 'work', name: null, color: null, inGoal: false, builtin: true },
      { id: 'social', name: null, color: null, inGoal: true, builtin: true },
      { id: 'video', name: null, color: null, inGoal: true, builtin: true },
      { id: 'other', name: null, color: null, inGoal: true, builtin: true },
    ];
    const missing = defaults.filter((d) => !activityList.some((a) => a.id === d.id));
    activityList = [...defaults.map((d) => activityList.find((a) => a.id === d.id) ?? d), ...activityList.filter((a) => !a.builtin)];
    return missing.length;
  },
};

/* ---------- Daily goal and weekly summary (preview) ---------- */

let goal = 240;

export const previewGoal = {
  get: (): number => goal,
  set(minutes: number): void {
    goal = Math.max(0, Math.min(24 * 60, Math.round(minutes)));
  },
};

/** This week runs until Wednesday; the previous ones are over. */
export function mockWeek(weeksAgo: number): WeekSummary {
  const monday = new Date();
  monday.setHours(0, 0, 0, 0);
  monday.setDate(monday.getDate() - ((monday.getDay() + 6) % 7) - 7 * weeksAgo);
  const finished = weeksAgo > 0;
  const minutes = [312, 268, 251, 290, 205, 340, 180].map((m) => m - weeksAgo * 12);
  const days = minutes.map((m, i) => {
    const future = !finished && i > 2;
    const over = finished || i < 2;
    const minutes = future ? 0 : i === 2 && !finished ? 140 : m;
    const shares = [0.42 - i * 0.03, 0.25 + i * 0.02, 0.2, 0.13 + i * 0.01];
    return {
      minutes,
      future,
      goalMet: goal > 0 && over ? m <= goal : null,
      byCategory: Object.fromEntries(CATEGORY_ORDER.map((id, k) => [id, minutes * shares[k]])),
    };
  });
  const total = days.reduce((sum, d) => sum + d.minutes, 0);
  const elapsed = days.filter((d) => !d.future).length;
  return {
    start: Math.floor(monday.getTime() / 1000),
    finished,
    totalMinutes: total,
    previousMinutes: total * 1.09,
    averageMinutes: total / elapsed,
    days,
    byCategory: { work: total * 0.46, social: total * 0.3, video: total * 0.19, other: total * 0.05 },
    top: top([
      ['youtube.com', 'video', total * 0.22],
      ['Visual Studio Code', 'work', total * 0.2],
      ['tiktok.com', 'social', total * 0.16],
    ]),
    focusSessions: finished ? 9 : 4,
    focusMinutes: finished ? 225 : 100,
    tasksDone: finished ? 12 : 5,
    goalMinutes: goal > 0 ? goal : null,
    goalDays: days.filter((d) => d.goalMet).length,
    daysOver: days.filter((d) => d.goalMet !== null).length,
    hasEarlier: weeksAgo < 3,
  };
}

export function mockUsage(period: Period): Usage {
  return structuredClone(USAGE[period]);
}

/** Preview only: remember a category change so the screens reflect it. */
export function setMockCategory(id: number, category: CategoryId): void {
  for (const list of [...Object.values(PREVIEW).map((d) => d.top), ...Object.values(USAGE).map((u) => u.items)]) {
    for (const item of list) if (item.id === id) item.category = category;
  }
}
