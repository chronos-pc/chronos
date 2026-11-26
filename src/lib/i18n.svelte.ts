/*
 * Interface language: French (the source text) or English.
 * `t('Texte en français', { name })` returns the text in the chosen language; the French
 * sentence is the key of src/lib/locales/en.ts, `{name}` parts are filled in. Reading
 * `locale.lang` inside `t` makes every text follow a change of language at once.
 * The Rust side learns the language too (`set_language`) for the notifications, the block
 * reasons and the tray menu.
 */
import { EN } from './locales/en';

export type Lang = 'fr' | 'en';

const STORAGE_KEY = 'lang';

function initial(): Lang {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === 'fr' || saved === 'en') return saved;
  } catch {
    /* storage unavailable */
  }
  // First launch: the language of Windows.
  return typeof navigator !== 'undefined' && navigator.language?.toLowerCase().startsWith('fr') ? 'fr' : 'en';
}

export const locale = $state({ lang: initial() });

/** Development only: texts asked in English that have no translation yet. */
export const missing = new Set<string>();

export function t(text: string, params?: Record<string, string | number>): string {
  let out = text;
  if (locale.lang === 'en') {
    const english = EN[text];
    if (english === undefined && import.meta.env?.DEV) missing.add(text);
    out = english ?? text;
  }
  return params ? out.replace(/\{(\w+)\}/g, (match, key: string) => (key in params ? String(params[key]) : match)) : out;
}

/** "1 tâche" / "3 tâches": `one` and `many` are French texts, `{n}` is the count. */
export function plural(n: number, one: string, many: string): string {
  return t(n === 1 || (locale.lang === 'fr' && n === 0) ? one : many, { n });
}

/** Locale for dates and times (Intl). */
export function dateLocale(): string {
  return locale.lang === 'en' ? 'en-US' : 'fr-FR';
}

async function tellApp(lang: Lang) {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('set_language', { lang }).catch(() => {});
}

export function setLang(lang: Lang): void {
  locale.lang = lang;
  try {
    localStorage.setItem(STORAGE_KEY, lang);
  } catch {
    /* the choice lasts until the app closes */
  }
  document.documentElement.lang = lang;
  void tellApp(lang);
}

/** At launch: apply the saved language and tell the app (it may not know it yet). */
export function applyLang(): void {
  document.documentElement.lang = locale.lang;
  void tellApp(locale.lang);
  // Another window (the notification card) follows a change made in Réglages.
  window.addEventListener('storage', (event) => {
    if (event.key === STORAGE_KEY && (event.newValue === 'fr' || event.newValue === 'en')) locale.lang = event.newValue;
  });
}
