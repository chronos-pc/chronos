/*
 * The Chronos logo: a dark glass tile, a ring open at the bottom left whose color runs
 * from dim to bright to the style's colors, with a soft glow, and a check mark.
 * One geometry for the logo in the app (AppLogo.svelte, colored by the chosen style) and
 * for the Windows icons (scripts/make-icon.ts writes src/assets/app-icon.svg, in black and
 * white). Coordinates on a 1024 × 1024 square.
 */

export const SIZE = 1024;
export const TILE = { x: 48, y: 48, size: 928, radius: 216 };
export const RING = { cx: 512, cy: 528, r: 292, stroke: 50 };
/** The ring starts here (degrees, clockwise from 12 o'clock) and runs this far. */
const START = 232;
const SWEEP = 300;
/** Pieces of the ring, each in its own color: enough for a smooth gradient. */
const PIECES = 72;

export const CHECK = 'M 386 508 L 472 592 L 640 412';
export const CHECK_STROKE = 46;

export interface Piece {
  d: string;
  /** Position along the ring, 0 (start) to 1 (end). */
  at: number;
}

function point(angle: number): [number, number] {
  const rad = ((angle - 90) * Math.PI) / 180;
  return [RING.cx + RING.r * Math.cos(rad), RING.cy + RING.r * Math.sin(rad)];
}

/** The ring as short arcs, drawn in order (each overlaps the previous: no seams). */
export function ringPieces(): Piece[] {
  const pieces: Piece[] = [];
  for (let i = 0; i < PIECES; i++) {
    const from = START + (SWEEP * i) / PIECES;
    const to = START + (SWEEP * (i + 1)) / PIECES + (i < PIECES - 1 ? 0.6 : 0);
    const [x1, y1] = point(from);
    const [x2, y2] = point(to);
    pieces.push({
      d: `M ${x1.toFixed(2)} ${y1.toFixed(2)} A ${RING.r} ${RING.r} 0 0 1 ${x2.toFixed(2)} ${y2.toFixed(2)}`,
      at: (i + 0.5) / PIECES,
    });
  }
  return pieces;
}

/**
 * Where each of the four colors sits along the ring: dim at the start (bottom left),
 * bright at the top, then the style's two colors down the right side to the end.
 */
export const STOPS = [0, 0.38, 0.68, 1] as const;

/** The two stops around `at`, and how far between them. */
export function between(at: number): { from: number; to: number; mix: number } {
  for (let i = 0; i < STOPS.length - 1; i++) {
    if (at <= STOPS[i + 1]) {
      return { from: i, to: i + 1, mix: (at - STOPS[i]) / (STOPS[i + 1] - STOPS[i]) };
    }
  }
  return { from: STOPS.length - 2, to: STOPS.length - 1, mix: 1 };
}
