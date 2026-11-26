<script lang="ts">
  import { dateLocale, plural } from '../lib/i18n.svelte';
  import { t } from '../lib/i18n.svelte';
  /* "Bilan de la semaine": the week at a glance, one week at a time. */
  import { fade } from 'svelte/transition';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import { fetchWeekSummary } from '../lib/api';
  import { categoryList } from '../lib/categories.svelte';
  import { dayLetters, formatMinutes } from '../lib/format';
  import { play } from '../lib/sound';
  import { sheetIn, sheetOut } from '../lib/transitions';
  import type { WeekSummary } from '../lib/types';

  let {
    open = $bindable(false),
    weeksAgo = $bindable(0),
  }: {
    open?: boolean;
    /** 0: this week, 1: the previous one… */
    weeksAgo?: number;
  } = $props();

  let week = $state<WeekSummary | null>(null);
  let error = $state('');

  $effect(() => {
    if (!open) return;
    const wanted = weeksAgo;
    error = '';
    fetchWeekSummary(wanted)
      .then((summary) => {
        if (wanted === weeksAgo) week = summary;
      })
      .catch((reason) => (error = String(reason)));
  });

  const title = $derived.by(() => {
    if (!week) return '';
    if (weeksAgo === 0) return t('Cette semaine');
    if (weeksAgo === 1) return t('La semaine dernière');
    return t('Il y a {n} semaines', { n: weeksAgo });
  });

  const range = $derived.by(() => {
    if (!week) return '';
    const first = new Date(week.start * 1000);
    const last = new Date(first);
    last.setDate(first.getDate() + 6);
    const day = new Intl.DateTimeFormat('fr-FR', { day: 'numeric' });
    const full = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long' });
    return first.getMonth() === last.getMonth()
      ? t('du {from} au {to}', { from: day.format(first), to: full.format(last) })
      : t('du {from} au {to}', { from: full.format(first), to: full.format(last) });
  });

  /** "−8 %" when the screen time went down. */
  const change = $derived.by(() => {
    if (!week || week.previousMinutes < 30) return null;
    const percent = Math.round(((week.totalMinutes - week.previousMinutes) / week.previousMinutes) * 100);
    if (percent === 0) return { text: 'Stable', good: true };
    return { text: `${percent < 0 ? '−' : '+'}${Math.abs(percent)} %`, good: percent < 0 };
  });

  const scale = $derived(
    week ? Math.max(60, ...week.days.map((day) => day.minutes), week.goalMinutes ?? 0) : 60,
  );

  /** "4 h 10 · Travail 2 h, Réseaux 1 h 05…", on hover. */
  function describeDay(day: WeekSummary['days'][number]): string {
    const parts = categoryList()
      .filter((category) => (day.byCategory[category.id] ?? 0) >= 1)
      .sort((a, b) => (day.byCategory[b.id] ?? 0) - (day.byCategory[a.id] ?? 0))
      .map((category) => `${category.label} ${formatMinutes(day.byCategory[category.id])}`);
    return [formatMinutes(day.minutes), ...parts].join(' · ');
  }

  function go(step: number) {
    const next = weeksAgo + step;
    if (next < 0 || (step > 0 && !week?.hasEarlier)) return;
    weeksAgo = next;
    play('segment');
  }

  function close() {
    open = false;
    play('close');
  }

  function onkeydown(event: KeyboardEvent) {
    if (!open) return;
    if (event.key === 'Escape') close();
    if (event.key === 'ArrowLeft') go(1);
    if (event.key === 'ArrowRight') go(-1);
  }
</script>

<svelte:window {onkeydown} />

