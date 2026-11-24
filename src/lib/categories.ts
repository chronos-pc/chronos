export type CategoryId = 'work' | 'social' | 'video' | 'other';

export interface Category {
  label: string;
  /** Main color (ring, bars, icon glyph). */
  color: string;
  /** Deep tint behind app icons. */
  tile: string;
}

export const CATEGORIES: Record<CategoryId, Category> = {
  work: { label: 'Travail', color: 'var(--cat-work)', tile: 'var(--tile-work)' },
  social: { label: 'Réseaux', color: 'var(--cat-social)', tile: 'var(--tile-social)' },
  video: { label: 'Vidéo', color: 'var(--cat-video)', tile: 'var(--tile-video)' },
  other: { label: 'Autre', color: 'var(--cat-other)', tile: 'var(--tile-other)' },
};

/** Display order: ring segments, legend. */
export const CATEGORY_ORDER: CategoryId[] = ['work', 'social', 'video', 'other'];
