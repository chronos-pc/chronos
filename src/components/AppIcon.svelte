<script lang="ts">
  import Icon from './Icon.svelte';
  import { categoryOf, type CategoryId } from '../lib/categories.svelte';
  import type { IconName } from '../lib/icons';

  /**
   * The app's real icon when there is one (`src`). Otherwise a glyph on the category's
   * tint: a known symbol for famous websites, the first letter for other websites.
   */
  let {
    category,
    src = null,
    kind = 'app',
    name = '',
    icon,
  }: {
    category: CategoryId;
    src?: string | null;
    kind?: 'app' | 'site';
    name?: string;
    icon?: IconName;
  } = $props();

  const CATEGORY_GLYPHS: Record<string, IconName> = {
    work: 'doc',
    social: 'chat',
    video: 'play',
    other: 'window',
  };
  const SITE_GLYPHS: Record<string, IconName> = {
    'youtube.com': 'play',
    'tiktok.com': 'note',
    'instagram.com': 'cam',
    'twitch.tv': 'play',
    'netflix.com': 'play',
    'github.com': 'code',
  };

  const glyph = $derived(
    icon ?? (kind === 'site' ? SITE_GLYPHS[name] : (CATEGORY_GLYPHS[category] ?? 'window')),
  );
  const letter = $derived(name.charAt(0).toUpperCase() || '?');
</script>

{#if src && kind === 'site'}
  <!-- A website's logo is already a full square tile (made by the app). -->
  <img class="app-icon site" {src} alt="" width="40" height="40" draggable="false" />
{:else if src}
  <div class="app-icon real">
    <img {src} alt="" width="26" height="26" draggable="false" />
  </div>
{:else}
  <div class="app-icon" style:background={categoryOf(category).tile} style:color={categoryOf(category).color}>
    {#if glyph}
      <Icon name={glyph} size={20} />
    {:else}
      <span class="letter">{letter}</span>
    {/if}
  </div>
{/if}

<style>
  .app-icon {
    width: 40px;
    height: 40px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: var(--r-icon);
    box-shadow: var(--shadow-icon);
    transition:
      background 0.4s,
      color 0.4s;
  }
  .real {
    background: var(--fill-1);
  }
  .site {
    display: block;
    object-fit: cover;
  }
  img {
    display: block;
    width: 26px;
    height: 26px;
  }
  .letter {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.3px;
  }
</style>
