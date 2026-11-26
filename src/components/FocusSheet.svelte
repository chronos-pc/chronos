<script lang="ts">
  import { plural } from '../lib/i18n.svelte';
  import { t } from '../lib/i18n.svelte';
  import { fade } from 'svelte/transition';
  import { formatMinutes } from '../lib/format';
  import { play } from '../lib/sound';
  import { sheetIn, sheetOut } from '../lib/transitions';

  /** `count`: how many apps and websites the block list holds. */
  let {
    open = $bindable(false),
    count,
    onstart,
  }: { open?: boolean; count: number; onstart: (minutes: number) => void } = $props();

  const CHOICES = [25, 60, 120];
  let minutes = $state(60);

  function close() {
    open = false;
    play('close');
  }

  function start() {
    open = false;
    onstart(minutes);
  }

  function choose(value: number) {
    minutes = value;
    play('tap');
  }

  function onkeydown(event: KeyboardEvent) {
    if (open && event.key === 'Escape') close();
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
    <div class="sheet glass" role="dialog" aria-modal="true" aria-labelledby="focus-title" in:sheetIn out:sheetOut>
      <h3 id="focus-title">{t('Lancer une session Focus')}</h3>
      {#if count > 0}
        <p>
          {plural(
            count,
            'Le site ou logiciel de ta liste de blocage sera en pause pendant la durée choisie, même si tu l\'as désactivé.',
            'Les {n} sites et logiciels de ta liste de blocage seront en pause pendant la durée choisie, même ceux que tu as désactivés.',
          )}
        </p>
      {:else}
        <p>
          {t("Ta liste de blocage est vide : ajoute d'abord des sites ou des logiciels dans la page Blocages, sinon le Focus n'aura rien à mettre en pause.")}
        </p>
      {/if}
      <div class="choices">
        {#each CHOICES as value (value)}
          <button class="choice" class:on={value === minutes} onclick={() => choose(value)}>
            {formatMinutes(value)}
          </button>
        {/each}
      </div>
      <div class="actions">
        <button class="ghost" onclick={close}>{t('Annuler')}</button>
        <button class="go" onclick={start}>{t('Lancer')}</button>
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
    width: min(400px, 100%);
    padding: 26px;
    border-radius: var(--r-sheet);
  }
  h3 {
    margin: 0 0 4px;
    font-size: var(--fs-sheet);
    font-weight: 600;
    letter-spacing: -0.3px;
  }
  p {
    margin: 0 0 20px;
    line-height: 1.5;
    color: var(--fg-2);
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    margin-bottom: 22px;
  }
  .choice {
    height: 56px;
    border-radius: var(--r-tile);
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
    font-size: 15px;
    font-weight: 600;
    transition:
      transform 0.35s var(--spring),
      background var(--dur-fast),
      box-shadow var(--dur-fast);
  }
  .choice:active {
    transform: scale(0.93);
  }
  .choice.on {
    background: var(--blue-soft);
    box-shadow: inset 0 0 0 1.5px var(--blue);
  }
  .actions {
    display: flex;
    gap: 10px;
  }
  .actions button {
    flex: 1;
    height: 50px;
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
