import type { CategoryId } from './categories';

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

export type BlockMode = 'always' | 'schedule' | 'quota';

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
}

export interface BlockingOverview {
  rules: BlockRule[];
  /** End of the Focus session (unix seconds), if one is running. */
  focusUntil: number | null;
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
  days: number;
  quotaMin: number;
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
}

/** Comparison with the previous period, as shown under the total. */
export interface Delta {
  text: string;
  /** Less screen time than before. */
  good: boolean;
  title: string;
}