{#if open}
  <div
    class="scrim"
    role="presentation"
    transition:fade={{ duration: 250 }}
    onclick={(event) => {
      if (event.target === event.currentTarget) close();
    }}
  >
    <div class="sheet glass" role="dialog" aria-modal="true" aria-labelledby="summary-title" in:sheetIn out:sheetOut>
      <header>
        <div>
          <p class="eyebrow">{t('Bilan de la semaine')}</p>
          <h3 id="summary-title">{title}</h3>
          <p class="range">{range}</p>
        </div>
        <div class="nav">
          <button aria-label={t('Semaine précédente')} disabled={!week?.hasEarlier} onclick={() => go(1)}>
            <Icon name="back" size={16} stroke={2.2} />
          </button>
          <button aria-label={t('Semaine suivante')} disabled={weeksAgo === 0} onclick={() => go(-1)}>
            <Icon name="forward" size={16} stroke={2.2} />
          </button>
          <button aria-label={t('Fermer')} onclick={close}><Icon name="close" size={15} stroke={2.2} /></button>
        </div>
      </header>

      {#if error}
        <p class="note">{error}</p>
      {:else if week}
        <div class="hero">
          <span class="total">{formatMinutes(week.totalMinutes)}</span>
          {#if change}
            <span class="change" class:good={change.good}>{change.text}</span>
            <span class="versus">{week.finished ? t("par rapport à la semaine d'avant") : t("par rapport à la semaine d'avant au même moment")}</span>
          {/if}
        </div>

        <div class="days" style:--goal-share={week.goalMinutes ? Math.min(1, week.goalMinutes / scale) : 0}>
          {#if week.goalMinutes}<span class="goal-line" title={t('Objectif {time}', { time: formatMinutes(week.goalMinutes) })}></span>{/if}
          {#each week.days as day, i (i)}
            <div class="day" class:future={day.future}>
              <div class="track" title={describeDay(day)}>
                <!-- One color per activity, as tall as its share of the day. -->
                <div class="stack" style:height="{(day.minutes / scale) * 100}%">
                  {#each categoryList() as category (category.id)}
                    {#if (day.byCategory[category.id] ?? 0) >= 1}
                      <i style:flex-grow={day.byCategory[category.id]} style:background={category.color}></i>
                    {/if}
                  {/each}
                </div>
              </div>
              <span class="letter" class:met={day.goalMet === true} class:over={day.goalMet === false}>{dayLetters()[i]}</span>
            </div>
          {/each}
        </div>

        <div class="tiles">
          <div class="tile">
            <span class="label">{t('Par jour')}</span>
            <span class="value">{formatMinutes(week.averageMinutes)}</span>
            <span class="detail">{t('en moyenne')}</span>
          </div>
          <div class="tile">
            <span class="label">{t('Focus')}</span>
            <span class="value">{formatMinutes(week.focusMinutes)}</span>
            <span class="detail">{week.focusSessions} session{week.focusSessions > 1 ? 's' : ''}</span>
          </div>
          <div class="tile">
            <span class="label">{t('Tâches')}</span>
            <span class="value">{week.tasksDone}</span>
            <span class="detail">validée{week.tasksDone > 1 ? 's' : ''}</span>
          </div>
        </div>

        {#if week.goalMinutes && week.daysOver > 0}
          <p class="goal">
            <Icon name="target" size={16} />
            {t('Objectif de {time} tenu', { time: formatMinutes(week.goalMinutes) })}
            <strong>{t('{n} sur {total}', { n: plural(week.goalDays, '{n} jour', '{n} jours'), total: week.daysOver })}</strong>
          </p>
        {/if}

        {#if week.top.length}
          <ul class="top">
            {#each week.top as item (item.id)}
              <li>
                <AppIcon category={item.category} src={item.icon} kind={item.kind} name={item.name} />
                <span class="name">{item.name}</span>
                <span class="minutes">{formatMinutes(item.minutes)}</span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="note">{t("Rien d'enregistré cette semaine.")}</p>
        {/if}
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
    width: min(520px, 100%);
    max-height: 100%;
    overflow: auto;
    padding: 24px 26px 26px;
    border-radius: var(--r-sheet);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: start;
    gap: 16px;
  }
  .eyebrow {
    margin: 0;
    font-size: var(--fs-caption);
    font-weight: 600;
    letter-spacing: 0.3px;
    text-transform: uppercase;
    color: var(--blue);
  }
  h3 {
    margin: 4px 0 2px;
    font-size: var(--fs-sheet);
    font-weight: 600;
    letter-spacing: -0.3px;
  }
  .range {
    margin: 0;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .nav {
    display: flex;
    gap: 6px;
  }
  .nav button {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--fill-2);
    transition:
      transform 0.35s var(--spring),
      opacity 0.2s;
  }
  .nav button:active {
    transform: scale(0.9);
  }
  .nav button:disabled {
    opacity: 0.3;
  }
  .hero {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px 10px;
    margin: 20px 0 18px;
  }
  .total {
    font-size: 44px;
    font-weight: 700;
    letter-spacing: -1.5px;
    line-height: 1;
  }
  .change {
    padding: 3px 9px;
    border-radius: 999px;
    font-size: var(--fs-label);
    font-weight: 600;
    background: var(--fill-2);
    color: var(--fg-2);
  }
  .change.good {
    background: var(--green-soft);
    color: var(--green);
  }
  .versus {
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
  /* Bars 96 px high above 14 px labels (6 px apart): the goal line sits at its share. */
  .days {
    position: relative;
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 10px;
  }
  .goal-line {
    position: absolute;
    z-index: 1;
    left: -4px;
    right: -4px;
    bottom: calc(20px + 96px * var(--goal-share, 0));
    border-top: 1.5px dashed var(--fg-2);
    pointer-events: none;
  }
  .day {
    display: grid;
    justify-items: center;
    gap: 6px;
    font-size: var(--fs-caption);
    line-height: 14px;
    color: var(--fg-3);
  }
  .track {
    position: relative;
    width: 100%;
    max-width: 30px;
    height: 96px;
    border-radius: 8px;
    background: var(--fill-1);
    overflow: hidden;
  }
  .stack {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    display: flex;
    flex-direction: column-reverse;
    gap: 2px;
    border-radius: 8px;
    overflow: hidden;
    transition: height var(--dur-slow) var(--ease);
  }
  .stack i {
    flex-basis: 0;
    min-height: 3px;
  }
  /* The day's letter tells whether the goal was kept. */
  .letter.met {
    color: var(--green);
    font-weight: 600;
  }
  .letter.over {
    color: var(--red);
    font-weight: 600;
  }
  .future .track {
    opacity: 0.4;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    margin-top: 14px;
  }
  .tile {
    display: grid;
    gap: 2px;
    padding: 12px 14px;
    border-radius: var(--r-tile);
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
  }
  .label {
    font-size: var(--fs-caption);
    color: var(--fg-2);
  }
  .value {
    font-size: 20px;
    font-weight: 650;
    letter-spacing: -0.4px;
  }
  .detail {
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
  .goal {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 14px 0 0;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .goal strong {
    color: var(--fg);
    font-weight: 600;
  }
  .top {
    margin: 16px 0 0;
    padding: 0;
    list-style: none;
  }
  .top li {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 7px 0;
  }
  .top li + li {
    border-top: 0.5px solid var(--line);
  }
  .name {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-weight: 500;
  }
  .minutes {
    font-weight: 600;
  }
  .note {
    margin: 20px 0 0;
    color: var(--fg-2);
  }
</style>
