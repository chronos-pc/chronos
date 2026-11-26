<script lang="ts">
  import { fade, slide } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import ActivityForm from './ActivityForm.svelte';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import { categoryList, type CategoryId } from '../lib/categories.svelte';
  import { t } from '../lib/i18n.svelte';
  import { play } from '../lib/sound';
  import { sheetIn, sheetOut } from '../lib/transitions';
  import type { TopApp } from '../lib/types';

  /** `item`: what is being edited; null when the sheet is closed. */
  let {
    item,
    onpick,
    onclose,
  }: { item: TopApp | null; onpick: (category: CategoryId) => void; onclose: () => void } = $props();

  /** The "Ajouter" form is open. */
  let adding = $state(false);
  $effect(() => {
    if (!item) adding = false;
  });

  function onkeydown(event: KeyboardEvent) {
    if (!item || event.key !== 'Escape') return;
    if (adding) adding = false;
    else onclose();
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
          <p>{item.kind === 'site' ? t('Site') : t('Logiciel')} · {t('choisis son activité')}</p>
        </div>
      </div>
      <div class="choices">
        {#each categoryList() as category (category.id)}
          <button
            class="choice"
            class:on={category.id === item.category}
            style:--c={category.color}
            aria-pressed={category.id === item.category}
            onclick={() => onpick(category.id)}
          >
            <span class="dot"></span><span class="label">{category.label}</span>
          </button>
        {/each}
        {#if !adding}
          <button
            class="choice add"
            onclick={() => {
              adding = true;
              play('open');
            }}
          >
            <Icon name="plus" size={16} stroke={2.4} />{t('Ajouter')}
          </button>
        {/if}
      </div>
      {#if adding}
        <div class="new" transition:slide={{ duration: 300, easing: cubicOut }}>
          <p class="lead">{t('Nouvelle activité')}</p>
          <ActivityForm
            onsaved={(activity) => {
              adding = false;
              onpick(activity.id);
            }}
            oncancel={() => {
              adding = false;
              play('close');
            }}
          />
        </div>
      {:else}
        <p class="note">{t('Tout son historique prend la nouvelle activité.')}</p>
      {/if}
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
    width: min(420px, 100%);
    max-height: 100%;
    overflow: auto;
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
  .label {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .add {
    justify-content: center;
    gap: 8px;
    color: var(--blue);
    background: transparent;
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--blue) 45%, transparent);
    border: 0;
  }
  .add:hover {
    background: var(--blue-soft);
  }
  .new {
    margin-top: 16px;
    padding-top: 16px;
    border-top: 0.5px solid var(--line);
  }
  .lead {
    margin: 0 0 12px;
    font-weight: 600;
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
