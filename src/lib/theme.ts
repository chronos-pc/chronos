/*
 * Color styles. Each one is a set of CSS variables in src/styles/themes.css, applied with
 * `data-theme` on <html> (and on the small previews of the settings page).
 */

import { setWindowBackground } from './window';

export type ThemeId = 'aurore' | 'mono' | 'ocean' | 'crepuscule' | 'foret' | 'epure' | 'epure-sombre';

export const THEMES: { id: ThemeId; name: string }[] = [
  { id: 'aurore', name: 'Aurore' },
  { id: 'mono', name: 'Noir & blanc' },
  { id: 'ocean', name: 'Océan' },
  { id: 'crepuscule', name: 'Crépuscule' },
  { id: 'foret', name: 'Forêt' },
  { id: 'epure', name: 'Épure' },
  { id: 'epure-sombre', name: 'Épure sombre' },
];

export const DEFAULT_THEME: ThemeId = 'aurore';
const STORAGE_KEY = 'theme';

/** The window's own color under the page, when not the dark one of tauri.conf.json. */
const WINDOW_COLORS: Partial<Record<ThemeId, string>> = { epure: '#ffffff', 'epure-sombre': '#121212' };

function isTheme(value: unknown): value is ThemeId {
  return THEMES.some((theme) => theme.id === value);
}

/** The style chosen last time, or the default one. */
export function savedTheme(): ThemeId {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (isTheme(saved)) return saved;
  } catch {
    /* storage unavailable: default style */
  }
  return DEFAULT_THEME;
}

export function saveTheme(id: ThemeId): void {
  try {
    localStorage.setItem(STORAGE_KEY, id);
  } catch {
    /* storage unavailable: the choice lasts until the app closes */
  }
}

/** Shows a style; `animate` cross-fades the whole window (unless motion is reduced). */
export function applyTheme(id: ThemeId, animate = false): void {
  const root = document.documentElement;
  const change = () => {
    root.dataset.theme = id;
  };
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (animate && !reduced && 'startViewTransition' in document) document.startViewTransition(change);
  else change();
  // The window itself opens dark (tauri.conf.json); the Épure styles want their own color.
  // Not for the notification cards: their window stays transparent.
  if (location.hash !== '#notice') {
    setWindowBackground(WINDOW_COLORS[id] ?? '#07070a').catch(console.error);
  }
}
