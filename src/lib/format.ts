import { dateLocale, locale, t } from './i18n.svelte';
import { clock } from './clock.svelte';
import { levelOf } from './levels';
import type { BlockRule, Delta, Period, Slot } from './types';

/** 252 → "4 h 12" ("4h 12" in English), 48 → "48 min", 120 → "2 h", 0.4 → "< 1 min". */
export function formatMinutes(value: number): string {
  if (value > 0 && value < 1) return '< 1 min';
  const minutes = Math.round(value);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  const h = locale.lang === 'en' ? 'h' : ' h';
  return rest ? `${hours}${h} ${String(rest).padStart(2, '0')}` : `${hours}${h}`;
}

/** 3599 → "59:59", 5400 → "1:30:00" */
export function formatClock(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  const ss = String(s).padStart(2, '0');
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
}

/** "Mardi 24 novembre" */
export function formatToday(date = new Date()): string {
  const text = new Intl.DateTimeFormat(dateLocale(), {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
  }).format(date);
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Minute of the day → "9 h", "18 h 30" ("9 AM", "6:30 PM" in English). */
export function formatTimeOfDay(minute: number): string {
  const h = Math.floor(minute / 60) % 24;
  const m = minute % 60;
  if (locale.lang === 'en') {
    const hour = ((h + 11) % 12) + 1;
    const half = h < 12 ? 'AM' : 'PM';
    return m ? `${hour}:${String(m).padStart(2, '0')} ${half}` : `${hour} ${half}`;
  }
  return m ? `${h} h ${String(m).padStart(2, '0')}` : `${h} h`;
}

/** Unix seconds → "18 h", "18 h 30" (local time). */
export function formatClockTime(unixSeconds: number): string {
  const date = new Date(unixSeconds * 1000);
  return formatTimeOfDay(date.getHours() * 60 + date.getMinutes());
}

/** Start of the local day of a moment (unix seconds). */
export function startOfDay(unixSeconds: number): number {
  const date = new Date(unixSeconds * 1000);
  date.setHours(0, 0, 0, 0);
  return Math.floor(date.getTime() / 1000);
}

/** When a task was done: "à 14 h 05" today, "hier", then "lun. 24 nov.". */
export function formatDoneAt(unixSeconds: number, now = Date.now() / 1000): string {
  const days = Math.round((startOfDay(now) - startOfDay(unixSeconds)) / 86_400);
  if (days <= 0) return t('à {time}', { time: formatClockTime(unixSeconds) });
  if (days === 1) return t('hier');
  return new Intl.DateTimeFormat(dateLocale(), { weekday: 'short', day: 'numeric', month: 'short' }).format(
    new Date(unixSeconds * 1000),
  );
}

const FRENCH_DAYS = ['lun', 'mar', 'mer', 'jeu', 'ven', 'sam', 'dim'];
const ENGLISH_DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/** Day initials, Monday first: L M M J V S D / M T W T F S S. */
export function dayLetters(): string[] {
  return locale.lang === 'en' ? ['M', 'T', 'W', 'T', 'F', 'S', 'S'] : ['L', 'M', 'M', 'J', 'V', 'S', 'D'];
}

/** Full day names, Monday first. */
export function dayLongNames(): string[] {
  return locale.lang === 'en'
    ? ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
    : ['Lundi', 'Mardi', 'Mercredi', 'Jeudi', 'Vendredi', 'Samedi', 'Dimanche'];
}

/** An hour of the day as a short label: "18 h" / "6 PM". */
export function formatHour(hour: number): string {
  return formatTimeOfDay(hour * 60);
}

/** Short day names, Monday first. */
export function dayNames(): string[] {
  return locale.lang === 'en' ? ENGLISH_DAYS : FRENCH_DAYS;
}

/** Days bitmask (Monday = 1 … Sunday = 64) → "tous les jours", "en semaine", "lun, mer". */
export function formatDays(days: number): string {
  if (days === 127) return t('tous les jours');
  if (days === 31) return t('en semaine');
  if (days === 96) return t('le week-end');
  return dayNames()
    .filter((_, i) => days & (1 << i))
    .join(', ');
}

/** What a rule does, in a few words. */
export function describeRule(
  rule: Pick<BlockRule, 'mode' | 'startMin' | 'endMin' | 'days' | 'quotaMin'> & {
    unlockWaitMin?: number;
    moreSlots?: Slot[];
  },
): string {
  const when = (() => {
    switch (rule.mode) {
      case 'always':
        return t('Toute la journée');
      case 'schedule': {
        const slots = [{ startMin: rule.startMin, endMin: rule.endMin }, ...(rule.moreSlots ?? [])];
        const hours = slots.some((slot) => slot.startMin === slot.endMin)
          ? t('Toute la journée')
          : slots.map((slot) => `${formatTimeOfDay(slot.startMin)} → ${formatTimeOfDay(slot.endMin)}`).join(', ');
        return `${hours} · ${formatDays(rule.days)}`;
      }
      case 'quota':
        return `${t('{time} par jour', { time: formatMinutes(rule.quotaMin) })} · ${formatDays(rule.days)}`;
      case 'remind':
        return `${t('Rappel toutes les {time}', { time: formatMinutes(rule.quotaMin) })} · ${formatDays(rule.days)}`;
    }
  })();
  return rule.unlockWaitMin ? `${when} · ${t('niveau {n}', { n: levelOf(rule.unlockWaitMin) })}` : when;
}

/** 42 → "0:42", 605 → "10:05". */
export function formatCountdown(seconds: number): string {
  const total = Math.max(0, Math.ceil(seconds));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`;
}

/** Where a rule stands right now, or an empty string. */
export function ruleStatus(rule: BlockRule): string {
  if (rule.snoozedUntil) return t("Débloqué jusqu'à {time}", { time: formatClockTime(rule.snoozedUntil) });
  if (rule.unlockAt) return t('Déblocage dans {time}', { time: formatCountdown(rule.unlockAt - clock.now) });
  if (rule.disableAt) return t('Se désactive dans {time}', { time: formatCountdown(rule.disableAt - clock.now) });
  if (rule.waitLowerAt) {
    return t('Niveau {n} dans {time}', { n: levelOf(rule.waitLowerTo ?? 0), time: formatCountdown(rule.waitLowerAt - clock.now) });
  }
  if (rule.active && rule.reason) return rule.reason;
  if (!rule.enabled) return t('Désactivé');
  if (rule.mode === 'quota') {
    return t("{used} sur {quota} aujourd'hui", { used: formatMinutes(rule.usedMinutes), quota: formatMinutes(rule.quotaMin) });
  }
  if (rule.mode === 'remind') return t("Une pause proposée après {time} d'affilée", { time: formatMinutes(rule.quotaMin) });
  return t('Pas en pause pour le moment');
}

const COMPARED_TO: Record<Period, string> = {
  day: 'par rapport à hier à la même heure',
  week: 'par rapport à la semaine dernière au même moment',
  month: 'par rapport au mois dernier au même moment',
};

/** "−18 min" when the screen time went down. Nothing to compare: null. */
export function formatDelta(total: number, previous: number, period: Period): Delta | null {
  if (previous < 1) return null;
  const diff = Math.round(total - previous);
  if (diff === 0) return { text: t('Stable'), good: true, title: t('Autant {when}', { when: t(COMPARED_TO[period]) }) };
  const amount = formatMinutes(Math.abs(diff));
  return {
    text: `${diff < 0 ? '−' : '+'}${amount}`,
    good: diff < 0,
    title: t(diff < 0 ? '{time} de moins {when}' : '{time} de plus {when}', { time: amount, when: t(COMPARED_TO[period]) }),
  };
}
