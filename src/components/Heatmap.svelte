<script lang="ts">
  import { spotlight } from '../lib/actions';

  /** 7 days (Monday first) × 24 hours, levels 0–4. */
  let { data }: { data: number[][] } = $props();

  const DAYS = [
    { short: 'L', long: 'Lundi' },
    { short: 'M', long: 'Mardi' },
    { short: 'M', long: 'Mercredi' },
    { short: 'J', long: 'Jeudi' },
    { short: 'V', long: 'Vendredi' },
    { short: 'S', long: 'Samedi' },
    { short: 'D', long: 'Dimanche' },
  ];
  const HOURS = Array.from({ length: 24 }, (_, hour) => hour);
  const LEVELS = ['rien', 'moins de 15 min', '15 à 30 min', '30 à 45 min', 'plus de 45 min'];

  // The current hour gets an outline; recomputed whenever fresh data arrives.
  const now = $derived.by(() => {
    void data;
    const date = new Date();
    return { day: (date.getDay() + 6) % 7, hour: date.getHours() };
  });
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">Ta semaine, heure par heure <span class="hint">0 h → 23 h</span></h2>
  <div class="grid">
    {#each data as row, day (day)}
      <span class="label" title={DAYS[day].long}>{DAYS[day].short}</span>
      {#each row as level, hour (hour)}
        <div
          class="cell"
          class:now={day === now.day && hour === now.hour}
          style:background={`var(--heat-${level})`}
          title={`${DAYS[day].long} · ${hour} h · ${LEVELS[level]}`}
        ></div>
      {/each}
    {/each}
    <span></span>
    {#each HOURS as hour (hour)}
      <span class="label hour">{hour % 3 === 0 ? `${hour} h` : ''}</span>
    {/each}
  </div>
</section>

<style>
  .grid {
    display: grid;
    grid-template-columns: 18px repeat(24, minmax(0, 1fr));
    grid-auto-rows: 24px;
    gap: 4px;
  }
  .label {
    align-self: center;
    font-size: var(--fs-micro);
    color: var(--fg-3);
  }
  .hour {
    white-space: nowrap;
  }
  .cell {
    border-radius: 6px;
    transition:
      transform 0.3s var(--spring),
      background 0.6s;
  }
  .cell:hover {
    transform: scale(1.18);
  }
  .cell.now {
    box-shadow: inset 0 0 0 1.5px var(--fg-2);
  }
</style>
