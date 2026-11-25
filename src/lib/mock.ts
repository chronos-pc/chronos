/*
 * Example data for the browser preview (npm run dev), where there is no tracker,
 * and the demo block rules until blocking exists (roadmap step 4).
 * Fixed seed: the screens look the same on every reload.
 */
import { CATEGORY_ORDER, type CategoryId } from './categories';
import type { IconName } from './icons';
import type { Bucket, Dashboard, Period, TopApp, Usage } from './types';

export interface BlockRule {
  id: string;
  name: string;
  icon: IconName;
  category: CategoryId;
  rule: string;
  enabled: boolean;
}

export const BLOCK_RULES: BlockRule[] = [
  { id: 'instagram', name: 'instagram.com', icon: 'cam', category: 'social', rule: 'Site · toute la journée', enabled: true },
  { id: 'tiktok', name: 'tiktok.com', icon: 'note', category: 'social', rule: 'Site · 9 h → 18 h', enabled: true },
  { id: 'discord', name: 'Discord', icon: 'chat', category: 'social', rule: 'Logiciel · 30 min par jour', enabled: false },
  { id: 'steam', name: 'Steam', icon: 'game', category: 'other', rule: 'Logiciel · le soir seulement', enabled: false },
];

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
