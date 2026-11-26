<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { fade } from 'svelte/transition';
  import AppIcon from './AppIcon.svelte';
  import { sheetIn, sheetOut } from '../lib/transitions';
  import type { AppBlocked } from '../lib/types';

  /** Shown when the app closed a paused program. */
  let {
    notice,
    onsnooze,
    onclose,
  }: { notice: AppBlocked | null; onsnooze: (notice: AppBlocked) => void; onclose: () => void } = $props();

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
      <p class="note">{t('Le logiciel a été fermé. Tu peux le rouvrir en levant la pause un moment.')}</p>
      <div class="actions">
        <button class="ghost" onclick={() => onsnooze(notice)}>{t('Débloquer 5 min')}</button>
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
  .go {
    background: var(--blue);
    color: var(--on-accent);
    box-shadow: inset 0 1px 0 var(--glass-rim-strong);
  }
</style>
