<script lang="ts">
  import { plural } from '../lib/i18n.svelte';
  import { t } from '../lib/i18n.svelte';
  import AppIcon from './AppIcon.svelte';
  import Segmented from './Segmented.svelte';
  import { spotlight } from '../lib/actions';
  import { fetchUsage } from '../lib/api';
  import { categoryOf } from '../lib/categories.svelte';
  import { formatMinutes } from '../lib/format';
  import { PERIODS } from '../lib/periods';
  import type { Period, TopApp, Usage } from '../lib/types';

  /** `revision` changes after a category edit: the list reloads. */
  let { revision, onedit }: { revision: number; onedit: (item: TopApp) => void } = $props();

  let period = $state<Period>('day');
  let usage = $state<Usage>({ totalMinutes: 0, items: [] });
  let loaded = $state(false);

  let request = 0;
  async function load(wanted: Period) {
    const id = ++request;
    try {
      const next = await fetchUsage(wanted);
      if (id !== request) return;
      usage = next;
      loaded = true;
    } catch (error) {
      console.error('Historique indisponible', error);
    }
  }

  $effect(() => {
    void revision;
    void load(period);
  });

  const max = $derived(Math.max(1, ...usage.items.map((item) => item.minutes)));
  const apps = $derived(usage.items.filter((item) => item.kind === 'app').length);
  const sites = $derived(usage.items.length - apps);
</script>

<header class="header" data-tauri-drag-region>
  <div class="titles" data-tauri-drag-region>
    <h1 data-tauri-drag-region>{t('Historique')}</h1>
    <p class="sub" data-tauri-drag-region>
      {plural(apps, '{n} logiciel', '{n} logiciels')} · {plural(sites, '{n} site', '{n} sites')} · {t('{time} au total', { time: formatMinutes(usage.totalMinutes) })}
    </p>
  </div>
  <Segmented bind:value={period} options={PERIODS} />
</header>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">{t('Tous tes logiciels et sites')} <span class="hint">{t('clique pour changer la catégorie')}</span></h2>
  {#if loaded && usage.items.length === 0}
    <p class="empty">{t("Rien pour l'instant sur cette période. Le suivi compte dès que tu utilises ton PC.")}</p>
  {:else}
    <ul>
      {#each usage.items as item (item.id)}
        <li>
          <button class="row" onclick={() => onedit(item)}>
            <AppIcon category={item.category} src={item.icon} kind={item.kind} name={item.name} />
            <div class="middle">
              <div class="name">{item.name}</div>
              <div class="track">
                <i style:width={`${(item.minutes / max) * 100}%`} style:background={categoryOf(item.category).color}></i>
              </div>
            </div>
            <span class="chip" style:--c={categoryOf(item.category).color}>
              <span class="dot"></span>{categoryOf(item.category).label}
            </span>
            <div class="time">{formatMinutes(item.minutes)}</div>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 20px;
  }
  .titles {
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-size: var(--fs-title);
    font-weight: 600;
    letter-spacing: -0.6px;
  }
  .sub {
    margin: 3px 0 0;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .card {
    height: auto;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li + li {
    border-top: 0.5px solid var(--line);
  }
  .row {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) 132px 72px;
    align-items: center;
    gap: 16px;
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
    transform: scale(0.99);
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
      width 0.8s var(--ease),
      background 0.4s;
    animation: fill 0.9s var(--ease) backwards;
  }
  @keyframes fill {
    from {
      width: 0;
    }
  }
  .chip {
    display: inline-flex;
    align-items: center;
    justify-self: start;
    gap: 7px;
    padding: 4px 10px;
    border-radius: var(--r-pill);
    background: color-mix(in srgb, var(--c) 14%, transparent);
    font-size: var(--fs-caption);
    font-weight: 500;
    transition: background 0.4s;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--c);
  }
  .time {
    text-align: right;
    font-weight: 500;
  }
  .empty {
    margin: 8px 0 4px;
    line-height: 1.5;
    color: var(--fg-2);
  }
</style>
