import type { IconName } from './icons';

export type View = 'dashboard' | 'blocks' | 'history' | 'settings';

export const VIEWS: { id: View; label: string; icon: IconName }[] = [
  { id: 'dashboard', label: 'Tableau de bord', icon: 'chart' },
  { id: 'blocks', label: 'Blocages', icon: 'shield' },
  { id: 'history', label: 'Historique', icon: 'clock' },
  { id: 'settings', label: 'Réglages', icon: 'gear' },
];
