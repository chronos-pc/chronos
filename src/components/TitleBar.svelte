<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';
  import { play } from '../lib/sound';
  import { closeWindow, isTauri, minimizeWindow, toggleMaximizeWindow } from '../lib/window';
</script>

<!-- Invisible strip at the top of the window: drag it to move the window. -->
<div class="titlebar" data-tauri-drag-region>
  {#if isTauri}
    <div class="controls">
      <button class="control" aria-label={t('Réduire')} title={t('Réduire')} onclick={() => { play('tap'); minimizeWindow(); }}>
        <Icon name="minimize" size={14} stroke={1.6} />
      </button>
      <button class="control" aria-label={t('Agrandir')} title={t('Agrandir')} onclick={() => { play('tap'); toggleMaximizeWindow(); }}>
        <Icon name="maximize" size={12} stroke={1.6} />
      </button>
      <button class="control close" aria-label={t('Fermer')} title={t("Fermer (l'appli reste près de l'horloge)")} onclick={() => { play('close'); closeWindow(); }}>
        <Icon name="close" size={14} stroke={1.6} />
      </button>
    </div>
  {/if}
</div>

<style>
  .titlebar {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    z-index: 40;
    height: 40px;
    display: flex;
    justify-content: flex-end;
    align-items: flex-start;
  }
  .controls {
    display: flex;
    gap: 2px;
    padding: 6px 8px;
  }
  .control {
    width: 40px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    color: var(--fg-2);
    transition:
      background var(--dur-fast),
      color var(--dur-fast),
      transform 0.35s var(--spring);
  }
  .control:hover {
    background: var(--fill-2);
    color: var(--fg);
  }
  .control:active {
    transform: scale(0.9);
  }
  .control.close:hover {
    background: var(--red);
    color: var(--on-accent);
  }
</style>
