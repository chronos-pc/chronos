<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  /*
   * The notification card, alone in its own small window (label "notice") in the corner
   * of the screen. The Rust side (src-tauri/src/notices.rs) decides what to show and
   * when; this page draws it, measures it so the window fits, and reports the answer.
   */
  import { onMount, tick } from 'svelte';
  import Icon from './Icon.svelte';
  import { ICONS, type IconName } from '../lib/icons';
  import { play, type SoundName } from '../lib/sound';
  import type { Notice } from '../lib/types';
  import { isTauri } from '../lib/window';

  /** Room around the card for its shadow (the window is transparent there). */
  const PAD = 14;

  let notice = $state<Notice | null>(null);
  let card = $state<HTMLElement>();
  let hovering = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let started = 0;
  let left = 0;

  async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T | undefined> {
    if (!isTauri) return undefined;
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(command, args);
  }

  async function show(next: Notice | null | undefined) {
    if (!next) return;
    clearTimeout(timer);
    notice = next;
    await tick();
    const height = Math.ceil((card?.getBoundingClientRect().height ?? 120) + PAD * 2);
    await invoke('notice_layout', { id: next.id, height });
    play(next.sound as SoundName);
    left = next.timeout * 1000;
    if (left > 0 && !hovering) countDown();
  }

  /** The card hides by itself, but never while the pointer is on it. */
  function countDown() {
    clearTimeout(timer);
    if (!notice || left <= 0) return;
    started = performance.now();
    const id = notice.id;
    timer = setTimeout(() => void dismiss(id), left);
  }

  function hold() {
    hovering = true;
    if (!notice?.timeout) return;
    clearTimeout(timer);
    left = Math.max(2000, left - (performance.now() - started));
  }

  function release() {
    hovering = false;
    if (notice?.timeout) countDown();
  }

  async function dismiss(id: number) {
    clearTimeout(timer);
    if (notice?.id === id) notice = null;
    await invoke('notice_dismiss', { id });
  }

  async function answer(action: string) {
    if (!notice) return;
    const id = notice.id;
    clearTimeout(timer);
    play('tap');
    notice = null;
    try {
      await invoke('notice_action', { id, action });
    } catch (error) {
      console.error(error);
    }
  }

  function glyphOf(name: string): IconName {
    return (name in ICONS ? name : 'bolt') as IconName;
  }

  onMount(() => {
    document.documentElement.classList.add('notice-window');
    document.documentElement.style.background = 'transparent';
    let stop: (() => void) | undefined;
    if (isTauri) {
      void invoke<Notice | null>('get_notice').then(show);
      void import('@tauri-apps/api/event').then(({ listen }) =>
        listen<Notice>('notice', (event) => void show(event.payload)).then((unlisten) => (stop = unlisten)),
      );
    } else {
      // Browser preview: an example card.
      void show({
        id: 1,
        glyph: 'coffee',
        title: '45 min sur youtube.com',
        body: 'Ça fait un moment. Une petite pause pour tes yeux ?',
        image: null,
        actions: [
          { id: 'dismiss', label: 'OK' },
          { id: 'later:1', label: 'Dans 10 min' },
        ],
        sound: 'notice',
        timeout: 0,
      });
    }
    return () => {
      clearTimeout(timer);
      stop?.();
    };
  });
</script>

<div class="stage" style:padding="{PAD}px">
  {#if notice}
    {#key notice.id}
      <article
        class="card"
        bind:this={card}
        onpointerenter={hold}
        onpointerleave={release}
        aria-live="polite"
      >
        <div class="head">
          {#if notice.image}
            <img class="image" src={notice.image} alt="" draggable="false" />
          {:else}
            <span class="glyph"><Icon name={glyphOf(notice.glyph)} size={20} /></span>
          {/if}
          <div class="text">
            <p class="brand">{t('Chronos')}</p>
            <h1>{notice.title}</h1>
            <p class="body">{notice.body}</p>
          </div>
          <button class="close" aria-label={t('Fermer')} onclick={() => notice && dismiss(notice.id)}>
            <Icon name="close" size={14} stroke={2.2} />
          </button>
        </div>
        {#if notice.actions.length}
          <div class="actions">
            {#each notice.actions as action, i (action.id)}
              <button class:primary={i === 0} onclick={() => answer(action.id)}>{action.label}</button>
            {/each}
          </div>
        {/if}
        {#if notice.timeout > 0}
          <span class="time" class:paused={hovering} style:animation-duration="{notice.timeout}s"></span>
        {/if}
      </article>
    {/key}
  {/if}
</div>

<style>
  :global(html.notice-window),
  :global(html.notice-window body) {
    background: transparent;
  }
  .stage {
    position: fixed;
    inset: 0 0 auto 0;
  }
  .card {
    position: relative;
    overflow: hidden;
    padding: 14px 14px 14px 16px;
    border-radius: 20px;
    background: color-mix(in srgb, var(--bg) 70%, var(--notice-mix));
    box-shadow:
      inset 0 0 0 0.5px rgb(255 255 255 / 0.14),
      0 10px 28px rgb(0 0 0 / 0.45),
      0 2px 6px rgb(0 0 0 / 0.3);
    animation: arrive 0.5s var(--spring) both;
  }
  /* A hint of the chosen style's colors, like the app's halos. */
  .card::before {
    content: '';
    position: absolute;
    inset: -40% 40% 20% -30%;
    background: radial-gradient(closest-side, var(--halo-1), transparent);
    opacity: 0.22;
    pointer-events: none;
  }
  @keyframes arrive {
    from {
      opacity: 0;
      transform: translateY(16px) scale(0.97);
    }
  }
  .head {
    position: relative;
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) 24px;
    gap: 12px;
    align-items: start;
  }
  .image,
  .glyph {
    width: 40px;
    height: 40px;
    border-radius: var(--r-icon);
  }
  .image {
    object-fit: cover;
  }
  .glyph {
    display: grid;
    place-items: center;
    background: var(--blue-soft);
    color: var(--blue);
  }
  .text {
    min-width: 0;
  }
  .brand {
    margin: 0 0 1px;
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.2px;
    color: var(--fg-3);
  }
  h1 {
    margin: 0;
    font-size: 14.5px;
    font-weight: 600;
    letter-spacing: -0.2px;
    line-height: 1.3;
  }
  .body {
    margin: 3px 0 0;
    font-size: 13px;
    line-height: 1.4;
    color: var(--fg-2);
  }
  .close {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    color: var(--fg-3);
    transition:
      background var(--dur-fast),
      color var(--dur-fast);
  }
  .close:hover {
    background: var(--fill-1);
    color: var(--fg);
  }
  .actions {
    position: relative;
    display: flex;
    gap: 8px;
    margin: 12px 0 0 52px;
  }
  .actions button {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 12px;
    border-radius: 999px;
    font-size: 13px;
    font-weight: 600;
    background: var(--fill-2);
    transition: transform 0.3s var(--spring);
  }
  .actions button:active {
    transform: scale(0.96);
  }
  .actions .primary {
    background: var(--blue);
    color: var(--on-accent);
  }
  /* Time left before the card hides by itself. */
  .time {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 2px;
    width: 100%;
    background: var(--fg-3);
    opacity: 0.35;
    transform-origin: left;
    animation: shrink linear forwards;
  }
  .time.paused {
    animation-play-state: paused;
  }
  @keyframes shrink {
    to {
      transform: scaleX(0);
    }
  }
</style>
