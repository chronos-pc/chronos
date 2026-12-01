import type { CategoryId } from './categories.svelte';

export type Period = 'day' | 'week' | 'month';

/** One bar of the rhythm chart: an hour of today, or a day of the week or month. */
export interface Bucket {
  minutes: number;
  /** Category with the most time in this bar. */
  category: CategoryId | null;
  /** Still to come. */
  future: boolean;
}

/** An app or a website, with the time spent on it. */
export interface TopApp {
  id: number;
  name: string;
  kind: 'app' | 'site';
  category: CategoryId;
  minutes: number;
  /** PNG data URL of the app's icon, when Windows provides one. */
  icon: string | null;
}

/** What the `get_dashboard` command returns (see src-tauri/src/stats.rs). */
export interface Dashboard {
  totalMinutes: number;
  /** Same stretch of the previous period (yesterday up to the same hour…). */
  previousMinutes: number;
  byCategory: Record<CategoryId, number>;
  rhythmLabel: string;
  axis: string[];
  rhythm: Bucket[];
  top: TopApp[];
  longestMinutes: number;
  switches: number;
  appsUsed: number;
  /** This week: 7 days × 24 hours, levels 0 (nothing) to 4 (busy hour). */
  heatmap: number[][];
  /** Daily goal (minutes of screen time a day), if one is set. */
  goalMinutes: number | null;
  /** Today's time that counts toward the goal (the activities chosen for it). */
  goalCountedMinutes: number;
}

/** What the `get_usage` command returns: everything used in a period. */
export interface Usage {
  totalMinutes: number;
  items: TopApp[];
}

export type TrackerState = 'starting' | 'active' | 'idle' | 'locked';

export interface TrackerStatus {
  state: TrackerState;
  /** App or website being counted right now. */
  app: string | null;
}

/** `remind` never pauses: a reminder comes every `quotaMin` minutes in a row on the target. */
export type BlockMode = 'always' | 'schedule' | 'quota' | 'remind';

/** A time slot of a schedule, in minutes after midnight (end before start spans midnight). */
export interface Slot {
  startMin: number;
  endMin: number;
}

/** A block rule, as `get_blocking` returns it (see src-tauri/src/blocking.rs). */
export interface BlockRule {
  id: number;
  appId: number;
  name: string;
  kind: 'app' | 'site';
  category: CategoryId;
  icon: string | null;
  mode: BlockMode;
  /** Schedule, in minutes after midnight; end before start spans midnight. */
  startMin: number;
  endMin: number;
  /** More slots of the same schedule. */
  moreSlots: Slot[];
  /** Monday = 1, Tuesday = 2, … Sunday = 64. */
  days: number;
  quotaMin: number;
  enabled: boolean;
  usedMinutes: number;
  /** Paused right now. */
  active: boolean;
  reason: string | null;
  /** When the pause ends (unix seconds). */
  until: number | null;
  /** Lifted by the user until then (unix seconds). */
  snoozedUntil: number | null;
  /** Minutes to wait before an unblock or a switch-off takes effect (0, 1, 5 or 10). */
  unlockWaitMin: number;
  /** An unblock asked, starting then (unix seconds). */
  unlockAt: number | null;
  /** A switch-off asked, happening then (unix seconds). */
  disableAt: number | null;
  /** A lower level asked: the wait it brings, and when (unix seconds). */
  waitLowerTo: number | null;
  waitLowerAt: number | null;
}

export interface BlockingOverview {
  rules: BlockRule[];
  /** End of the Focus session (unix seconds), if one is running. */
  focusUntil: number | null;
  /** The task worked on during this Focus session. */
  focusTask: { id: number; title: string } | null;
  /** End of the break after a Focus session on a task (unix seconds). */
  breakUntil: number | null;
}

/** Something that can be blocked, in the "Ajouter" sheet. */
export interface BlockCandidate {
  /** An app or website already seen… */
  id: number | null;
  /** …or a program installed on the PC but never opened (its identity). */
  key: string | null;
  name: string;
  kind: 'app' | 'site';
  category: CategoryId;
  icon: string | null;
  /** Time spent over the last 30 days. */
  minutes: number;
  hasRule: boolean;
}

