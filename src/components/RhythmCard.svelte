<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { spotlight } from '../lib/actions';
  import { categoryOf } from '../lib/categories.svelte';
  import { formatMinutes } from '../lib/format';
  import type { Dashboard, Period } from '../lib/types';

  let { dash, period }: { dash: Dashboard; period: Period } = $props();

  const WEEKDAYS = ['Lundi', 'Mardi', 'Mercredi', 'Jeudi', 'Vendredi', 'Samedi', 'Dimanche'];
  /** Bars under half a minute are drawn as a flat stub. */
  const VISIBLE_MINUTES = 0.5;

  const max = $derived(Math.max(1, ...dash.rhythm.map((bar) => bar.minutes)));

  function label(i: number): string {
    if (period === 'day') return `${i} h`;
    if (period === 'week') return WEEKDAYS[i] ?? '';
    return `Le ${i + 1}`;
  }
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">{t('Rythme')} <span class="hint">{dash.rhythmLabel}</span></h2>
  <!-- Re-created on every period change so the bars grow again. -->
  {#key period}
    <div class="bars">
      {#each dash.rhythm as bar, i (i)}
        {@const shown = !bar.future && bar.minutes >= VISIBLE_MINUTES}
        <div
          class="bar"
          class:future={bar.future}
          style:height={shown ? `${8 + (bar.minutes / max) * 92}%` : '4px'}
          style:background={shown && bar.category ? categoryOf(bar.category).color : null}
          style:--i={i}
          title={`${label(i)} · ${bar.future ? t('à venir') : formatMinutes(bar.minutes)}`}
        ></div>
      {/each}
    </div>
  {/key}
  <div class="axis">
    {#each dash.axis as label (label)}<span>{label}</span>{/each}
  </div>
  <div class="tiles">
    <div class="tile">
      <div class="key">{t('Plus longue session')}</div>
      <div class="number">{formatMinutes(dash.longestMinutes)}</div>
    </div>
    <div class="tile">
      <div class="key">{t("Changements d'appli")}</div>
      <div class="number">{dash.switches}</div>
    </div>
    <div class="tile">
      <div class="key">{t('Applis utilisées')}</div>
      <div class="number">{dash.appsUsed}</div>
    </div>
  </div>
</section>

<style>
  .bars {
    display: flex;
    align-items: flex-end;
    gap: 4px;
    height: 150px;
  }
  .bar {
    flex: 1;
    min-height: 4px;
    border-radius: 6px 6px 3px 3px;
    background: var(--fill-2);
    transform-origin: bottom;
    transition:
      height 0.6s var(--ease),
      background 0.4s;
    animation: grow 0.8s var(--spring) backwards;
    animation-delay: calc(var(--i) * 18ms);
  }
  .bar.future {
    background: var(--track);
  }
  @keyframes grow {
    from {
      transform: scaleY(0);
    }
  }
  .axis {
    display: flex;
    justify-content: space-between;
    min-height: 14px;
    margin-top: 8px;
    font-size: var(--fs-micro);
    color: var(--fg-3);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    margin-top: 18px;
  }
  .tile {
    min-width: 0;
    padding: 12px 14px;
    border-radius: var(--r-tile);
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
  }
  .key {
    overflow: hidden;
    font-size: var(--fs-caption);
    color: var(--fg-2);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .number {
    margin-top: 2px;
    font-size: var(--fs-tile);
    font-weight: 600;
    letter-spacing: -0.5px;
  }
</style>
