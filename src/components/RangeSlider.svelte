<script lang="ts">
  /*
   * A range picked on a track with two handles: drag a handle to widen or narrow it, the
   * middle to move it, or press the track to bring it there. Values are fractions of the
   * track (0 to 1); a vertical track counts from the bottom. Arrow keys move a focused
   * handle or the whole range (Shift: bigger steps).
   */
  import type { Snippet } from 'svelte';

  interface Props {
    lo: number;
    hi: number;
    /** Narrowest and widest range, as fractions of the track. */
    min?: number;
    max?: number;
    vertical?: boolean;
    /** Spoken names of the two handles and of the range. */
    labels: { lo: string; hi: string; range: string };
    /** Spoken value of a place on the track. */
    describe?: (at: number) => string;
    onchange: (lo: number, hi: number) => void;
    /** Drawn inside the track, behind the range (an overview of the data). */
    children?: Snippet;
  }

  let {
    lo,
    hi,
    min = 0.02,
    max = 1,
    vertical = false,
    labels,
    describe = (at: number) => `${Math.round(at * 100)} %`,
    onchange,
    children,
  }: Props = $props();

  type Grip = 'lo' | 'hi' | 'move';

  let track: HTMLDivElement;
  let drag: { id: number; grip: Grip; grab: number; lo: number; hi: number } | null = null;
  let active = $state<Grip | null>(null);

  const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

  /** Place on the track under the pointer. */
  function at(event: PointerEvent): number {
    const box = track.getBoundingClientRect();
    const place = vertical ? 1 - (event.clientY - box.top) / box.height : (event.clientX - box.left) / box.width;
    return clamp(place, 0, 1);
  }

  /** New range when `grip` is taken to `place` (for 'move': moved by `place` - `grab`). */
  function moved(grip: Grip, place: number, from: { lo: number; hi: number }, grab = place): [number, number] {
    const width = from.hi - from.lo;
    if (grip === 'lo') return [clamp(place, Math.max(0, from.hi - max), from.hi - min), from.hi];
    if (grip === 'hi') return [from.lo, clamp(place, from.lo + min, Math.min(1, from.lo + max))];
    const next = clamp(from.lo + place - grab, 0, 1 - width);
    return [next, next + width];
  }

  function start(event: PointerEvent, grip: Grip) {
    if (event.button !== 0) return;
    event.stopPropagation();
    event.preventDefault();
    const place = at(event);
    let range = { lo, hi };
    if (grip === 'move' && event.currentTarget === track) {
      // Pressed beside the range: bring its middle there, then keep following the pointer.
      const width = hi - lo;
      const next = clamp(place - width / 2, 0, 1 - width);
      range = { lo: next, hi: next + width };
      onchange(range.lo, range.hi);
    }
    drag = { id: event.pointerId, grip, grab: place, ...range };
    active = grip;
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
  }

  function follow(event: PointerEvent) {
    if (!drag || drag.id !== event.pointerId) return;
    const [nextLo, nextHi] = moved(drag.grip, at(event), drag, drag.grab);
    onchange(nextLo, nextHi);
  }

  function end(event: PointerEvent) {
    if (drag?.id !== event.pointerId) return;
    drag = null;
    active = null;
  }

  function key(event: KeyboardEvent, grip: Grip) {
    const step = event.shiftKey ? 0.1 : 0.02;
    const forward = vertical ? 'ArrowUp' : 'ArrowRight';
    const back = vertical ? 'ArrowDown' : 'ArrowLeft';
    let by = 0;
    if (event.key === forward || event.key === 'PageUp') by = event.key === 'PageUp' ? 0.1 : step;
    else if (event.key === back || event.key === 'PageDown') by = event.key === 'PageDown' ? -0.1 : -step;
    else if (event.key === 'Home') by = -1;
    else if (event.key === 'End') by = 1;
    else return;
    event.preventDefault();
    const place = grip === 'lo' ? lo + by : grip === 'hi' ? hi + by : lo + by;
    const [nextLo, nextHi] = moved(grip, place, { lo, hi }, grip === 'move' ? lo : place);
    onchange(nextLo, nextHi);
  }

  const percent = (value: number) => Math.round(value * 100);
</script>

<div
  class="track"
  class:vertical
  class:dragging={active !== null}
  bind:this={track}
  role="presentation"
  onpointerdown={(event) => start(event, 'move')}
  onpointermove={follow}
  onpointerup={end}
  onpointercancel={end}
  style:--lo={lo}
  style:--hi={hi}
