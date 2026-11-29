<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { fade } from 'svelte/transition';
  import AppIcon from './AppIcon.svelte';
  import { clock } from '../lib/clock.svelte';
  import { formatCountdown } from '../lib/format';
  import { play } from '../lib/sound';
  import { sheetIn, sheetOut } from '../lib/transitions';
  import type { AppBlocked, Unlock } from '../lib/types';

  /** Shown when the app closed a paused program. With a wait, "Débloquer" counts down here
   *  (grey), then turns blue once the program may be opened again. */
  let {
    notice,
    onsnooze,
    onclose,
  }: {
    notice: AppBlocked | null;
    onsnooze: (notice: AppBlocked) => Promise<Unlock | null>;
    onclose: () => void;
  } = $props();

  /** When the unblock asked starts (unix seconds). */
  let unlockAt = $state<number | null>(null);
  let asking = $state(false);
  // Each notice comes with its own state (an unblock may already be on its way).
  $effect(() => {
    unlockAt = notice?.unlockAt ?? null;
    asking = false;
  });
  const left = $derived(unlockAt === null ? null : Math.max(0, unlockAt - clock.now));

  // The wait is over: one sound.
  let rang = false;
  $effect(() => {
    if (left === 0 && !rang) {
      rang = true;
      play('success');
    } else if (left !== 0) {
      rang = false;
    }
  });

  async function ask() {
    if (!notice || asking) return;
    asking = true;
    const unlock = await onsnooze(notice);
    asking = false;
    if (unlock) unlockAt = unlock.from;
  }

  function onkeydown(event: KeyboardEvent) {
    if (notice && event.key === 'Escape') onclose();
  }
</script>

<svelte:window {onkeydown} />

{#if notice}
  <div
    class="scrim"
    role="presentation"
    transition:fade={{ duration: 250 }}
    onclick={(event) => {
      if (event.target === event.currentTarget) onclose();
    }}
  >
    <div class="sheet glass" role="alertdialog" aria-modal="true" aria-labelledby="pause-title" in:sheetIn out:sheetOut>
      <div class="icon">
        <AppIcon category={notice.category} src={notice.icon} name={notice.name} />
      </div>
      <h3 id="pause-title">{t('{name} est en pause', { name: notice.name })}</h3>
      <p class="reason">{notice.reason}</p>
      <p class="note">
        {#if left === 0}
          {t('Tu peux rouvrir {name} pendant 5 minutes.', { name: notice.name })}
        {:else if left !== null}
          {t('Le déblocage se fera même si tu fermes cette fenêtre.')}
        {:else}
          {t('Le logiciel a été fermé. Tu peux le rouvrir en levant la pause un moment.')}
        {/if}
      </p>
      <div class="actions">
        {#if left === null}
          <button class="ghost" disabled={asking} onclick={ask}>
            {notice.waitMin > 0 ? t('Attendre {n} min puis débloquer', { n: notice.waitMin }) : t('Débloquer 5 min')}
          </button>
        {:else if left > 0}
          <button class="ghost waiting" disabled>{t('Déblocage dans {time}', { time: formatCountdown(left) })}</button>
        {:else}
          <button class="ready" disabled>{t('Débloqué pour 5 min')}</button>
        {/if}
        <button class="go" onclick={onclose}>{t('OK')}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 55;
    display: grid;
    place-items: center;
    padding: 24px;
    background: var(--scrim);
  }
  .sheet {
    width: min(380px, 100%);
    padding: 30px 26px 24px;
    border-radius: var(--r-sheet);
    text-align: center;
  }
  .icon {
    display: inline-block;
    margin-bottom: 14px;
    transform: scale(1.3);
  }
  h3 {
    margin: 0;
    font-size: var(--fs-sheet);
    font-weight: 600;
    letter-spacing: -0.3px;
  }
  .reason {
    margin: 6px 0 0;
    color: var(--fg-2);
  }
  .note {
    margin: 14px 0 0;
    font-size: var(--fs-caption);
    color: var(--fg-3);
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
  .go,
  .ready {
    background: var(--blue);
    color: var(--on-accent);
    box-shadow: inset 0 1px 0 var(--glass-rim-strong);
  }
  .actions button:disabled {
    cursor: default;
  }
  .waiting {
    opacity: 0.6;
    font-variant-numeric: tabular-nums;
  }
  .ready {
    animation: ready 0.5s var(--spring);
  }
  @keyframes ready {
    from {
      transform: scale(0.94);
    }
  }
</style>
