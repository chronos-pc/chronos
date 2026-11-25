import type { Period } from './types';

/** Choices of the Jour / Semaine / Mois switch. */
export const PERIODS: { value: Period; label: string }[] = [
  { value: 'day', label: 'Jour' },
  { value: 'week', label: 'Semaine' },
  { value: 'month', label: 'Mois' },
];
