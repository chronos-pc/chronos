<script lang="ts">
  import { onMount } from 'svelte';
  import { Tween } from 'svelte/motion';
  import { cubicOut } from 'svelte/easing';
  import { spotlight } from '../lib/actions';
  import { CATEGORIES, CATEGORY_ORDER, type CategoryId } from '../lib/categories';
  import { formatMinutes } from '../lib/format';
  import type { Delta } from '../lib/types';

  let { byCategory, delta }: { byCategory: Record<CategoryId, number>; delta: Delta | null } = $props();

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

  const sum = $derived(CATEGORY_ORDER.reduce((acc, id) => acc + byCategory[id], 0));

  const total = new Tween(0, { duration: 1000, easing: cubicOut });
  $effect(() => {
    total.target = sum;
  });

  const arcs = $derived.by(() => {
    let start = 0;
    return CATEGORY_ORDER.map((id) => {
      const share = ready && sum > 0 ? (byCategory[id] / sum) * CIRCUMFERENCE : 0;
      const arc = {
        id,
        color: CATEGORIES[id].color,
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
  <h2 class="card-title">Temps d'écran</h2>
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
    <ul class="legend">
      {#each CATEGORY_ORDER as id (id)}
        <li>
          <span class="dot" style:background={CATEGORIES[id].color} style:color={CATEGORIES[id].color}></span>
          <span>{CATEGORIES[id].label}</span>
          <span class="value">{formatMinutes(byCategory[id])}</span>
        </li>
      {/each}
    </ul>
  </div>
</section>

<style>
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
