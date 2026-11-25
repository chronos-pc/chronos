<script lang="ts">
  import { onMount } from 'svelte';
  import { fly } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import BlockList from './components/BlockList.svelte';
  import BlocksView from './components/BlocksView.svelte';
  import CategorySheet from './components/CategorySheet.svelte';
  import FocusSheet from './components/FocusSheet.svelte';
  import Header from './components/Header.svelte';
  import Heatmap from './components/Heatmap.svelte';
  import HistoryView from './components/HistoryView.svelte';
  import Nav from './components/Nav.svelte';
  import PauseSheet from './components/PauseSheet.svelte';
  import RhythmCard from './components/RhythmCard.svelte';
  import RingCard from './components/RingCard.svelte';
  import RuleSheet from './components/RuleSheet.svelte';
  import Settings from './components/Settings.svelte';
  import TasksView from './components/TasksView.svelte';
  import TitleBar from './components/TitleBar.svelte';
  import Toast from './components/Toast.svelte';
  import TopList from './components/TopList.svelte';
  import {
    deleteRule,
    emptyDashboard,
    fetchBlocking,
    fetchDashboard,
    fetchStatus,
    onAppBlocked,
    saveCategory,
    saveRule,
    setRuleEnabled,
    snoozeRule,
    startFocus,
    stopFocus,
  } from './lib/api';
  import { CATEGORIES, type CategoryId } from './lib/categories';
  import { formatClock, formatClockTime, formatDelta } from './lib/format';
  import { play } from './lib/sound';
  import { showToast } from './lib/toast.svelte';
  import type {
    AppBlocked,
    BlockingOverview,
    BlockRule,
    Dashboard,
    Period,
    RuleInput,
    TopApp,
    TrackerStatus,
  } from './lib/types';
  import type { View } from './lib/views';

  /** Figures and block list refresh this often while the window is open. */
  const REFRESH_MS = 15_000;
  /** The live "Suivi actif · …" line refreshes this often. */
  const STATUS_MS = 3_000;

  let view = $state<View>('dashboard');
  let period = $state<Period>('day');

  // Data on screen, and the period it belongs to (it lags `period` while loading).
  let dash = $state<Dashboard>(emptyDashboard());
  let shown = $state<Period>('day');
  let status = $state<TrackerStatus>({ state: 'starting', app: null });
  let blocking = $state<BlockingOverview>({ rules: [], focusUntil: null });
  /** Ticks every second, for the Focus countdown. */
  let nowSec = $state(Math.floor(Date.now() / 1000));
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

  async function loadBlocking() {
    try {
      blocking = await fetchBlocking();
    } catch (error) {
      console.error('Blocages indisponibles', error);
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
    void loadBlocking();
    const data = setInterval(() => {
      void load(period);
      void loadBlocking();
    }, REFRESH_MS);
    const live = setInterval(() => void refreshStatus(), STATUS_MS);
    const clock = setInterval(tick, 1000);
    const onVisible = () => {
      if (document.visibilityState === 'visible') {
        void load(period);
        void refreshStatus();
        void loadBlocking();
      }
    };
    document.addEventListener('visibilitychange', onVisible);
    let unlisten: (() => void) | undefined;
    void onAppBlocked(showPauseNotice).then((stop) => (unlisten = stop));
    return () => {
      clearInterval(data);
      clearInterval(live);
      clearInterval(clock);
      document.removeEventListener('visibilitychange', onVisible);
      unlisten?.();
    };
  });

  // ---- Focus (the session lives in the app: it keeps going when the window is closed)
  let focusSheetOpen = $state(false);
  let focusEndAnnounced = 0;
  const focusLeft = $derived(
    blocking.focusUntil && blocking.focusUntil > nowSec ? blocking.focusUntil - nowSec : 0,
  );
  const focusLabel = $derived(focusLeft > 0 ? `Focus · ${formatClock(focusLeft)}` : 'Mode Focus');

  function tick() {
    nowSec = Math.floor(Date.now() / 1000);
    const end = blocking.focusUntil;
    if (end && end <= nowSec && focusEndAnnounced !== end) {
      focusEndAnnounced = end;
      play('success');
      showToast('Session Focus terminée', 'check', 'var(--green)');
      void loadBlocking();
    }
  }

  function onFocusClick() {
    if (focusLeft > 0) {
      void endFocusSession();
      return;
    }
    play('open');
    focusSheetOpen = true;
  }

  async function beginFocusSession(minutes: number) {
    try {
      const until = await startFocus(minutes);
      play('success');
      showToast(`Focus jusqu'à ${formatClockTime(until)}`, 'check', 'var(--green)');
    } catch (error) {
      play('off');
      showToast(String(error), 'close', 'var(--fg-2)');
    }
    await loadBlocking();
  }

  async function endFocusSession() {
    try {
      await stopFocus();
      play('off');
      showToast('Session Focus arrêtée', 'bolt', 'var(--fg-2)');
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
    }
    await loadBlocking();
  }

  // ---- Block rules
  let ruleSheetOpen = $state(false);
  let editingRule = $state<BlockRule | null>(null);

  function addRule() {
    play('open');
    editingRule = null;
    ruleSheetOpen = true;
  }

  function editRule(rule: BlockRule) {
    play('open');
    editingRule = rule;
    ruleSheetOpen = true;
  }

  function closeRuleSheet() {
    ruleSheetOpen = false;
    play('close');
  }

  /** Rejects with a sentence for the user: the sheet shows it and stays open. */
  async function saveRuleInput(input: RuleInput) {
    await saveRule(input);
    ruleSheetOpen = false;
    play('success');
    showToast(editingRule ? 'Blocage modifié' : 'Blocage ajouté', 'check', 'var(--green)');
    await loadBlocking();
  }

  async function removeRule(rule: BlockRule) {
    ruleSheetOpen = false;
    try {
      await deleteRule(rule.id);
      play('off');
      showToast(`${rule.name} n'est plus bloqué`, 'unlock', 'var(--fg-2)');
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
    }
    await loadBlocking();
  }

  async function toggleRule(rule: BlockRule) {
    const enabled = !rule.enabled;
    try {
      await setRuleEnabled(rule.id, enabled);
      play(enabled ? 'on' : 'off');
      showToast(
        enabled ? `Blocage de ${rule.name} activé` : `Blocage de ${rule.name} désactivé`,
        enabled ? 'lock' : 'unlock',
        enabled ? 'var(--green)' : 'var(--fg-2)',
      );
    } catch (error) {
      play('off');
      showToast(String(error), 'close', 'var(--fg-2)');
    }
    await loadBlocking();
  }

  function openBlocks() {
    play('tap');
    view = 'blocks';
  }

  // ---- A paused program was closed by the app
  let pauseNotice = $state<AppBlocked | null>(null);

  function showPauseNotice(notice: AppBlocked) {
    play('pause');
    pauseNotice = notice;
    void loadBlocking();
  }

  function closePauseNotice() {
    pauseNotice = null;
    play('close');
  }

  async function snoozeFromNotice(notice: AppBlocked) {
    pauseNotice = null;
    try {
      await snoozeRule(notice.ruleId, 5);
      play('success');
      showToast(`${notice.name} débloqué pour 5 minutes`, 'unlock', 'var(--green)');
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
    }
    await loadBlocking();
  }

  // ---- Category of an app or website, chosen from the dashboard or the history page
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
      void loadBlocking();
    } catch (error) {
      play('off');
      showToast(String(error), 'close', 'var(--fg-2)');
    }
  }
