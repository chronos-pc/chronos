<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { flip } from 'svelte/animate';
  import { backOut } from 'svelte/easing';
  import AppIcon from './AppIcon.svelte';
  import { spotlight } from '../lib/actions';
  import { categoryOf } from '../lib/categories.svelte';
  import { formatMinutes } from '../lib/format';
  import type { TopApp } from '../lib/types';

  let { items, onedit }: { items: TopApp[]; onedit: (item: TopApp) => void } = $props();

  const max = $derived(Math.max(1, ...items.map((item) => item.minutes)));
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">{t('Les plus utilisés')} <span class="hint">{t('clique pour changer la catégorie')}</span></h2>
  {#if items.length === 0}
    <p class="empty">
      {t('Le suivi vient de commencer. Utilise ton PC normalement : tes logiciels et tes sites apparaîtront ici dans quelques instants.')}
    </p>
  {:else}
    <ul>
      {#each items as item (item.id)}
        <!-- Rows slide to their new rank when the order changes. -->
        <li animate:flip={{ duration: 600, easing: backOut }}>
          <button class="row" title={`${item.name} · ${categoryOf(item.category).label}`} onclick={() => onedit(item)}>
            <AppIcon category={item.category} src={item.icon} kind={item.kind} name={item.name} />
            <div class="middle">
              <div class="name">{item.name}</div>
              <div class="track">
                <i
                  style:width={`${(item.minutes / max) * 100}%`}
                  style:background={categoryOf(item.category).color}
                ></i>
              </div>
            </div>
            <div class="time">{formatMinutes(item.minutes)}</div>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .row {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) 72px;
    align-items: center;
    gap: 14px;
    width: calc(100% + 16px);
    margin: 0 -8px;
    padding: 10px 8px;
    border-radius: 16px;
    text-align: left;
    transition:
      background var(--dur-fast),
      transform 0.35s var(--spring);
  }
  .row:hover {
    background: var(--fill-1);
  }
  .row:active {
    transform: scale(0.98);
  }
  .middle {
    min-width: 0;
  }
  .name {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .track {
    height: 4px;
    margin-top: 7px;
    overflow: hidden;
    border-radius: 2px;
    background: var(--track);
  }
  .track i {
    display: block;
    height: 100%;
    border-radius: 2px;
    transition:
      width 1s var(--ease),
      background 0.4s;
    animation: fill 1s var(--ease) backwards;
  }
  @keyframes fill {
    from {
      width: 0;
    }
  }
  .time {
    text-align: right;
    font-weight: 500;
  }
  .empty {
    max-width: 44ch;
    margin: 8px 0 4px;
    line-height: 1.5;
    color: var(--fg-2);
  }
</style>
