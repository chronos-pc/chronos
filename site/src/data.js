/*
 * The "typical day" drawn by the curve in the first section: minutes of screen per half
 * hour slot, from 8:00 to midnight (33 values, 60 = a full hour). Made-up example data.
 */
export const DAY = {
  start: 8,
  end: 24,
  max: 60,
  values: [
    6, 10, 8, 14, 12, 22, 18, 26, 34, 41, 47, 30, 18, 22, 15, 20, 26, 21, 33, 44, 52, 39, 28, 24, 31, 27, 35,
    41, 50, 36, 29, 17, 9,
  ],
};

/** Peaks named on the chart: `index` is the slot in DAY.values. */
export const CALLOUTS = [
  { index: 10, hour: '13 h', app: 'TikTok', time: '47 min', icon: 'note', color: '#ff6fae', tile: '#4b1528' },
  { index: 20, hour: '18 h', app: 'YouTube', time: '52 min', icon: 'play', color: '#a88bff', tile: '#2a1f4f' },
  { index: 28, hour: '22 h', app: 'Instagram', time: '50 min', icon: 'cam', color: '#ff6fae', tile: '#4b1528' },
];

/** Hour marks under the chart. */
export const HOURS = [8, 12, 16, 20, 24];

/** Colors of the curve from the top of the page (0) to the bottom (1). */
export const CURVE_STOPS = [
  [0, '#dcd4ff'],
  [0.08, '#c56bff'],
  [0.18, '#ff6fae'],
  [0.3, '#ff8fc0'],
  [0.42, '#a88bff'],
  [0.62, '#5ee6c0'],
  [0.82, '#9fe8ff'],
  [1, '#c9a8ff'],
];
