/*
 * Activities (categories): the four built in, named here and colored by the style, and
 * the ones the user creates with a name and a color (src-tauri/src/activities.rs).
 */
import { t } from './i18n.svelte';
import { prefs } from './prefs.svelte';

export type CategoryId = string;

/** As the app stores it. */
export interface Activity {
  id: CategoryId;
  /** null for a built-in activity. */
  name: string | null;
  /** #rrggbb, null for a built-in activity. */
  color: string | null;
  /** Its time counts toward the daily goal. */
  inGoal: boolean;
  builtin: boolean;
}

/** As the screens use it. */
export interface Category {
  id: CategoryId;
  label: string;
  /** Main color (ring, bars, icon glyph). */
  color: string;
  /** Deep tint behind app icons. */
  tile: string;
  inGoal: boolean;
  builtin: boolean;
}

/** Colors offered for a new activity (the same list as the app's). */
export const COLORS = ['#ff9f0a', '#ffd60a', '#30d158', '#40c8e0', '#0a84ff', '#bf5af2', '#ff375f', '#ac8e68'];

const BUILT_IN: Record<string, string> = {
  work: 'Travail',
  social: 'Réseaux',
  video: 'Vidéo',
  other: 'Autre',
};

const DEFAULTS: Activity[] = [
  { id: 'work', name: null, color: null, inGoal: false, builtin: true },
  { id: 'social', name: null, color: null, inGoal: true, builtin: true },
  { id: 'video', name: null, color: null, inGoal: true, builtin: true },
  { id: 'other', name: null, color: null, inGoal: true, builtin: true },
];

export const activities = $state<{ list: Activity[] }>({ list: DEFAULTS });

/** A color of the user's, as the chosen style shows it (muted in Noir & blanc and both Épure). */
function styled(hex: string): string {
  if (prefs.theme === 'mono') return `oklch(from ${hex} max(l, 0.72) calc(c * 0.3) h)`;
  if (prefs.theme === 'epure') return `oklch(from ${hex} min(l, 0.66) calc(c * 0.5) h)`;
  if (prefs.theme === 'epure-sombre') return `oklch(from ${hex} clamp(0.62, l, 0.78) calc(c * 0.5) h)`;
  return hex;
}

function describe(activity: Activity): Category {
  if (activity.builtin) {
    return {
      id: activity.id,
      label: t(BUILT_IN[activity.id] ?? 'Autre'),
      color: `var(--cat-${activity.id})`,
      tile: `var(--tile-${activity.id})`,
      inGoal: activity.inGoal,
      builtin: true,
    };
  }
  const color = styled(activity.color ?? COLORS[0]);
  return {
    id: activity.id,
    label: activity.name ?? '',
    color,
    tile: `color-mix(in srgb, ${color} 24%, #101012)`,
    inGoal: activity.inGoal,
    builtin: false,
  };
}

/** Every activity, in display order. */
export function categoryList(): Category[] {
  return activities.list.map(describe);
}

/** An activity by id; an unknown one (deleted meanwhile) shows as "other". */
export function categoryOf(id: CategoryId | null | undefined): Category {
  const activity = activities.list.find((a) => a.id === id) ?? activities.list.find((a) => a.id === 'other') ?? DEFAULTS[3];
  return describe(activity);
}

export function setActivities(list: Activity[]): void {
  if (list.length) activities.list = list;
}
