<script lang="ts" generics="T extends string">
  import { t } from '../lib/i18n.svelte';
  import { play } from '../lib/sound';

  let { value = $bindable(), options }: { value: T; options: { value: T; label: string }[] } = $props();

  const index = $derived(Math.max(0, options.findIndex((option) => option.value === value)));

  function pick(next: T) {
    if (next === value) return;
    value = next;
    play('segment');
  }
</script>

<div class="segmented glass" role="tablist" style:--count={options.length}>
  <div class="thumb" style:transform={`translateX(${index * 100}%)`}></div>
  {#each options as option (option.value)}
    <button
      role="tab"
      aria-selected={option.value === value}
      class:on={option.value === value}
      onclick={() => pick(option.value)}
    >
      {t(option.label)}
    </button>
  {/each}
</div>

<style>
  .segmented {
    display: grid;
    grid-template-columns: repeat(var(--count), 1fr);
    padding: 4px;
    border-radius: var(--r-pill);
  }
  /* Equal segments, like iOS: the thumb moves by exactly one segment width. */
  .thumb {
    position: absolute;
    top: 4px;
    bottom: 4px;
    left: 4px;
    width: calc((100% - 8px) / var(--count));
    border-radius: var(--r-pill);
    background: var(--fill-3);
    box-shadow: var(--shadow-thumb);
    transition: transform var(--dur) var(--spring);
  }
  button {
    position: relative;
    z-index: 1;
    padding: 8px 16px;
    border-radius: var(--r-pill);
    font-size: var(--fs-label);
    font-weight: 500;
    color: var(--fg-2);
    transition: color var(--dur-fast);
  }
  button:hover,
  button.on {
    color: var(--fg);
  }
</style>
