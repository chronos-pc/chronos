<script lang="ts">
  /** A slider on glass: the part before the knob takes the accent color. */
  let {
    value,
    min = 0,
    max = 100,
    step = 1,
    label,
    valuetext,
    oninput,
    onchange,
  }: {
    value: number;
    min?: number;
    max?: number;
    step?: number;
    label: string;
    /** Read by screen readers, e.g. "70 %". */
    valuetext?: string;
    oninput: (value: number) => void;
    onchange?: (value: number) => void;
  } = $props();

  const filled = $derived(`${((value - min) / (max - min)) * 100}%`);
</script>

<input
  class="slider"
  type="range"
  {min}
  {max}
  {step}
  {value}
  aria-label={label}
  aria-valuetext={valuetext}
  style:--filled={filled}
  oninput={(event) => oninput(Number(event.currentTarget.value))}
  onchange={(event) => onchange?.(Number(event.currentTarget.value))}
/>

<style>
  .slider {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 28px;
    margin: 0;
    background: transparent;
    cursor: pointer;
  }
  .slider::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: var(--r-pill);
    background: linear-gradient(90deg, var(--blue) var(--filled), var(--fill-2) var(--filled));
  }
  .slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 22px;
    height: 22px;
    margin-top: -8px;
    border-radius: 50%;
    background: var(--knob);
    box-shadow: var(--shadow-knob);
    transition: transform 0.35s var(--spring);
  }
  .slider:active::-webkit-slider-thumb {
    transform: scale(1.18);
  }
  .slider:focus-visible {
    outline: none;
  }
  .slider:focus-visible::-webkit-slider-thumb {
    outline: 2px solid var(--blue);
    outline-offset: 2px;
  }
</style>