/** What the rule sheet saves: a known app or website, an installed program, or a typed domain. */
export interface RuleInput {
  appId?: number;
  appKey?: string;
  domain?: string;
  mode: BlockMode;
  startMin: number;
  endMin: number;
  /** More slots of a schedule (6 in all at most). */
  moreSlots?: Slot[];
  days: number;
  quotaMin: number;
  /** Minutes to wait before lifting it: 0, 1, 5 or 10. */
  unlockWaitMin: number;
}

/** A task of the "Tâches" page (see src-tauri/src/tasks.rs). */
export interface Task {
  id: number;
  title: string;
  /** When it was added (unix seconds). */
  created: number;
  /** When it was validated (unix seconds), null while it is to do. */
  done: number | null;
}

/** Sent by the app when it closed a paused program. */
export interface AppBlocked {
  ruleId: number;
  name: string;
  category: CategoryId;
  icon: string | null;
  reason: string;
  until: number | null;
  /** Minutes to wait before "Débloquer" takes effect. */
  waitMin: number;
  /** An unblock asked, starting then (unix seconds). */
  unlockAt: number | null;
}

/** When an unblock starts and ends (unix seconds). */
export interface Unlock {
  from: number;
  until: number;
}

/** Comparison with the previous period, as shown under the total. */
export interface Delta {
  text: string;
  /** Less screen time than before. */
  good: boolean;
  title: string;
}

/** One day of the weekly summary. */
export interface DayTotal {
  minutes: number;
  future: boolean;
  /** Under the daily goal; null without a goal or while the day is not over. */
  goalMet: boolean | null;
  /** Minutes per activity, for the bar split by color. */
  byCategory: Record<CategoryId, number>;
}

/** "Bilan de la semaine" (see src-tauri/src/stats.rs). */
export interface WeekSummary {
  /** Monday 00:00 (unix seconds). */
  start: number;
  finished: boolean;
  totalMinutes: number;
  /** The previous week, over the same stretch when this one is not over. */
  previousMinutes: number;
  averageMinutes: number;
  days: DayTotal[];
  byCategory: Record<CategoryId, number>;
  top: TopApp[];
  focusSessions: number;
  focusMinutes: number;
  tasksDone: number;
  goalMinutes: number | null;
  goalDays: number;
  daysOver: number;
  hasEarlier: boolean;
}

/** Step of the "Évolution" chart's time axis. */
export type TimeUnit = 'second' | 'minute' | 'hour' | 'day' | 'week' | 'month' | 'year';

/** The "Évolution" chart (see src-tauri/src/stats.rs, `timeline`). */
export interface Timeline {
  /** Start of each step, then the end of the last one (unix seconds). */
  edges: number[];
  activities: { id: string; seconds: number[] }[];
  total: number[];
  /** Without the activities left out of the daily goal. */
  counted: number[];
  now: number;
  /** Start of the first session ever recorded. */
  first: number | null;
  hasEarlier: boolean;
}

/** Réglages → Mises à jour (see src-tauri/src/updates.rs). */
export interface UpdateInfo {
  current: string;
  /** A release page is set: updates can be checked. */
  configured: boolean;
  auto: boolean;
  /** Newer version found by the last check. */
  available: string | null;
  notes: string | null;
}

/** A browser's extension, for Réglages → Navigateurs (see src-tauri/src/bridge.rs). */
export interface BrowserLink {
  id: 'firefox' | 'chrome' | 'edge' | 'brave' | 'opera';
  name: string;
  /** Last news from its extension (unix seconds). */
  lastSeen: number | null;
  connected: boolean;
}

/** A card of the notification window (see src-tauri/src/notices.rs). */
export interface Notice {
  id: number;
  glyph: string;
  title: string;
  body: string;
  /** Icon of the app or website concerned. */
  image: string | null;
  /** The first one is the main button. */
  actions: { id: string; label: string }[];
  sound: string;
  /** Seconds before it hides by itself (0: until answered). */
  timeout: number;
}
