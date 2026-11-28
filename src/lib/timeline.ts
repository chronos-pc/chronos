/*
 * The "Évolution" chart's time axis. Steps of a second to a year on the local calendar,
 * cut like src-tauri/src/stats.rs, are numbered so that a step keeps its number whatever
 * window is loaded: the zoom and the sliders work on these numbers. Also the drawing
 * helpers: smooth curves, round value ticks, time labels that don't overlap.
 */
import type { TimeUnit } from './types';

/** Steps shown when the tab opens and after "Vue d'origine". */
export const DEFAULT_STEPS: Record<TimeUnit, number> = { second: 120, minute: 120, hour: 48, day: 31, week: 26, month: 12, year: 6 };
/** Steps loaded at once: how far the zoom and the time slider reach (‹ › load the next ones). */
export const SPAN_STEPS: Record<TimeUnit, number> = { second: 1800, minute: 1440, hour: 336, day: 366, week: 157, month: 120, year: 30 };
/** Fewest steps on screen, fully zoomed in. */
export const MIN_STEPS = 4;

/** Local time minus UTC, in seconds, at that moment. */
function offset(ts: number): number {
  return -new Date(ts * 1000).getTimezoneOffset() * 60;
}
/** Hours start on the local hour, which is off the UTC hour in time zones with half hours. */
const HOUR_SHIFT = (((-offset(Date.now() / 1000)) % 3600) + 3600) % 3600;

/** Days since 1 January 1970 on the local calendar. */
function localDay(ts: number): number {
  return Math.floor((ts + offset(ts)) / 86_400);
}

/** Number of the step holding `ts`: consecutive steps have consecutive numbers. */
export function stepNumber(unit: TimeUnit, ts: number): number {
  switch (unit) {
    case 'second':
      return Math.floor(ts);
    case 'minute':
      return Math.floor(ts / 60);
    case 'hour':
      return Math.floor((ts - HOUR_SHIFT) / 3600);
    case 'day':
      return localDay(ts);
    case 'week':
      return Math.floor((localDay(ts) + 3) / 7); // 5 January 1970 was a Monday
    case 'month': {
      const date = new Date(ts * 1000);
      return date.getFullYear() * 12 + date.getMonth();
    }
    case 'year':
      return new Date(ts * 1000).getFullYear();
  }
}

/** Start (unix seconds) of the step numbered `n`. */
export function stepStart(unit: TimeUnit, n: number): number {
  const at = (date: Date) => Math.floor(date.getTime() / 1000);
  switch (unit) {
    case 'second':
      return n;
    case 'minute':
      return n * 60;
    case 'hour':
      return n * 3600 + HOUR_SHIFT;
    case 'day':
      return at(new Date(1970, 0, 1 + n));
    case 'week':
      return at(new Date(1970, 0, 7 * n - 2));
    case 'month':
      return at(new Date(Math.floor(n / 12), n - Math.floor(n / 12) * 12, 1));
    case 'year':
      return at(new Date(n, 0, 1));
  }
}

/* ---------- Time labels ---------- */

/** Room taken by one label of the time axis, in pixels. */
const LABEL_WIDTH: Record<TimeUnit, number> = { second: 70, minute: 54, hour: 52, day: 62, week: 62, month: 62, year: 46 };
/** Steps between two labels, closest first. */
const EVERY: Record<TimeUnit, number[]> = {
  second: [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800],
  minute: [1, 2, 5, 10, 15, 30, 60, 120, 180, 360, 720, 1440],
  hour: [1, 2, 3, 6, 12, 24, 48, 168],
  day: [1, 2, 7, 14, 30, 61, 91, 182, 365],
  week: [1, 2, 4, 13, 26, 52, 104],
  month: [1, 2, 3, 6, 12, 24, 60],
  year: [1, 2, 5, 10, 20, 50],
};

/** Steps between two labels so that `steps` steps over `width` pixels don't crowd. */
export function tickEvery(unit: TimeUnit, steps: number, width: number): number {
  const room = Math.max(2, Math.floor(width / LABEL_WIDTH[unit]));
  const list = EVERY[unit];
  return list.find((every) => steps / every <= room) ?? list[list.length - 1];
}

