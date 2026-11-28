<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { onMount } from 'svelte';
  import { Tween } from 'svelte/motion';
  import { cubicOut } from 'svelte/easing';
  import { spotlight } from '../lib/actions';
  import { categoryList, type CategoryId } from '../lib/categories.svelte';
  import { formatMinutes } from '../lib/format';
  import type { Delta } from '../lib/types';

  let {
    byCategory,
    delta,
    goal = null,
    counted = 0,
  }: {
    byCategory: Record<CategoryId, number>;
    delta: Delta | null;
    /** Daily goal in minutes, shown under the legend (today only). */
    goal?: number | null;
    /** Today's minutes that count toward the goal. */
    counted?: number;
  } = $props();

  const RADIUS = 78;
  const CIRCUMFERENCE = 2 * Math.PI * RADIUS;
  // Round caps stick out by half the stroke at each end of an arc. Shorten every
  // arc by a full stroke plus the visible gap, then shift it by half of that,
  // so neighbouring segments never overlap.
  const STROKE = 16;
  const GAP = 6;
  const CUT = STROKE + GAP;

  let ready = $state(false);
  onMount(() => {
    requestAnimationFrame(() => (ready = true));
  });

  const list = $derived(categoryList());
  const sum = $derived(list.reduce((acc, c) => acc + (byCategory[c.id] ?? 0), 0));
  /** The legend names only the activities used during the period. */
  const used = $derived(list.filter((c) => (byCategory[c.id] ?? 0) > 0));
  /** Activities left out of the goal, named under it. */
  const outOfGoal = $derived(list.filter((c) => !c.inGoal).map((c) => c.label));

  const total = new Tween(0, { duration: 1000, easing: cubicOut });
  $effect(() => {
    total.target = sum;
  });

  const goalShare = $derived(goal ? Math.min(1, counted / goal) : 0);
  const over = $derived(goal ? counted - goal : 0);

  const arcs = $derived.by(() => {
    let start = 0;
    return list.map(({ id, color }) => {
      const share = ready && sum > 0 ? ((byCategory[id] ?? 0) / sum) * CIRCUMFERENCE : 0;
      const arc = {
        id,
        color,
        visible: share > 0,
        length: Math.max(0.001, share - CUT),
        offset: -(start + CUT / 2),
      };
      start += share;
      return arc;
    });
  });
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">{t("Temps d'écran")}</h2>
  <div class="layout">
    <div class="ring">
      <svg viewBox="0 0 200 200" aria-hidden="true">
        <circle class="track" cx="100" cy="100" r={RADIUS} stroke-width={STROKE} />
        {#each arcs as arc (arc.id)}
          <circle
            class="arc"
            cx="100"
            cy="100"
            r={RADIUS}
            stroke={arc.color}
            stroke-width={STROKE}
            style:stroke-dasharray={`${arc.length} ${CIRCUMFERENCE}`}
            style:stroke-dashoffset={arc.offset}
            style:opacity={arc.visible ? 1 : 0}
          />
        {/each}
      </svg>
      <div class="center">
        <div class="total">{formatMinutes(total.current)}</div>
        {#if delta}
          <span class="delta" class:neutral={!delta.good} title={delta.title}>{delta.text}</span>
        {/if}
      </div>
    </div>
    <div class="side">
    <ul class="legend">
      {#each used as category (category.id)}
        <li>
          <span class="dot" style:background={category.color} style:color={category.color}></span>
          <span>{category.label}</span>
          <span class="value">{formatMinutes(byCategory[category.id] ?? 0)}</span>
        </li>
      {:else}
        <li class="none">{t("Rien d'enregistré pour l'instant.")}</li>
      {/each}
    </ul>
    {#if goal}
      <div class="goal" class:over={over > 0}>
        <div class="goal-line">
          <span>
            {t('Objectif {time}', { time: formatMinutes(goal) })}{#if outOfGoal.length}<em>&nbsp;· {t('hors {names}', { names: outOfGoal.join(', ') })}</em>{/if}
          </span>
          <span class="value">
            {over > 0 ? t('dépassé de {time}', { time: formatMinutes(over) }) : t('reste {time}', { time: formatMinutes(goal - counted) })}
          </span>
        </div>
        <div class="bar"><i style:transform="scaleX({ready ? goalShare : 0})"></i></div>
      </div>
    {/if}
    </div>
  </div>
</section>

<style>
  .side {
    flex: 1;
    min-width: 180px;
  }
  .goal {
    margin-top: 16px;
    padding-top: 14px;
    border-top: 0.5px solid var(--line);
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .goal-line {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 8px;
  }
  .goal .value {
    color: var(--fg);
    font-weight: 500;
  }
  .goal em {
    font-style: normal;
    color: var(--fg-3);
  }
  .goal.over .value {
    color: var(--red);
  }
  .bar {
    height: 6px;
    border-radius: 3px;
    background: var(--track);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--green);
    transform-origin: left;
    transition: transform var(--dur-slow) var(--ease), background 0.4s;
  }
  .goal.over .bar i {
    background: var(--red);
  }
  .layout {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 24px;
  }
  .ring {
    position: relative;
    flex: none;
    width: 200px;
    height: 200px;
  }
  svg {
    width: 100%;
    height: 100%;
    transform: rotate(-90deg);
  }
  circle {
    fill: none;
    stroke-linecap: round;
  }
  .track {
    stroke: var(--track);
  }
  .arc {
    transition:
      stroke-dasharray var(--dur-slow) var(--ease),
      stroke-dashoffset var(--dur-slow) var(--ease),
      opacity 0.4s;
  }
  .center {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    text-align: center;
  }
  .total {
    font-size: var(--fs-number);
    font-weight: 600;
    letter-spacing: -1.5px;
    line-height: 1;
  }
  .delta {
    margin-top: 8px;
    padding: 3px 9px;
    border-radius: var(--r-pill);
    background: var(--green-soft);
    color: var(--green);
    font-size: var(--fs-caption);
    font-weight: 500;
  }
  /* More screen time than before: stated calmly, without alarm colors. */
  .delta.neutral {
    background: var(--fill-2);
    color: var(--fg-2);
  }
  .legend {
    flex: 1;
    min-width: 150px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .legend li {
    display: grid;
    grid-template-columns: 10px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
  }
  .legend li.none {
    display: block;
    color: var(--fg-2);
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    box-shadow: 0 0 10px currentColor;
  }
  .value {
    color: var(--fg-2);
  }
</style>
