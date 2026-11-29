<script lang="ts">
  import { t } from './lib/i18n.svelte';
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
  import SummarySheet from './components/SummarySheet.svelte';
  import TasksView from './components/TasksView.svelte';
  import TrendsView from './components/TrendsView.svelte';
  import TitleBar from './components/TitleBar.svelte';
  import Toast from './components/Toast.svelte';
  import TopList from './components/TopList.svelte';
  import {
    deleteRule,
    emptyDashboard,
    fetchActivities,
    fetchBlocking,
    fetchDashboard,
    fetchStatus,
    onAppBlocked,
    onAppEvent,
    saveCategory,
    saveRule,
    setRuleEnabled,
    snoozeRule,
    startFocus,
    stopFocus,
  } from './lib/api';
  import { categoryOf, setActivities, type CategoryId } from './lib/categories.svelte';
  import { levelOf, loweringWait } from './lib/levels';
  import { formatClock, formatClockTime, formatDelta } from './lib/format';
  import { play } from './lib/sound';
  import { startSync } from './lib/sync.svelte';
  import { showToast } from './lib/toast.svelte';
  import type {
    AppBlocked,
    BlockingOverview,
    BlockRule,
    Dashboard,
    Period,
    RuleInput,
    TopApp,
    Task,
    TrackerStatus,
    Unlock,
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
  let blocking = $state<BlockingOverview>({ rules: [], focusUntil: null, focusTask: null, breakUntil: null });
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

  async function loadActivities() {
    try {
      setActivities(await fetchActivities());
    } catch (error) {
      console.error('Activités indisponibles', error);
    }
  }

  onMount(() => {
    void loadActivities();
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
    // Browser preview only: \`__pauseDemo()\` in the console shows the sheet of a closed program.
    if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) {
      (window as unknown as { __pauseDemo: () => void }).__pauseDemo = () => {
        const rule = blocking.rules.find((r) => r.unlockWaitMin > 0) ?? blocking.rules[0];
        if (!rule) return;
        showPauseNotice({
          ruleId: rule.id,
          name: rule.name,
          category: rule.category,
          icon: rule.icon,
          reason: rule.reason ?? '',
          until: null,
          waitMin: rule.unlockWaitMin,
          unlockAt: rule.unlockAt,
        });
      };
    }
    // Sent by the notification cards (see src-tauri/src/coach.rs).
    const stops: (() => void)[] = [];
    void onAppEvent<number>('open-summary', (weeksAgo) => {
      summaryWeeks = weeksAgo;
      summaryOpen = true;
      play('open');
    }).then((stop) => stops.push(stop));
    void onAppEvent('tasks-changed', () => tasksRevision++).then((stop) => stops.push(stop));
    void onAppEvent('focus-changed', () => void loadBlocking()).then((stop) => stops.push(stop));
    // Online sync: changes from the account's other PCs refresh the screens.
    const stopSync = startSync();
    const onSynced = () => {
      void loadActivities();
      tasksRevision++;
      void loadBlocking();
      void load(period);
    };
    window.addEventListener('chronos-synced', onSynced);
    stops.push(stopSync, () => window.removeEventListener('chronos-synced', onSynced));
    return () => {
      clearInterval(data);
      clearInterval(live);
      clearInterval(clock);
      document.removeEventListener('visibilitychange', onVisible);
      unlisten?.();
      for (const stop of stops) stop();
    };
  });

  // ---- Focus (the session lives in the app: it keeps going when the window is closed)
  let focusSheetOpen = $state(false);
  let focusEndAnnounced = 0;
  let breakEndAnnounced = 0;
  const focusLeft = $derived(
    blocking.focusUntil && blocking.focusUntil > nowSec ? blocking.focusUntil - nowSec : 0,
  );
  const breakLeft = $derived(
    blocking.breakUntil && blocking.breakUntil > nowSec ? blocking.breakUntil - nowSec : 0,
  );
  const focusLabel = $derived(
    focusLeft > 0 ? `Focus · ${formatClock(focusLeft)}` : breakLeft > 0 ? `${t('Pause')} · ${formatClock(breakLeft)}` : t('Mode Focus'),
  );

  // ---- Weekly summary, and tasks validated from a notification card
  let summaryOpen = $state(false);
  let summaryWeeks = $state(0);
  let tasksRevision = $state(0);

  function openSummary() {
    summaryWeeks = 0;
    summaryOpen = true;
    play('open');
  }

  function tick() {
    nowSec = Math.floor(Date.now() / 1000);
    const end = blocking.focusUntil;
    // The app shows a notification card at the end (with its sound): just refresh.
    if (end && end <= nowSec && focusEndAnnounced !== end) {
      focusEndAnnounced = end;
      void loadBlocking();
    }
    const pause = blocking.breakUntil;
    if (pause && pause <= nowSec && breakEndAnnounced !== pause) {
      breakEndAnnounced = pause;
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
      showToast(t("Focus jusqu'à {time}", { time: formatClockTime(until) }), 'check', 'var(--green)');
    } catch (error) {
      play('off');
      showToast(String(error), 'close', 'var(--fg-2)');
    }
    await loadBlocking();
  }

  /** Pomodoro on a task: 25 minutes, then the app offers a 5-minute break. */
  async function focusOnTask(task: Task) {
    try {
      await startFocus(25, task.id);
      play('success');
      showToast(t('Focus 25 min · {title}', { title: task.title }), 'bolt', 'var(--blue)');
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
    const before = editingRule;
    await saveRule(input);
    ruleSheetOpen = false;
    play('success');
    // A rule with a wait, while on: its level goes down later, or a lowering is cancelled.
    const locked = before !== null && before.enabled && before.unlockWaitMin > 0;
    if (locked && input.unlockWaitMin < before.unlockWaitMin) {
      const minutes = before.waitLowerAt
        ? Math.max(1, Math.ceil((before.waitLowerAt - Date.now() / 1000) / 60))
        : loweringWait(before.unlockWaitMin);
      showToast(
        t('{name} passera au niveau {n} dans {m} min', { name: before.name, n: levelOf(input.unlockWaitMin), m: minutes }),
        'clock',
        'var(--fg-2)',
      );
    } else if (locked && before.waitLowerAt && input.unlockWaitMin === before.unlockWaitMin) {
      showToast(t('Baisse de niveau annulée'), 'lock', 'var(--green)');
    } else {
      showToast(before ? t('Blocage modifié') : t('Blocage ajouté'), 'check', 'var(--green)');
    }
    await loadBlocking();
  }

  async function removeRule(rule: BlockRule) {
    ruleSheetOpen = false;
    try {
      await deleteRule(rule.id);
      play('off');
      showToast(t("{name} n'est plus bloqué", { name: rule.name }), 'unlock', 'var(--fg-2)');
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
    }
    await loadBlocking();
  }

  async function toggleRule(rule: BlockRule) {
    // A switch-off on its way: the switch cancels it.
    const enabled = !rule.enabled || rule.disableAt !== null;
    try {
      const at = await setRuleEnabled(rule.id, enabled);
      if (at !== null) {
        play('tap');
        showToast(t('{name} se désactivera dans {n} min', { name: rule.name, n: rule.unlockWaitMin }), 'clock', 'var(--fg-2)');
      } else {
        play(enabled ? 'on' : 'off');
        showToast(
          rule.disableAt !== null
            ? t('Désactivation de {name} annulée', { name: rule.name })
            : enabled
              ? t('Blocage de {name} activé', { name: rule.name })
              : t('Blocage de {name} désactivé', { name: rule.name }),
          enabled ? 'lock' : 'unlock',
          enabled ? 'var(--green)' : 'var(--fg-2)',
        );
      }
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

  /** At once the sheet closes; after the rule's wait, the sheet counts down. */
  async function snoozeFromNotice(notice: AppBlocked): Promise<Unlock | null> {
    try {
      const unlock = await snoozeRule(notice.ruleId, 5);
      if (unlock.from <= Math.floor(Date.now() / 1000)) {
        pauseNotice = null;
        play('success');
        showToast(t('{name} débloqué pour 5 minutes', { name: notice.name }), 'unlock', 'var(--green)');
      } else {
        play('tap');
      }
      void loadBlocking();
      return unlock;
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
      return null;
    }
  }

  // An unblock or a switch-off that waited takes effect: show it right away.
  $effect(() => {
    const times = blocking.rules
      .flatMap((rule) => [rule.unlockAt, rule.disableAt, rule.waitLowerAt])
      .filter((at): at is number => at !== null);
    if (!times.length) return;
    const timer = setTimeout(() => void loadBlocking(), Math.max(0, Math.min(...times) * 1000 - Date.now()) + 1200);
    return () => clearTimeout(timer);
  });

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
      showToast(`${item.name} · ${categoryOf(category).label}`, 'check', categoryOf(category).color);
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
          <Header bind:period {status} {focusLabel} focusRunning={focusLeft > 0} onfocus={onFocusClick} onsummary={openSummary} />
          <div class="grid">
            <div class="span-5"><RingCard byCategory={dash.byCategory} {delta} goal={shown === 'day' ? dash.goalMinutes : null} counted={dash.goalCountedMinutes} /></div>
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
          <TasksView
            focusTaskId={blocking.focusTask?.id ?? null}
            {focusLeft}
            {breakLeft}
            reload={tasksRevision}
            onfocus={focusOnTask}
            onstopfocus={endFocusSession}
          />
        {:else if view === 'history'}
          <HistoryView {revision} onedit={editCategory} />
        {:else if view === 'trends'}
          <TrendsView />
        {:else}
          <Settings />
        {/if}
      </div>
    {/key}
  </main>
</div>

<SummarySheet bind:open={summaryOpen} bind:weeksAgo={summaryWeeks} />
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
