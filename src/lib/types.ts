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

/** Comparison with the previous period, as shown under the total. */
export interface Delta {
  text: string;
  /** Less screen time than before. */
  good: boolean;
  title: string;
}