/** Whether the step `n` (starting at `ts`) gets a label: round times, Mondays, first days… */
export function isTick(unit: TimeUnit, ts: number, n: number, every: number): boolean {
  const date = new Date(ts * 1000);
  switch (unit) {
    case 'second':
      return (ts + offset(ts)) % every === 0;
    case 'minute':
      return ((ts + offset(ts)) / 60) % every === 0;
    case 'hour':
      if (every === 168) return date.getHours() === 0 && date.getDay() === 1;
      if (every >= 24) return date.getHours() === 0 && localDay(ts) % (every / 24) === 0;
      return date.getHours() % every === 0;
    case 'day':
      if (every >= 30) {
        const months = Math.round(every / 30.4);
        return date.getDate() === 1 && (date.getFullYear() * 12 + date.getMonth()) % months === 0;
      }
      return every >= 7 ? (n + 3) % every === 0 : n % every === 0;
    default:
      return n % every === 0;
  }
}

/* ---------- Values ---------- */

/** A round gap between value lines, about a quarter of `span`. */
export function niceStep(span: number): number {
  if (!(span > 0)) return 1;
  const raw = span / 4;
  const power = 10 ** Math.floor(Math.log10(raw));
  const n = raw / power;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * power;
}

/** Top of the value axis for values up to `max`: a round number above it. */
export function niceTop(max: number): number {
  const step = niceStep(max);
  return Math.max(step, Math.ceil(max / step - 1e-9) * step);
}

/** Decimals needed to write multiples of `step` (0.25 → 2). */
export function decimals(step: number): number {
  for (let digits = 0; digits < 7; digits++) {
    const scaled = step * 10 ** digits;
    if (Math.abs(scaled - Math.round(scaled)) < 1e-6) return digits;
  }
  return 6;
}

/* ---------- Drawing ---------- */

/** Smooth curve through the points that never overshoots them (monotone cubic). */
export function smooth(points: [number, number][]): string {
  const n = points.length;
  if (n === 0) return '';
  if (n === 1) return `M${points[0][0].toFixed(1)},${points[0][1].toFixed(1)}`;
  const slopes: number[] = [];
  for (let i = 0; i < n - 1; i++) {
    slopes.push((points[i + 1][1] - points[i][1]) / (points[i + 1][0] - points[i][0] || 1));
  }
  const tangents = points.map((_, i) =>
    i === 0 ? slopes[0] : i === n - 1 ? slopes[n - 2] : slopes[i - 1] * slopes[i] <= 0 ? 0 : (slopes[i - 1] + slopes[i]) / 2,
  );
  for (let i = 0; i < n - 1; i++) {
    if (slopes[i] === 0) {
      tangents[i] = 0;
      tangents[i + 1] = 0;
      continue;
    }
    const a = tangents[i] / slopes[i];
    const b = tangents[i + 1] / slopes[i];
    const s = a * a + b * b;
    if (s > 9) {
      const tau = 3 / Math.sqrt(s);
      tangents[i] = tau * a * slopes[i];
      tangents[i + 1] = tau * b * slopes[i];
    }
  }
  let d = `M${points[0][0].toFixed(1)},${points[0][1].toFixed(1)}`;
  for (let i = 0; i < n - 1; i++) {
    const [x0, y0] = points[i];
    const [x1, y1] = points[i + 1];
    const third = (x1 - x0) / 3;
    d += ` C${(x0 + third).toFixed(1)},${(y0 + tangents[i] * third).toFixed(1)} ${(x1 - third).toFixed(1)},${(y1 - tangents[i + 1] * third).toFixed(1)} ${x1.toFixed(1)},${y1.toFixed(1)}`;
  }
  return d;
}

/** `values` squeezed into `buckets` (the largest of each), for a small overview. */
export function squeeze(values: number[], buckets: number): number[] {
  if (values.length <= buckets) return values;
  return Array.from({ length: buckets }, (_, b) => {
    const from = Math.floor((b * values.length) / buckets);
    const to = Math.max(from + 1, Math.floor(((b + 1) * values.length) / buckets));
    let top = 0;
    for (let i = from; i < to; i++) top = Math.max(top, values[i]);
    return top;
  });
}
