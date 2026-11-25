import type { BlockRule, Delta, Period } from './types';

/** 252 → "4 h 12", 48 → "48 min", 120 → "2 h", 0.4 → "< 1 min". */
export function formatMinutes(value: number): string {
  if (value > 0 && value < 1) return '< 1 min';
  const minutes = Math.round(value);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest ? `${hours} h ${String(rest).padStart(2, '0')}` : `${hours} h`;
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
  const text = new Intl.DateTimeFormat('fr-FR', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
  }).format(date);
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Minute of the day → "9 h", "18 h 30". */
export function formatTimeOfDay(minute: number): string {
  const h = Math.floor(minute / 60) % 24;
  const m = minute % 60;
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
  if (days <= 0) return `à ${formatClockTime(unixSeconds)}`;
  if (days === 1) return 'hier';
  return new Intl.DateTimeFormat('fr-FR', { weekday: 'short', day: 'numeric', month: 'short' }).format(
    new Date(unixSeconds * 1000),
  );
}

export const DAY_NAMES = ['lun', 'mar', 'mer', 'jeu', 'ven', 'sam', 'dim'];

/** Days bitmask (Monday = 1 … Sunday = 64) → "tous les jours", "en semaine", "lun, mer". */
export function formatDays(days: number): string {
  if (days === 127) return 'tous les jours';
  if (days === 31) return 'en semaine';
  if (days === 96) return 'le week-end';
  return DAY_NAMES.filter((_, i) => days & (1 << i)).join(', ');
}

/** What a rule does, in a few words. */
export function describeRule(rule: Pick<BlockRule, 'mode' | 'startMin' | 'endMin' | 'days' | 'quotaMin'>): string {
  switch (rule.mode) {
    case 'always':
      return 'Toute la journée';
    case 'schedule':
      return rule.startMin === rule.endMin
        ? `Toute la journée · ${formatDays(rule.days)}`
        : `${formatTimeOfDay(rule.startMin)} → ${formatTimeOfDay(rule.endMin)} · ${formatDays(rule.days)}`;
    case 'quota':
      return `${formatMinutes(rule.quotaMin)} par jour · ${formatDays(rule.days)}`;
  }
}

/** Where a rule stands right now, or an empty string. */
export function ruleStatus(rule: BlockRule): string {
  if (rule.snoozedUntil) return `Débloqué jusqu'à ${formatClockTime(rule.snoozedUntil)}`;
  if (rule.active && rule.reason) return rule.reason;
  if (!rule.enabled) return 'Désactivé';
  if (rule.mode === 'quota') return `${formatMinutes(rule.usedMinutes)} sur ${formatMinutes(rule.quotaMin)} aujourd'hui`;
  return 'Pas en pause pour le moment';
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
  if (diff === 0) return { text: 'Stable', good: true, title: `Autant ${COMPARED_TO[period]}` };
  const amount = formatMinutes(Math.abs(diff));
  return {
    text: `${diff < 0 ? '−' : '+'}${amount}`,
    good: diff < 0,
    title: `${amount} de ${diff < 0 ? 'moins' : 'plus'} ${COMPARED_TO[period]}`,
  };
}
