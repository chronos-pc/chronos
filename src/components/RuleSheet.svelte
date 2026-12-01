<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { fade } from 'svelte/transition';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import { fetchCandidates } from '../lib/api';
  import { clock } from '../lib/clock.svelte';
  import { dayLetters, dayNames, formatCountdown, formatMinutes, formatTimeOfDay } from '../lib/format';
  import { LEVELS, WAITS, levelOf, loweringWait, waitBelow } from '../lib/levels';
  import { play } from '../lib/sound';
  import { sheetIn, sheetOut } from '../lib/transitions';
  import type { BlockCandidate, BlockMode, BlockRule, RuleInput, Slot } from '../lib/types';

  /** Adds a rule (`rule` null) or edits one. `onsave` rejects with a sentence on error. */
  let {
    open,
    rule = null,
    onsave,
    ondelete,
    onclose,
  }: {
    open: boolean;
    rule?: BlockRule | null;
    onsave: (input: RuleInput) => Promise<void>;
    ondelete: (rule: BlockRule) => void;
    onclose: () => void;
  } = $props();

  const MODES: { value: BlockMode; label: string; hint: string }[] = [
    { value: 'always', label: 'Toujours', hint: 'En pause tout le temps' },
    { value: 'schedule', label: 'Horaires', hint: 'Entre deux heures' },
    { value: 'quota', label: 'Quota', hint: 'Après un temps par jour' },
    { value: 'remind', label: 'Rappel', hint: 'Une pause proposée' },
  ];
  /** A reminder after this many minutes in a row. */
  const REMINDERS = [15, 20, 30, 45, 60, 90];
  const QUOTAS = [15, 30, 45, 60, 90, 120];
  /** A new rule starts with the level chosen last time. */
  function lastWait(): number {
    try {
      const saved = Number(localStorage.getItem('unlock-wait'));
      return WAITS.includes(saved) ? saved : 0;
    } catch {
      return 0;
    }
  }
  /** Every quarter of an hour, as minutes after midnight. */
  const TIMES = Array.from({ length: 96 }, (_, i) => i * 15);
  /** Time slots a schedule can have (`MAX_SLOTS` in blocking.rs). */
  const MAX_SLOTS = 6;
  /** Rows shown at once; typing a name finds the others. */
  const LIMIT = 150;

  /** Seen apps and websites have an id; programs never opened, their identity. */
  const tokenOf = (candidate: BlockCandidate) => (candidate.id !== null ? `id:${candidate.id}` : `key:${candidate.key}`);

  // Form, reset each time the sheet opens.
  let tab = $state<'site' | 'app'>('site');
  let query = $state('');
  let candidates = $state<BlockCandidate[]>([]);
  let loading = $state(false);
  /** `tokenOf` the chosen candidate. */
  let picked = $state<string | null>(null);
  /** A website typed by the user and never visited. */
  let pickedDomain = $state<string | null>(null);
  let mode = $state<BlockMode>('always');
  /** The schedule's slots: the first one, then the others (`MAX_SLOTS` in all). */
  let slots = $state<Slot[]>([{ startMin: 9 * 60, endMin: 18 * 60 }]);
  let days = $state(127);
  let quotaMin = $state(30);
  let remindMin = $state(30);
  let unlockWait = $state(0);
  let error = $state('');
  let saving = $state(false);

  $effect(() => {
    if (!open) return;
    error = '';
    saving = false;
    query = '';
    pickedDomain = null;
    if (rule) {
      tab = rule.kind;
      picked = null;
      mode = rule.mode;
      slots = [{ startMin: rule.startMin, endMin: rule.endMin }, ...(rule.moreSlots ?? []).map((slot) => ({ ...slot }))];
      days = rule.days;
      quotaMin = rule.mode === 'quota' ? rule.quotaMin || 30 : 30;
      remindMin = rule.mode === 'remind' ? rule.quotaMin || 30 : 30;
      // A lower level on its way is the one selected: saving as is keeps it.
      unlockWait = rule.waitLowerTo ?? rule.unlockWaitMin;
    } else {
      tab = 'site';
      picked = null;
      mode = 'always';
      slots = [{ startMin: 9 * 60, endMin: 18 * 60 }];
      days = 127;
      quotaMin = 30;
      remindMin = 30;
      unlockWait = lastWait();
      // The first time, listing the installed programs takes a few seconds.
      loading = true;
      fetchCandidates()
        .then((list) => (candidates = list))
        .catch(() => (candidates = []))
        .finally(() => (loading = false));
    }
  });

  /** A rule that makes the user wait, while on: only its level can change. */
  const locked = $derived(!!rule && rule.enabled && rule.unlockWaitMin > 0);
  /** Its level now (when locked). */
  const current = $derived(rule?.unlockWaitMin ?? 0);
  /** Levels it can go to: any higher one, or the one just below (later). */
  function reachable(wait: number): boolean {
    return !locked || wait >= current || wait === waitBelow(current);
  }

  /** "https://www.Instagram.com/explore" → "instagram.com" when it looks like a website. */
  const typedDomain = $derived.by(() => {
    const value = query
      .trim()
      .toLowerCase()
      .replace(/^https?:\/\//, '')
      .replace(/^(www|m)\./, '')
      .split('/')[0];
    return /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(value) ? value : null;
  });
  const matching = $derived(
    candidates.filter((c) => c.kind === tab && c.name.toLowerCase().includes(query.trim().toLowerCase())),
  );
  const shown = $derived(matching.slice(0, LIMIT));
  const typedIsNew = $derived(
    tab === 'site' && typedDomain !== null && !candidates.some((c) => c.kind === 'site' && c.name === typedDomain),
  );

  function chooseTab(next: 'site' | 'app') {
    if (next === tab) return;
    tab = next;
    picked = null;
    pickedDomain = null;
    play('segment');
  }

  function pick(candidate: BlockCandidate) {
    picked = tokenOf(candidate);
    pickedDomain = null;
    play('tap');
  }

  function pickTyped() {
    pickedDomain = typedDomain;
    picked = null;
    play('tap');
  }

  function chooseMode(next: BlockMode) {
    if (next === mode) return;
    mode = next;
    play('segment');
  }

  /** One more slot, an hour after the last one ends. */
  function addSlot() {
    const last = slots[slots.length - 1];
    const startMin = (last.endMin + 60) % (24 * 60);
    slots.push({ startMin, endMin: (startMin + 60) % (24 * 60) });
    play('tap');
  }

  function removeSlot(index: number) {
    slots.splice(index, 1);
    play('tap');
  }

  /** The first slot going on after midnight, for the note under them. */
  const overnight = $derived(slots.find((slot) => slot.endMin < slot.startMin));

  function toggleDay(index: number) {
    days ^= 1 << index;
    play('tap');
  }

  async function save() {
    const target = candidates.find((c) => tokenOf(c) === picked);
    if (!rule && !target && !pickedDomain) {
      error = t('Choisis un site ou un logiciel');
      return;
    }
    if (mode !== 'always' && days === 0) {
      error = t('Choisis au moins un jour');
      return;
    }
    saving = true;
    error = '';
    const input: RuleInput = {
      mode,
      startMin: mode === 'schedule' ? slots[0].startMin : 0,
      endMin: mode === 'schedule' ? slots[0].endMin : 0,
      moreSlots: mode === 'schedule' ? slots.slice(1).map((slot) => ({ ...slot })) : [],
      days: mode === 'always' ? 127 : days,
      quotaMin: mode === 'quota' ? quotaMin : mode === 'remind' ? remindMin : 0,
      unlockWaitMin: mode === 'remind' ? 0 : unlockWait,
    };
    if (rule) input.appId = rule.appId;
    else if (pickedDomain) input.domain = pickedDomain;
    else if (target?.id != null) input.appId = target.id;
    else if (target?.key) input.appKey = target.key;
    try {
      await onsave(input);
      if (mode !== 'remind') {
        try {
          localStorage.setItem('unlock-wait', String(unlockWait));
        } catch {
          /* the choice is not remembered */
        }
      }
    } catch (reason) {
      error = String(reason);
      saving = false;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (open && event.key === 'Escape') onclose();
  }
</script>

<svelte:window {onkeydown} />

{#if open}
  <div
    class="scrim"
    role="presentation"
    transition:fade={{ duration: 250 }}
    onclick={(event) => {
      if (event.target === event.currentTarget) onclose();
    }}
  >
    <div class="sheet glass" role="dialog" aria-modal="true" aria-labelledby="rule-title" in:sheetIn out:sheetOut>
      {#if rule}
        <div class="head">
          <AppIcon category={rule.category} src={rule.icon} kind={rule.kind} name={rule.name} />
          <div class="titles">
            <h3 id="rule-title">{rule.name}</h3>
            <p>{rule.kind === 'site' ? t('Site') : t('Logiciel')} · {t('choisis quand le mettre en pause')}</p>
          </div>
        </div>
        {#if locked}
          <p class="locked">
            <Icon name="lock" size={15} />
            <span>
              {t("Ce blocage est au niveau {l} : il faut attendre {n} min pour le débloquer ou le désactiver. Pour le modifier ou le supprimer, désactive-le d'abord. Ici, son niveau peut monter tout de suite, ou baisser d'un cran {m} min plus tard.", {
                l: levelOf(rule.unlockWaitMin),
                n: rule.unlockWaitMin,
                m: loweringWait(rule.unlockWaitMin),
              })}
            </span>
          </p>
        {/if}
      {:else}
        <h3 id="rule-title">{t('Nouveau blocage')}</h3>
        <p class="lead">{t('Quoi mettre en pause ?')}</p>
        <div class="tabs" role="tablist">
          <button role="tab" aria-selected={tab === 'site'} class:on={tab === 'site'} onclick={() => chooseTab('site')}>{t('Sites')}</button>
          <button role="tab" aria-selected={tab === 'app'} class:on={tab === 'app'} onclick={() => chooseTab('app')}>{t('Logiciels')}</button>
        </div>
        <input
          class="search"
          type="text"
          bind:value={query}
          placeholder={tab === 'site' ? 'instagram.com' : 'Discord'}
          aria-label={tab === 'site' ? t('Chercher ou taper un site') : t('Chercher un logiciel')}
        />
        <ul class="candidates">
          {#if typedIsNew}
            <li>
              <button class="candidate" class:on={pickedDomain === typedDomain} onclick={pickTyped}>
                <div class="plus"><Icon name="shield" size={18} /></div>
                <span class="name">{t('Bloquer {name}', { name: typedDomain ?? '' })}</span>
                <span class="meta">{t('nouveau site')}</span>
              </button>
            </li>
          {/if}
          {#each shown as candidate (tokenOf(candidate))}
            <li>
              <button class="candidate" class:on={picked === tokenOf(candidate)} onclick={() => pick(candidate)}>
                <AppIcon category={candidate.category} src={candidate.icon} kind={candidate.kind} name={candidate.name} />
                <span class="name">{candidate.name}</span>
                <span class="meta">
                  {candidate.hasRule ? t('déjà bloqué') : candidate.minutes >= 1 ? t('{time} en 30 j', { time: formatMinutes(candidate.minutes) }) : ''}
                </span>
              </button>
            </li>
          {:else}
            {#if loading}
              <li class="none">{tab === 'app' ? t('Recherche des logiciels installés…') : t('Chargement…')}</li>
            {:else if !typedIsNew}
              <li class="none">
                {tab === 'site'
                  ? t('Aucun site trouvé. Tape son adresse, par exemple instagram.com.')
                  : t("Aucun logiciel trouvé. S'il n'est pas dans le menu Démarrer, ouvre-le une fois : il apparaîtra ici.")}
              </li>
            {/if}
          {/each}
          {#if matching.length > shown.length}
            <li class="none">{t('Et {n} autres : tape un nom pour les trouver.', { n: matching.length - shown.length })}</li>
          {/if}
        </ul>
        <p class="lead">{t('Quand ?')}</p>
      {/if}

      <div class="modes">
        {#each MODES as option (option.value)}
          <button class="mode" class:on={mode === option.value} disabled={locked} onclick={() => chooseMode(option.value)}>
            <span class="label">{t(option.label)}</span>
            <span class="hint">{t(option.hint)}</span>
          </button>
        {/each}
      </div>

      {#if mode === 'schedule'}
        {#each slots as slot, i (i)}
          <div class="times" class:more={i > 0}>
            <label>
              {#if i === 0}<span>{t('De')}</span>{/if}
              <select bind:value={slot.startMin} disabled={locked} aria-label={t('De')}>
                {#each TIMES as time (time)}<option value={time}>{formatTimeOfDay(time)}</option>{/each}
              </select>
            </label>
            <span class="arrow" aria-hidden="true">→</span>
            <label>
              {#if i === 0}<span>{t('À')}</span>{/if}
              <select bind:value={slot.endMin} disabled={locked} aria-label={t('À')}>
                {#each TIMES as time (time)}<option value={time}>{formatTimeOfDay(time)}</option>{/each}
              </select>
            </label>
            {#if slots.length > 1}
              <button class="remove" aria-label={t('Retirer ce créneau')} disabled={locked} onclick={() => removeSlot(i)}>
                <Icon name="close" size={14} stroke={2.2} />
              </button>
            {/if}
          </div>
        {/each}
        {#if !locked && slots.length < MAX_SLOTS}
          <button class="add-slot" onclick={addSlot}>
            <Icon name="plus" size={14} stroke={2.4} />
            {t('Ajouter un créneau')}
          </button>
        {/if}
        {#if overnight}
          <p class="note">{t("La pause continue après minuit, jusqu'au lendemain {time}.", { time: formatTimeOfDay(overnight.endMin) })}</p>
        {/if}
      {:else if mode === 'quota'}
        <div class="quotas">
          {#each QUOTAS as minutes (minutes)}
            <button class="quota" class:on={quotaMin === minutes} disabled={locked} onclick={() => { quotaMin = minutes; play('tap'); }}>
              {formatMinutes(minutes)}
            </button>
          {/each}
        </div>
        <p class="note">{t("Une fois ce temps utilisé dans la journée, la pause dure jusqu'à minuit.")}</p>
      {:else if mode === 'remind'}
        <div class="quotas">
          {#each REMINDERS as minutes (minutes)}
            <button class="quota" class:on={remindMin === minutes} disabled={locked} onclick={() => { remindMin = minutes; play('tap'); }}>
              {formatMinutes(minutes)}
            </button>
          {/each}
        </div>
        <p class="note">{t("Rien n'est bloqué : après ce temps passé d'affilée dessus, Chronos te propose une pause, puis à nouveau à chaque fois.")}</p>
      {/if}

      {#if mode !== 'always'}
        <div class="days" role="group" aria-label={t('Jours')}>
          {#each dayLetters() as letter, i (i)}
            <button class="day" class:on={(days & (1 << i)) !== 0} aria-pressed={(days & (1 << i)) !== 0} aria-label={dayNames()[i]} disabled={locked} onclick={() => toggleDay(i)}>
              {letter}
            </button>
          {/each}
        </div>
      {/if}

      {#if mode !== 'remind'}
        <p class="lead">{t('Niveau de blocage')}</p>
        <div class="quotas waits">
          {#each LEVELS as level, i (level.wait)}
            <button
              class="quota level"
              class:on={unlockWait === level.wait}
              disabled={!reachable(level.wait)}
              onclick={() => {
                unlockWait = level.wait;
                play('tap');
              }}
            >
              <span>{t('Niveau {n}', { n: i + 1 })}</span>
              <small>{t(level.hint)}</small>
            </button>
          {/each}
        </div>
        <p class="note">
          {#if locked && rule?.waitLowerAt && unlockWait === rule.waitLowerTo}
            {t('Passe au niveau {n} dans {time}. Choisis le niveau {c} pour annuler.', {
              n: levelOf(rule.waitLowerTo ?? 0),
              time: formatCountdown(rule.waitLowerAt - clock.now),
              c: levelOf(current),
            })}
          {:else if locked && unlockWait < current}
            {t('Le niveau {n} prendra effet {m} min après l\'enregistrement ; en attendant, le niveau {c} reste en place.', {
              n: levelOf(unlockWait),
              m: loweringWait(current),
              c: levelOf(current),
            })}
          {:else if unlockWait === 0}
            {t('Niveau 1 : « Débloquer 5 min » et la désactivation marchent tout de suite.')}
          {:else}
            {t("« Débloquer 5 min » et la désactivation ne marchent qu'après {n} min d'attente. Tant que le blocage est actif, il ne peut être ni modifié ni supprimé : son niveau peut monter, ou baisser d'un cran {m} min plus tard.", {
              n: unlockWait,
              m: loweringWait(unlockWait),
            })}
          {/if}
        </p>
      {/if}

      {#if error}<p class="error" role="alert">{error}</p>{/if}

      <div class="actions">
        {#if rule && !locked}
          <button class="delete" onclick={() => rule && ondelete(rule)}>{t('Supprimer')}</button>
        {/if}
        <button class="ghost" onclick={onclose}>{t('Annuler')}</button>
        <button class="go" onclick={save}>{saving ? t('Enregistrement…') : t('Enregistrer')}</button>
      </div>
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
    width: min(500px, 100%);
    max-height: calc(100vh - 48px);
    overflow-y: auto;
    padding: 24px;
    border-radius: var(--r-sheet);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 18px;
  }
  .titles {
    min-width: 0;
  }
  h3 {
    margin: 0;
    overflow: hidden;
    font-size: var(--fs-sheet);
    font-weight: 600;
    letter-spacing: -0.3px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .titles p {
    margin: 2px 0 0;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .lead {
    margin: 18px 0 10px;
    font-size: var(--fs-label);
    font-weight: 500;
    color: var(--fg-2);
  }
  .tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    padding: 4px;
    border-radius: var(--r-pill);
    background: var(--fill-1);
  }
  .tabs button {
    height: 34px;
    border-radius: var(--r-pill);
    font-weight: 500;
    color: var(--fg-2);
    transition:
      background var(--dur-fast),
      color var(--dur-fast);
  }
  .tabs button.on {
    background: var(--fill-3);
    color: var(--fg);
    box-shadow: var(--shadow-thumb);
  }
  .search {
    width: 100%;
    height: 42px;
    margin-top: 10px;
    padding: 0 16px;
    border: 0;
    border-radius: var(--r-tile);
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
    color: var(--fg);
    font: inherit;
    user-select: text;
  }
  .search::placeholder {
    color: var(--fg-3);
  }
  .search:focus {
    outline: none;
    box-shadow: inset 0 0 0 1.5px var(--blue);
  }
  .candidates {
    max-height: 220px;
    margin: 8px 0 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .candidate {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 6px 8px;
    border-radius: 14px;
    text-align: left;
    transition:
      background var(--dur-fast),
      box-shadow var(--dur-fast);
  }
  .candidate:hover {
    background: var(--fill-1);
  }
  .candidate.on {
    background: var(--blue-soft);
    box-shadow: inset 0 0 0 1.5px var(--blue);
  }
  .name {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
  .plus {
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: var(--r-icon);
    background: var(--fill-2);
  }
  .none {
    padding: 12px 8px;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .modes {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  .mode {
    display: grid;
    gap: 2px;
    padding: 12px 14px;
    border-radius: var(--r-tile);
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
    text-align: left;
    transition:
      transform 0.35s var(--spring),
      background var(--dur-fast),
      box-shadow var(--dur-fast);
  }
  .mode:active,
  .quota:active,
  .day:active {
    transform: scale(0.94);
  }
  .mode.on,
  .quota.on {
    background: var(--blue-soft);
    box-shadow: inset 0 0 0 1.5px var(--blue);
  }
  .label {
    font-weight: 600;
  }
  .hint {
    font-size: var(--fs-caption);
    color: var(--fg-2);
  }
  .times {
    display: flex;
    align-items: end;
    gap: 12px;
    margin-top: 14px;
  }
  .times label {
    flex: 1;
    display: grid;
    gap: 6px;
    font-size: var(--fs-caption);
    color: var(--fg-2);
  }
  select {
    height: 42px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--r-tile);
    background: var(--fill-2);
    box-shadow: inset 0 0 0 0.5px var(--line);
    color: var(--fg);
    font: inherit;
    font-weight: 600;
  }
  select:focus-visible {
    outline: 2px solid var(--blue);
  }
  .arrow {
    padding-bottom: 10px;
    color: var(--fg-3);
  }
  .times.more {
    margin-top: 8px;
  }
  .remove {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    margin-bottom: 5px;
    border-radius: 50%;
    color: var(--fg-3);
    transition:
      background var(--dur-fast),
      color var(--dur-fast);
  }
  .remove:hover:not(:disabled) {
    background: var(--fill-2);
    color: var(--fg);
  }
  .add-slot {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-top: 10px;
    padding: 6px 2px;
    font-size: var(--fs-label);
    font-weight: 600;
    color: var(--blue);
  }
  .quotas {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 6px;
    margin-top: 14px;
  }
  .quotas.waits {
    grid-template-columns: repeat(4, minmax(0, 1fr));
    margin-top: 0;
  }
  .quota.level {
    display: grid;
    align-content: center;
    gap: 1px;
    height: 52px;
    padding: 0 4px;
  }
  .quota.level small {
    font-size: 11px;
    font-weight: 500;
    color: var(--fg-2);
  }
  .mode:disabled,
  .quota:disabled,
  .day:disabled,
  select:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .locked {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    margin: 16px 0 0;
    padding: 12px 14px;
    border-radius: var(--r-tile);
    background: var(--blue-soft);
    color: var(--fg);
    font-size: var(--fs-label);
    line-height: 1.45;
  }
  .locked :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--blue);
  }
  .quota {
    height: 42px;
    border-radius: var(--r-tile);
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
    font-size: var(--fs-label);
    font-weight: 600;
    transition:
      transform 0.35s var(--spring),
      background var(--dur-fast),
      box-shadow var(--dur-fast);
  }
  .note {
    margin: 10px 0 0;
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
  .days {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 6px;
    margin-top: 14px;
  }
  .day {
    height: 38px;
    border-radius: 50%;
    aspect-ratio: 1;
    justify-self: center;
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
    font-weight: 600;
    color: var(--fg-2);
    transition:
      transform 0.35s var(--spring),
      background var(--dur-fast),
      color var(--dur-fast);
  }
  .day.on {
    background: var(--blue);
    color: var(--on-accent);
  }
  .error {
    margin: 14px 0 0;
    font-size: var(--fs-label);
    color: var(--red);
  }
  .actions {
    display: flex;
    gap: 10px;
    margin-top: 22px;
  }
  .actions button {
    flex: 1;
    height: 48px;
    border-radius: var(--r-pill);
    font-weight: 600;
    transition: transform 0.35s var(--spring);
  }
  .actions button:active {
    transform: scale(0.95);
  }
  .ghost {
    background: var(--fill-2);
    box-shadow: inset 0 1px 0 var(--glass-highlight);
  }
  .go {
    background: var(--blue);
    color: var(--on-accent);
    box-shadow: inset 0 1px 0 var(--glass-rim-strong);
  }
  .delete {
    flex: 0 0 auto !important;
    padding: 0 16px;
    color: var(--red);
  }
</style>
