<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';
  import { toast } from '../lib/toast.svelte';
</script>

<div class="toast glass" class:show={toast.visible} role="status" aria-live="polite">
  <span class="badge" style:color={toast.color}><Icon name={toast.icon} size={15} /></span>
  <span>{t(toast.text)}</span>
</div>

<style>
  .toast {
    position: fixed;
    top: 18px;
    left: 50%;
    z-index: 60;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 18px 12px 14px;
    border-radius: var(--r-pill);
    font-weight: 500;
    pointer-events: none;
    transform: translate(-50%, -160%) scale(0.9);
    transition: transform 0.6s var(--spring);
  }
  .toast.show {
    transform: translate(-50%, 0) scale(1);
  }
  .badge {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--fill-2);
  }
</style>
