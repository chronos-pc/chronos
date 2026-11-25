<script lang="ts">
  import { fade } from 'svelte/transition';
  import AppIcon from './AppIcon.svelte';
  import { CATEGORIES, CATEGORY_ORDER, type CategoryId } from '../lib/categories';
  import { sheetIn, sheetOut } from '../lib/transitions';
  import type { TopApp } from '../lib/types';

  /** `item`: what is being edited; null when the sheet is closed. */
  let {
    item,
    onpick,
    onclose,
  }: { item: TopApp | null; onpick: (category: CategoryId) => void; onclose: () => void } = $props();

  function onkeydown(event: KeyboardEvent) {
    if (item && event.key === 'Escape') onclose();
  }
</script>

<svelte:window {onkeydown} />

{#if item}
  <div
    class="scrim"
    role="presentation"
    transition:fade={{ duration: 250 }}
    onclick={(event) => {
      if (event.target === event.currentTarget) onclose();
    }}
  >
    <div class="sheet glass" role="dialog" aria-modal="true" aria-labelledby="category-title" in:sheetIn out:sheetOut>
      <div class="head">
        <AppIcon category={item.category} src={item.icon} kind={item.kind} name={item.name} />
        <div class="titles">
          <h3 id="category-title">{item.name}</h3>
          <p>{item.kind === 'site' ? 'Site' : 'Logiciel'} · choisis sa catégorie</p>
        </div>
      </div>
      <div class="choices">
        {#each CATEGORY_ORDER as id (id)}
          <button
            class="choice"
            class:on={id === item.category}
            style:--c={CATEGORIES[id].color}
            aria-pressed={id === item.category}
            onclick={() => onpick(id)}
          >
            <span class="dot"></span>{CATEGORIES[id].label}
          </button>
        {/each}
      </div>
      <p class="note">Tout son historique prend la nouvelle catégorie.</p>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    padding: 24px;
    background: var(--scrim);
  }
  .sheet {
    width: min(400px, 100%);
    padding: 24px;
    border-radius: var(--r-sheet);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 20px;
  }
  .titles {
    min-width: 0;
  }
  h3 {
    margin: 0;
    overflow: hidden;
    font-size: var(--fs-sheet);
    font-weight: 600;
    letter-spacing: -0.3px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .titles p {
    margin: 2px 0 0;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 52px;
    padding: 0 16px;
    border-radius: var(--r-tile);
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
    font-weight: 600;
    text-align: left;
    transition:
      transform 0.35s var(--spring),
      background var(--dur-fast),
      box-shadow var(--dur-fast);
  }
  .choice:hover {
    background: var(--fill-2);
  }
  .choice:active {
    transform: scale(0.95);
  }
  .choice.on {
    background: color-mix(in srgb, var(--c) 16%, transparent);
    box-shadow: inset 0 0 0 1.5px var(--c);
  }
  .dot {
    width: 10px;
    height: 10px;
    flex: none;
    border-radius: 50%;
    background: var(--c);
    box-shadow: 0 0 10px var(--c);
  }
  .note {
    margin: 16px 0 0;
    font-size: var(--fs-caption);
    color: var(--fg-3);
    text-align: center;
  }
</style>
