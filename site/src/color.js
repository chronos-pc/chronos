/*
 * Colors: mixing in OKLab (the app mixes its logo colors with `color-mix(in oklch, …)`,
 * OKLab gives the same smooth result here), and the curve's color ramp.
 */

const toLinear = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const toSrgb = (c) => (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);
const clamp01 = (v) => Math.min(1, Math.max(0, v));

/** '#rrggbb' → linear [r, g, b]. */
export function linear(hex) {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => toLinear(v / 255));
}

function toOklab([r, g, b]) {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

function fromOklab([L, a, b]) {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    clamp01(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
    clamp01(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
    clamp01(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
  ];
}

/** Mix two '#rrggbb' colors (t = 0 → a, 1 → b); returns linear [r, g, b]. */
export function mix(a, b, t) {
  const A = toOklab(linear(a));
  const B = toOklab(linear(b));
  return fromOklab(A.map((v, i) => v + (B[i] - v) * t));
}

/** Linear [r, g, b] → CSS color. */
export function css([r, g, b], alpha = 1) {
  const c = [r, g, b].map((v) => Math.round(toSrgb(v) * 255));
  return alpha === 1 ? `rgb(${c.join(' ')})` : `rgb(${c.join(' ')} / ${alpha})`;
}

/** A ramp along stops [[position 0..1, '#hex'], …]; returns linear [r, g, b]. */
export function ramp(stops, f) {
  if (f <= stops[0][0]) return linear(stops[0][1]);
  for (let i = 0; i < stops.length - 1; i++) {
    const [p0, c0] = stops[i];
    const [p1, c1] = stops[i + 1];
    if (f <= p1) return mix(c0, c1, (f - p0) / (p1 - p0));
  }
  return linear(stops[stops.length - 1][1]);
}
