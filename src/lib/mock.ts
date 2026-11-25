/*
 * Example data for the browser preview (npm run dev), where there is no tracker
 * and nothing to block. Fixed seed: the screens look the same on every reload.
 */
import { CATEGORY_ORDER, type CategoryId } from './categories';
import type {
  BlockCandidate,
  BlockingOverview,
  BlockRule,
  Bucket,
  Dashboard,
  Period,
  RuleInput,
  Task,
  TopApp,
  Usage,
} from './types';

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

type StoredRule = Pick<BlockRule, 'id' | 'appId' | 'mode' | 'startMin' | 'endMin' | 'days' | 'quotaMin' | 'enabled'> & {
  snoozeUntil: number;
};

let rules: StoredRule[] = [
  { id: 1, appId: 104, mode: 'always', startMin: 0, endMin: 0, days: 127, quotaMin: 0, enabled: true, snoozeUntil: 0 },
  { id: 2, appId: 102, mode: 'schedule', startMin: 9 * 60, endMin: 18 * 60, days: 31, quotaMin: 0, enabled: true, snoozeUntil: 0 },
  { id: 3, appId: 103, mode: 'quota', startMin: 0, endMin: 0, days: 127, quotaMin: 30, enabled: true, snoozeUntil: 0 },
  { id: 4, appId: 105, mode: 'schedule', startMin: 21 * 60, endMin: 7 * 60, days: 127, quotaMin: 0, enabled: false, snoozeUntil: 0 },
];
let nextId = 5;
let focusUntil = 0;
const USED_TODAY: Record<number, number> = { 103: 12, 102: 48, 104: 0, 105: 0 };

const nowSec = () => Math.floor(Date.now() / 1000);
function clockOf(minute: number): string {
  const m = ((minute % 1440) + 1440) % 1440;
  return m % 60 ? `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}` : `${Math.floor(m / 60)} h`;
}

function view(rule: StoredRule): BlockRule {
  const target = CANDIDATES.find((c) => c.id === rule.appId)!;
  const now = new Date();
  const minute = now.getHours() * 60 + now.getMinutes();
  const todayBit = 1 << ((now.getDay() + 6) % 7);
  let reason: string | null = null;
  if (rule.snoozeUntil > nowSec()) reason = null;
  else if (focusUntil > nowSec()) reason = `Mode Focus jusqu'à ${clockOf(Math.round((focusUntil - nowSec()) / 60) + minute)}`;
  else if (rule.enabled && rule.mode === 'always') reason = 'En pause toute la journée';
  else if (rule.enabled && rule.mode === 'quota' && (USED_TODAY[rule.appId] ?? 0) >= rule.quotaMin)
    reason = `Quota de ${rule.quotaMin} min atteint pour aujourd'hui`;
  else if (rule.enabled && rule.mode === 'schedule' && rule.days & todayBit) {
    const inside =
      rule.startMin < rule.endMin
        ? minute >= rule.startMin && minute < rule.endMin
        : minute >= rule.startMin || minute < rule.endMin;
    if (inside) reason = `En pause jusqu'à ${clockOf(rule.endMin)}`;
  }
  return {
    ...rule,
    name: target.name,
    kind: target.kind,
    category: target.category,
    icon: target.icon,
    usedMinutes: USED_TODAY[rule.appId] ?? 0,
    active: reason !== null,
    reason,
    until: null,
    snoozedUntil: rule.snoozeUntil > nowSec() ? rule.snoozeUntil : null,
  };
}

export const preview = {
  overview(): BlockingOverview {
    return { rules: rules.map(view), focusUntil: focusUntil > nowSec() ? focusUntil : null };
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
    const fields = { mode: input.mode, startMin: input.startMin, endMin: input.endMin, days: input.days, quotaMin: input.quotaMin };
    if (existing) {
      Object.assign(existing, fields, { enabled: true, snoozeUntil: 0 });
      return existing.id;
    }
    rules.push({ id: nextId, appId: appId!, ...fields, enabled: true, snoozeUntil: 0 });
    return nextId++;
  },
  remove(id: number): void {
    rules = rules.filter((r) => r.id !== id);
  },
  setEnabled(id: number, enabled: boolean): void {
    const rule = rules.find((r) => r.id === id);
    if (rule) Object.assign(rule, { enabled, snoozeUntil: 0 });
  },
  snooze(id: number, minutes: number): void {
    const rule = rules.find((r) => r.id === id);
    if (rule) rule.snoozeUntil = nowSec() + minutes * 60;
  },
  startFocus(minutes: number): number {
    focusUntil = nowSec() + minutes * 60;
    return focusUntil;
  },
  stopFocus(): void {
    focusUntil = 0;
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

const PREVIEW: Record<Period, Dashboard> = {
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
  return structuredClone(PREVIEW[period]);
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
