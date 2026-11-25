import { backOut, cubicOut } from 'svelte/easing';

/** Sheets rise with a slight overshoot… */
export function sheetIn(_node: Element) {
  return {
    duration: 550,
    easing: backOut,
    css: (t: number) =>
      `transform: translateY(${(1 - t) * 30}px) scale(${0.94 + 0.06 * t}); opacity: ${Math.min(1, t * 2)}`,
  };
}

/** …and leave with a quick fade. */
export function sheetOut(_node: Element) {
  return {
    duration: 200,
    easing: cubicOut,
    css: (t: number) => `transform: scale(${0.96 + 0.04 * t}); opacity: ${t}`,
  };
}
