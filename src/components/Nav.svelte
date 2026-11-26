<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';
  import logo from '../assets/app-icon.svg';
  import { play } from '../lib/sound';
  import { VIEWS, type View } from '../lib/views';

  let { active = $bindable('dashboard') }: { active?: View } = $props();

  // Item height (52px) + gap (6px): the pill slides by whole steps.
  const STEP = 58;
  const index = $derived(Math.max(0, VIEWS.findIndex((view) => view.id === active)));

  function select(id: View) {
    if (id === active) return;
    active = id;
    play('tap');
  }
</script>

<nav class="nav glass" aria-label={t('Navigation principale')}>
  <img class="logo" src={logo} alt="" width="44" height="44" draggable="false" />
  <div class="items">
    <div class="pill" style:transform={`translateY(${index * STEP}px)`}></div>
    {#each VIEWS as view (view.id)}
      <button
        class="item"
        class:on={view.id === active}
        aria-label={t(view.label)}
        aria-current={view.id === active ? 'page' : undefined}
        title={t(view.label)}
        onclick={() => select(view.id)}
      >
        <Icon name={view.icon} size={22} />
      </button>
    {/each}
  </div>
</nav>

<style>
  .nav {
    align-self: start;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 10px;
    border-radius: 38px;
  }
  .logo {
    display: block;
    width: 44px;
    height: 44px;
    margin-top: 4px;
  }
  /* The black and white style has no color at all, logo included. */
  :global([data-theme='mono']) .logo {
    filter: grayscale(1);
  }
  .items {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .pill {
    position: absolute;
    top: 0;
    left: 0;
    width: 52px;
    height: 52px;
    border-radius: 18px;
    background: var(--fill-2);
    box-shadow: inset 0 1px 0 var(--edge-light);
    transition: transform var(--dur) var(--spring);
  }
  .item {
    position: relative;
    z-index: 1;
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    border-radius: 18px;
    color: var(--fg-2);
    transition:
      color var(--dur-fast),
      transform 0.35s var(--spring);
  }
  .item:hover,
  .item.on {
    color: var(--fg);
  }
  .item:active {
    transform: scale(0.9);
  }
</style>
