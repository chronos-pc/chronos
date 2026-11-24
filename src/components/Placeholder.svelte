<script lang="ts">
  import Icon from './Icon.svelte';
  import { spotlight } from '../lib/actions';
  import type { IconName } from '../lib/icons';

  let { icon, title, text }: { icon: IconName; title: string; text: string } = $props();
</script>

<header class="header" data-tauri-drag-region>
  <h1 data-tauri-drag-region>{title}</h1>
</header>
<section class="card glass spot placeholder" use:spotlight>
  <div class="icon"><Icon name={icon} size={26} /></div>
  <h2>{title}</h2>
  <p>{text}</p>
</section>

<style>
  .header {
    margin-bottom: 20px;
  }
  h1 {
    margin: 0;
    padding: 8px 0 15px;
    font-size: var(--fs-title);
    font-weight: 600;
    letter-spacing: -0.6px;
  }
  .placeholder {
    height: auto;
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 48px 32px;
    text-align: center;
  }
  .icon {
    width: 64px;
    height: 64px;
    margin-bottom: 6px;
    display: grid;
    place-items: center;
    border-radius: 20px;
    background: var(--fill-2);
    box-shadow: inset 0 1px 0 var(--edge-light);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-sheet);
    font-weight: 600;
    letter-spacing: -0.3px;
  }
  p {
    max-width: 46ch;
    margin: 0;
    line-height: 1.5;
    color: var(--fg-2);
  }
</style>
