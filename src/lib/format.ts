import type { Delta, Period } from './types';

/** 252 → "4 h 12", 48 → "48 min", 120 → "2 h", 0.4 → "< 1 min". */
export function formatMinutes(value: number): string {
  if (value > 0 && value < 1) return '< 1 min';
  const minutes = Math.round(value);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest ? `${hours} h ${String(rest).padStart(2, '0')}` : `${hours} h`;
}

/** 3599 → "59:59" */
export function formatClock(seconds: number): string {
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  return `${m}:${String(s).padStart(2, '0')}`;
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
