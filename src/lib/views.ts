import type { IconName } from './icons';

export type View = 'dashboard' | 'blocks' | 'tasks' | 'history' | 'trends' | 'settings';

export const VIEWS: { id: View; label: string; icon: IconName }[] = [
  { id: 'dashboard', label: 'Tableau de bord', icon: 'chart' },
  { id: 'blocks', label: 'Blocages', icon: 'shield' },
  { id: 'tasks', label: 'Tâches', icon: 'tasks' },
  { id: 'history', label: 'Historique', icon: 'clock' },
  { id: 'trends', label: 'Évolution', icon: 'trend' },
  { id: 'settings', label: 'Réglages', icon: 'gear' },
];
