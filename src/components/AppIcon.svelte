<script lang="ts">
  import Icon from './Icon.svelte';
  import { CATEGORIES, type CategoryId } from '../lib/categories';
  import type { IconName } from '../lib/icons';

  /** `src`: the app's real icon. Without it, a glyph on the category's tint. */
  let {
    icon,
    category,
    src = null,
  }: { icon: IconName; category: CategoryId; src?: string | null } = $props();
</script>

{#if src}
  <div class="app-icon real">
    <img {src} alt="" width="26" height="26" draggable="false" />
  </div>
{:else}
  <div class="app-icon" style:background={CATEGORIES[category].tile} style:color={CATEGORIES[category].color}>
    <Icon name={icon} size={20} />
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
  }
  .real {
    background: var(--fill-1);
  }
  img {
    display: block;
    width: 26px;
    height: 26px;
  }
</style>