>
  {#if children}<div class="overview">{@render children()}</div>{/if}
  <div class="shade before"></div>
  <div class="shade after"></div>
  <div
    class="range"
    class:active={active === 'move'}
    role="slider"
    tabindex="0"
    aria-label={labels.range}
    aria-orientation={vertical ? 'vertical' : 'horizontal'}
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={percent((lo + hi) / 2)}
    aria-valuetext={`${describe(lo)} – ${describe(hi)}`}
    onpointerdown={(event) => start(event, 'move')}
    onkeydown={(event) => key(event, 'move')}
  ></div>
  <div
    class="grip lo"
    class:active={active === 'lo'}
    role="slider"
    tabindex="0"
    aria-label={labels.lo}
    aria-orientation={vertical ? 'vertical' : 'horizontal'}
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={percent(lo)}
    aria-valuetext={describe(lo)}
    onpointerdown={(event) => start(event, 'lo')}
    onkeydown={(event) => key(event, 'lo')}
  ></div>
  <div
    class="grip hi"
    class:active={active === 'hi'}
    role="slider"
    tabindex="0"
    aria-label={labels.hi}
    aria-orientation={vertical ? 'vertical' : 'horizontal'}
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={percent(hi)}
    aria-valuetext={describe(hi)}
    onpointerdown={(event) => start(event, 'hi')}
    onkeydown={(event) => key(event, 'hi')}
  ></div>
</div>

<style>
  .track {
    position: relative;
    width: 100%;
    height: 100%;
    border-radius: 10px;
    background: var(--fill-1);
    box-shadow: inset 0 0 0 0.5px var(--line);
    touch-action: none;
    user-select: none;
    cursor: pointer;
  }
  .overview {
    position: absolute;
    inset: 0;
    overflow: hidden;
    border-radius: inherit;
    pointer-events: none;
  }
  /* Outside the range: dimmed. */
  .shade {
    position: absolute;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    pointer-events: none;
  }
  .shade.before {
    inset: 0 auto 0 0;
    width: calc(var(--lo) * 100%);
    border-radius: 10px 0 0 10px;
  }
  .shade.after {
    inset: 0 0 0 auto;
    width: calc((1 - var(--hi)) * 100%);
    border-radius: 0 10px 10px 0;
  }
  .range {
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc(var(--lo) * 100%);
    width: calc((var(--hi) - var(--lo)) * 100%);
    border-radius: 8px;
    background: color-mix(in srgb, var(--fg) 9%, transparent);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--fg) 30%, transparent),
      0 0 14px color-mix(in srgb, var(--fg) 12%, transparent);
    cursor: grab;
    transition: background 0.2s;
  }
  .range:hover,
  .range.active {
    background: color-mix(in srgb, var(--fg) 14%, transparent);
  }
  .dragging,
  .dragging .range {
    cursor: grabbing;
  }
  /* Handles: a wide invisible grip around a small glowing bar. */
  .grip {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 16px;
    margin-left: -8px;
    cursor: ew-resize;
  }
  .grip.lo {
    left: calc(var(--lo) * 100%);
  }
  .grip.hi {
    left: calc(var(--hi) * 100%);
  }
  .grip::after {
    content: '';
    position: absolute;
    left: 50%;
    top: 50%;
    width: 4px;
    height: min(22px, 70%);
    translate: -50% -50%;
    border-radius: 3px;
    background: var(--fg);
    box-shadow: 0 0 8px color-mix(in srgb, var(--fg) 60%, transparent);
    transition:
      scale 0.3s var(--spring),
      background 0.2s;
  }
  .grip:hover::after,
  .grip.active::after {
    scale: 1.25;
  }
  .range:focus-visible,
  .grip:focus-visible {
    outline: 2px solid var(--blue);
    outline-offset: 2px;
  }

  /* Vertical: the same, turned a quarter (0 at the bottom). */
  .vertical .shade.before {
    inset: auto 0 0 0;
    width: auto;
    height: calc(var(--lo) * 100%);
    border-radius: 0 0 10px 10px;
  }
  .vertical .shade.after {
    inset: 0 0 auto 0;
    width: auto;
    height: calc((1 - var(--hi)) * 100%);
    border-radius: 10px 10px 0 0;
  }
  .vertical .range {
    top: auto;
    left: 0;
    right: 0;
    width: auto;
    bottom: calc(var(--lo) * 100%);
    height: calc((var(--hi) - var(--lo)) * 100%);
  }
  .vertical .grip {
    top: auto;
    left: 0;
    right: 0;
    width: auto;
    height: 16px;
    margin: 0 0 -8px;
    cursor: ns-resize;
  }
  .vertical .grip.lo {
    left: 0;
    bottom: calc(var(--lo) * 100%);
  }
  .vertical .grip.hi {
    left: 0;
    bottom: calc(var(--hi) * 100%);
  }
  .vertical .grip::after {
    width: min(22px, 70%);
    height: 4px;
  }
</style>
