<script lang="ts">
  /* The Chronos logo in the app, colored by the chosen style (--logo-1 … --logo-4,
     src/styles/themes.css). The Windows icons use the same drawing in black and white. */
  import { CHECK, CHECK_STROKE, RING, SIZE, TILE, between, ringPieces } from '../lib/logo';

  let { size = 44 }: { size?: number } = $props();

  const VARS = ['var(--logo-1)', 'var(--logo-2)', 'var(--logo-3)', 'var(--logo-4)'];
  const pieces = ringPieces().map((piece) => {
    const { from, to, mix } = between(piece.at);
    const share = Math.round((1 - mix) * 100);
    return { d: piece.d, color: `color-mix(in oklch, ${VARS[from]} ${share}%, ${VARS[to]})` };
  });
  const id = `logo-${Math.random().toString(36).slice(2, 8)}`;
</script>

<svg class="logo" viewBox="0 0 {SIZE} {SIZE}" width={size} height={size} aria-hidden="true">
  <defs>
    <linearGradient id="{id}-tile" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#2a2a31" />
      <stop offset="1" stop-color="#0a0a0d" />
    </linearGradient>
    <radialGradient id="{id}-shine" cx="0.28" cy="0.1" r="0.85">
      <stop offset="0" stop-color="#ffffff" stop-opacity="0.16" />
      <stop offset="1" stop-color="#ffffff" stop-opacity="0" />
    </radialGradient>
    <radialGradient id="{id}-tint" cx="0.8" cy="0.85" r="0.7">
      <stop offset="0" style:stop-color="var(--logo-3)" stop-opacity="0.22" />
      <stop offset="1" style:stop-color="var(--logo-3)" stop-opacity="0" />
    </radialGradient>
    <linearGradient id="{id}-rim" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#ffffff" stop-opacity="0.5" />
      <stop offset="0.45" stop-color="#ffffff" stop-opacity="0.05" />
      <stop offset="1" stop-color="#ffffff" stop-opacity="0.2" />
    </linearGradient>
    <filter id="{id}-glow" x="-30%" y="-30%" width="160%" height="160%">
      <feGaussianBlur stdDeviation="22" />
    </filter>
  </defs>
  <rect x={TILE.x} y={TILE.y} width={TILE.size} height={TILE.size} rx={TILE.radius} fill="url(#{id}-tile)" />
  <rect x={TILE.x} y={TILE.y} width={TILE.size} height={TILE.size} rx={TILE.radius} fill="url(#{id}-tint)" />
  <rect x={TILE.x} y={TILE.y} width={TILE.size} height={TILE.size} rx={TILE.radius} fill="url(#{id}-shine)" />
  <rect
    x={TILE.x + 4}
    y={TILE.y + 4}
    width={TILE.size - 8}
    height={TILE.size - 8}
    rx={TILE.radius - 4}
    fill="none"
    stroke="url(#{id}-rim)"
    stroke-width="8"
  />
  <!-- Glow: the same ring, blurred, behind it. -->
  <g fill="none" stroke-width={RING.stroke * 1.6} stroke-linecap="round" filter="url(#{id}-glow)" opacity="0.75">
    {#each pieces as piece, i (i)}
      <path d={piece.d} style:stroke={piece.color} />
    {/each}
  </g>
  <g fill="none" stroke-width={RING.stroke} stroke-linecap="round">
    {#each pieces as piece, i (i)}
      <path d={piece.d} style:stroke={piece.color} />
    {/each}
  </g>
  <path
    d={CHECK}
    fill="none"
    stroke="#ececf1"
    stroke-width={CHECK_STROKE}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
</svg>

<style>
  .logo {
    display: block;
    flex: none;
  }
</style>
