<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { fly } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import BlockList from './components/BlockList.svelte';
  import CategorySheet from './components/CategorySheet.svelte';
  import FocusSheet from './components/FocusSheet.svelte';
  import Header from './components/Header.svelte';
  import Heatmap from './components/Heatmap.svelte';
  import HistoryView from './components/HistoryView.svelte';
  import Nav from './components/Nav.svelte';
  import Placeholder from './components/Placeholder.svelte';
  import RhythmCard from './components/RhythmCard.svelte';
  import RingCard from './components/RingCard.svelte';
  import Settings from './components/Settings.svelte';
  import TitleBar from './components/TitleBar.svelte';
  import Toast from './components/Toast.svelte';
  import TopList from './components/TopList.svelte';
  import { emptyDashboard, fetchDashboard, fetchStatus, saveCategory } from './lib/api';
  import { CATEGORIES, type CategoryId } from './lib/categories';
  import { formatClock, formatDelta, formatMinutes } from './lib/format';
  import { play } from './lib/sound';
  import { showToast } from './lib/toast.svelte';
  import type { Dashboard, Period, TopApp, TrackerStatus } from './lib/types';
  import type { View } from './lib/views';

  /** Dashboard figures refresh this often while the window is open. */
  const REFRESH_MS = 15_000;
  /** The live "Suivi actif · …" line refreshes this often. */
  const STATUS_MS = 3_000;

  let view = $state<View>('dashboard');
  let period = $state<Period>('day');

  // Data on screen, and the period it belongs to (it lags `period` while loading).
  let dash = $state<Dashboard>(emptyDashboard());
  let shown = $state<Period>('day');
  let status = $state<TrackerStatus>({ state: 'starting', app: null });
  const delta = $derived(formatDelta(dash.totalMinutes, dash.previousMinutes, shown));

  let request = 0;
  async function load(wanted: Period) {
    const id = ++request;
    try {
      const next = await fetchDashboard(wanted);
      if (id !== request) return; // a newer request is on its way
      dash = next;
      shown = wanted;
    } catch (error) {
      console.error('Tableau de bord indisponible', error);
    }
  }

  async function refreshStatus() {
    try {
      status = await fetchStatus();
    } catch {
      /* keep the last known status */
    }
  }

  // Reload whenever the period changes.
  $effect(() => {
    void load(period);
  });

  onMount(() => {
    void refreshStatus();
    const data = setInterval(() => void load(period), REFRESH_MS);
    const live = setInterval(() => void refreshStatus(), STATUS_MS);
    const onVisible = () => {
      if (document.visibilityState === 'visible') {
        void load(period);
        void refreshStatus();
      }
    };
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      clearInterval(data);
      clearInterval(live);
      document.removeEventListener('visibilitychange', onVisible);
    };
  });

  // Category of an app or website, chosen from the dashboard or the history page.
  let editing = $state<TopApp | null>(null);
  /** Bumped after a change so the history page reloads. */
  let revision = $state(0);

  function editCategory(item: TopApp) {
    play('open');
    editing = item;
  }

  function closeCategory() {
    editing = null;
    play('close');
  }

  async function pickCategory(category: CategoryId) {
    const item = editing;
    editing = null;
    if (!item) return;
    if (category === item.category) {
      play('close');
      return;
    }
    try {
      await saveCategory(item.id, category);
      play('success');
      showToast(`${item.name} · ${CATEGORIES[category].label}`, 'check', CATEGORIES[category].color);
      revision += 1;
      void load(period);
    } catch (error) {
      play('off');
      showToast(String(error), 'close', 'var(--fg-2)');
    }
  }

  // Focus session (a countdown for now; real blocking comes with step 4)
  let sheetOpen = $state(false);
  let focusLeft = $state<number | null>(null);
  let timer: ReturnType<typeof setInterval> | undefined;
  const focusLabel = $derived(focusLeft === null ? 'Mode Focus' : `Focus · ${formatClock(focusLeft)}`);

  function onFocusClick() {
    if (focusLeft !== null) {
      stopFocus();
      play('off');
      showToast('Session Focus arrêtée', 'bolt', 'var(--fg-2)');
      return;
    }
    play('open');
    sheetOpen = true;
  }

  function startFocus(minutes: number) {
    play('success');
    focusLeft = minutes * 60;
    clearInterval(timer);
    timer = setInterval(() => {
      if (focusLeft === null) return;
      if (focusLeft <= 1) {
        stopFocus();
        play('success');
        showToast('Session Focus terminée', 'check', 'var(--green)');
        return;
      }
      focusLeft -= 1;
    }, 1000);
    showToast(`Focus lancé pour ${formatMinutes(minutes)}`, 'check', 'var(--green)');
  }

  function stopFocus() {
    clearInterval(timer);
    timer = undefined;
    focusLeft = null;
  }

  onDestroy(stopFocus);
</script>

<div class="aurora" aria-hidden="true"><i></i><i></i><i></i></div>
<TitleBar />

<div class="shell">
  <Nav bind:active={view} />
  <main class="content">
    {#key view}
      <div in:fly={{ y: 12, duration: 450, easing: cubicOut }}>
        {#if view === 'dashboard'}
          <Header bind:period {status} {focusLabel} focusRunning={focusLeft !== null} onfocus={onFocusClick} />
          <div class="grid">
            <div class="span-5"><RingCard byCategory={dash.byCategory} {delta} /></div>
            <div class="span-7"><RhythmCard {dash} period={shown} /></div>
            <div class="span-7"><TopList items={dash.top} onedit={editCategory} /></div>
            <div class="span-5"><BlockList /></div>
            <div class="span-12"><Heatmap data={dash.heatmap} /></div>
          </div>
        {:else if view === 'blocks'}
          <Placeholder
            icon="shield"
            title="Blocages"
            text="Ici, tu choisiras les sites et les logiciels à mettre en pause, avec des horaires et des quotas. Arrive à l'étape 4."
          />
        {:else if view === 'history'}
          <HistoryView {revision} onedit={editCategory} />
        {:else}
          <Settings />
        {/if}
      </div>
    {/key}
  </main>
</div>

<FocusSheet bind:open={sheetOpen} onstart={startFocus} />
<CategorySheet item={editing} onpick={pickCategory} onclose={closeCategory} />
<Toast />

<style>
  .shell {
    position: relative;
    z-index: 1;
    display: grid;
    grid-template-columns: 76px minmax(0, 1fr);
    gap: 20px;
    height: 100vh;
    padding: 44px 0 0 24px;
  }
  .content {
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
    padding: 0 24px 32px 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: 16px;
  }
  .span-5 {
    grid-column: span 5;
  }
  .span-7 {
    grid-column: span 7;
  }
  .span-12 {
    grid-column: span 12;
  }
  /* Narrow window: one card per row. */
  @media (max-width: 1150px) {
    .span-5,
    .span-7 {
      grid-column: span 12;
    }
  }
</style>
