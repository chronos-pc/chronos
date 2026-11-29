/*
 * Blocking levels: the wait before "Débloquer 5 min" or a switch-off takes effect (see
 * src-tauri/src/blocking.rs). While a rule with a wait is on, its level can go up at once,
 * or down one step after 5 minutes (10 minutes from the top level).
 */

export const LEVELS = [
  { wait: 0, hint: '(tout de suite)' },
  { wait: 1, hint: '(attendre 1 min)' },
  { wait: 5, hint: '(attendre 5 min)' },
  { wait: 10, hint: '(attendre 10 min)' },
] as const;

export const WAITS: number[] = LEVELS.map((level) => level.wait);

/** 0 → 1, 1 → 2, 5 → 3, 10 → 4. */
export function levelOf(wait: number): number {
  return Math.max(0, WAITS.indexOf(wait)) + 1;
}

/** The wait of the level just below, if any. */
export function waitBelow(wait: number): number | null {
  const index = WAITS.indexOf(wait);
  return index > 0 ? WAITS[index - 1] : null;
}

/** Minutes before a lower level takes effect: 10 from the top level, 5 otherwise. */
export function loweringWait(wait: number): number {
  return wait >= 10 ? 10 : 5;
}