</script>

<div class="aurora" aria-hidden="true"><i></i><i></i><i></i></div>
<TitleBar />

<div class="shell">
  <Nav bind:active={view} />
  <main class="content">
    {#key view}
      <div in:fly={{ y: 12, duration: 450, easing: cubicOut }}>
        {#if view === 'dashboard'}
          <Header bind:period {status} {focusLabel} focusRunning={focusLeft > 0} onfocus={onFocusClick} />
          <div class="grid">
            <div class="span-5"><RingCard byCategory={dash.byCategory} {delta} /></div>
            <div class="span-7"><RhythmCard {dash} period={shown} /></div>
            <div class="span-7"><TopList items={dash.top} onedit={editCategory} /></div>
            <div class="span-5"><BlockList rules={blocking.rules} onopen={openBlocks} ontoggle={toggleRule} /></div>
            <div class="span-12"><Heatmap data={dash.heatmap} /></div>
          </div>
        {:else if view === 'blocks'}
          <BlocksView
            overview={blocking}
            onadd={addRule}
            onedit={editRule}
            ontoggle={toggleRule}
            onstopfocus={endFocusSession}
          />
        {:else if view === 'tasks'}
          <TasksView />
        {:else if view === 'history'}
          <HistoryView {revision} onedit={editCategory} />
        {:else}
          <Settings />
        {/if}
      </div>
    {/key}
  </main>
</div>

<FocusSheet bind:open={focusSheetOpen} count={blocking.rules.length} onstart={beginFocusSession} />
<RuleSheet open={ruleSheetOpen} rule={editingRule} onsave={saveRuleInput} ondelete={removeRule} onclose={closeRuleSheet} />
<CategorySheet item={editing} onpick={pickCategory} onclose={closeCategory} />
<PauseSheet notice={pauseNotice} onsnooze={snoozeFromNotice} onclose={closePauseNotice} />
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
