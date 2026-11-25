<script lang="ts">
  let { checked, label, onchange }: { checked: boolean; label: string; onchange: () => void } = $props();
</script>

<button class="switch" role="switch" aria-checked={checked} aria-label={label} onclick={onchange}></button>

<style>
  .switch {
    position: relative;
    flex: none;
    width: 51px;
    height: 31px;
    border-radius: var(--r-pill);
    background: var(--switch-off);
    transition: background 0.3s;
  }
  .switch::after {
    content: '';
    position: absolute;
    top: 2px;
    left: 2px;
    width: 27px;
    height: 27px;
    border-radius: 50%;
    background: var(--knob);
    box-shadow: var(--shadow-knob);
    transition:
      transform 0.45s var(--spring),
      width 0.2s var(--ease);
  }
  /* The knob stretches while pressed, like iOS. */
  .switch:active::after {
    width: 33px;
  }
  .switch[aria-checked='true'] {
    background: var(--green);
  }
  .switch[aria-checked='true']::after {
    transform: translateX(20px);
    background: var(--knob-on);
  }
  .switch[aria-checked='true']:active::after {
    transform: translateX(14px);
  }
</style>
