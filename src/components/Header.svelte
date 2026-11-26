<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';
  import Segmented from './Segmented.svelte';
  import { isPreview } from '../lib/api';
  import { formatToday } from '../lib/format';
  import { PERIODS } from '../lib/periods';
  import { prefs, toggleMute } from '../lib/prefs.svelte';
  import { showToast } from '../lib/toast.svelte';
  import type { Period, TrackerStatus } from '../lib/types';

  let {
    period = $bindable('day'),
    status,
    focusLabel,
    focusRunning,
    onfocus,
    onsummary,
  }: {
    period?: Period;
    status: TrackerStatus;
    focusLabel: string;
    focusRunning: boolean;
    onfocus: () => void;
    onsummary: () => void;
  } = $props();

  const today = formatToday();
  const live = $derived(describe(status));

  function describe(current: TrackerStatus): { text: string; on: boolean } {
    if (isPreview) return { text: t("Données d'exemple · aperçu dans le navigateur"), on: false };
    switch (current.state) {
      case 'active':
        return { text: current.app ? `${t('Suivi actif')} · ${current.app}` : t('Suivi actif'), on: true };
      case 'idle':
        return { text: t('En veille · aucune activité depuis 3 min'), on: false };
      case 'locked':
        return { text: t('En veille · session verrouillée'), on: false };
      default:
        return { text: t('Démarrage du suivi…'), on: false };
    }
  }

  function toggleSound() {
    toggleMute();
    const on = prefs.volume > 0;
    showToast(on ? t('Sons activés · {n} %', { n: prefs.volume }) : t('Sons coupés'), on ? 'sound' : 'mute', 'var(--blue)');
  }
</script>

<header class="header" data-tauri-drag-region>
  <div class="titles" data-tauri-drag-region>
    <h1 data-tauri-drag-region>{today}</h1>
    <p class="sub" data-tauri-drag-region title={live.text}>
      <span class="dot" class:on={live.on}></span>{live.text}
    </p>
  </div>
  <div class="tools">
    <Segmented bind:value={period} options={PERIODS} />
    <button
      class="icon-button glass"
      aria-label={prefs.volume > 0 ? t('Couper les sons') : t('Activer les sons')}
      title={prefs.volume > 0 ? t('Couper les sons') : t('Activer les sons')}
      onclick={toggleSound}
    >
      <Icon name={prefs.volume > 0 ? 'sound' : 'mute'} size={19} />
    </button>
    <button class="icon-button glass" aria-label={t('Bilan de la semaine')} title={t('Bilan de la semaine')} onclick={onsummary}>
      <Icon name="bars" size={19} />
    </button>
    <button class="cta" class:running={focusRunning} onclick={onfocus}>
      <Icon name="bolt" size={16} />
      <span>{focusLabel}</span>
    </button>
  </div>
</header>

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
    max-width: 52ch;
    margin: 3px 0 0;
    overflow: hidden;
    font-size: var(--fs-label);
    color: var(--fg-2);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-right: 8px;
    border-radius: 50%;
    background: var(--fg-3);
    vertical-align: 1px;
    transition: background var(--dur-fast);
  }
  .dot.on {
    background: var(--green);
    animation: pulse 2.4s var(--ease) infinite;
  }
  @keyframes pulse {
    0% {
      box-shadow: 0 0 0 0 var(--green-edge);
    }
    70%,
    100% {
      box-shadow: 0 0 0 7px transparent;
    }
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .icon-button {
    width: 42px;
    height: 42px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    transition: transform 0.35s var(--spring);
  }
  .icon-button:active {
    transform: scale(0.88);
  }
  .cta {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 42px;
    padding: 0 18px;
    border-radius: var(--r-pill);
    background: var(--blue);
    color: var(--on-accent);
    font-weight: 600;
    box-shadow:
      inset 0 1px 0 var(--glass-rim-strong),
      0 8px 24px -8px var(--blue-glow);
    transition:
      transform 0.35s var(--spring),
      filter 0.2s,
      background 0.3s,
      color 0.3s;
  }
  .cta:hover {
    filter: brightness(1.08);
  }
  .cta:active {
    transform: scale(0.94);
  }
  .cta.running {
    background: var(--green-soft);
    color: var(--green);
    box-shadow: inset 0 0 0 1px var(--green-edge);
  }
</style>
