<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  /* Réglages → Navigateurs: is the extension talking to the app, and how to install it. */
  import { onMount } from 'svelte';
  import { slide } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import Icon from './Icon.svelte';
  import { spotlight } from '../lib/actions';
  import { fetchBrowsers, openExtensionFolder } from '../lib/api';
  import { formatDoneAt } from '../lib/format';
  import { play } from '../lib/sound';
  import { showToast } from '../lib/toast.svelte';
  import type { BrowserLink } from '../lib/types';

  /** The extension reports every 5 s: refresh often enough to see it connect. */
  const REFRESH_MS = 5000;

  let links = $state<BrowserLink[]>([]);
  let openId = $state<string | null>(null);

  const STEPS: Record<string, { folder: 'firefox' | 'chromium'; steps: string[]; note: string }> = {
    firefox: {
      folder: 'firefox',
      steps: [
        'Dans Firefox, ouvre la page about:debugging#/runtime/this-firefox',
        'Clique sur « Charger un module complémentaire temporaire… »',
        'Choisis le fichier manifest.json du dossier ouvert ci-dessous',
      ],
      note: "Tant que l'extension n'est pas signée par Mozilla, Firefox l'oublie quand il se ferme : refais ces étapes à chaque fois.",
    },
    chrome: {
      folder: 'chromium',
      steps: [
        'Dans Chrome, ouvre la page chrome://extensions',
        'Active « Mode développeur », en haut à droite',
        "Clique sur « Charger l'extension non empaquetée » et choisis le dossier ouvert ci-dessous",
      ],
      note: "Elle reste installée, même après un redémarrage. Chrome rappelle parfois qu'elle vient d'un développeur : c'est normal.",
    },
    edge: {
      folder: 'chromium',
      steps: [
        'Dans Edge, ouvre la page edge://extensions',
        'Active « Mode développeur », dans la colonne de gauche',
        "Clique sur « Charger l'extension décompressée » et choisis le dossier ouvert ci-dessous",
      ],
      note: 'Elle reste installée, même après un redémarrage.',
    },
    brave: {
      folder: 'chromium',
      steps: [
        'Dans Brave, ouvre la page brave://extensions',
        'Active « Mode développeur », en haut à droite',
        "Clique sur « Charger l'extension non empaquetée » et choisis le dossier ouvert ci-dessous",
      ],
      note: 'Elle reste installée, même après un redémarrage.',
    },
    opera: {
      folder: 'chromium',
      steps: [
        'Dans Opera ou Opera GX, ouvre la page opera://extensions',
        'Active « Mode développeur », en haut à droite',
        "Clique sur « Charger l'extension non empaquetée » et choisis le dossier ouvert ci-dessous",
      ],
      note: 'Elle reste installée, même après un redémarrage.',
    },
  };

  async function load() {
    try {
      links = await fetchBrowsers();
    } catch {
      /* keep what is shown */
    }
  }

  onMount(() => {
    void load();
    const timer = setInterval(load, REFRESH_MS);
    return () => clearInterval(timer);
  });

  function describe(link: BrowserLink): string {
    if (link.connected) return t('Extension connectée : le temps par site est compté');
    if (link.lastSeen) return t('Pas de nouvelles depuis {when}', { when: formatDoneAt(link.lastSeen).replace(/^(à|at) /, '') });
    return t('Extension pas encore installée');
  }

  function toggle(id: string) {
    openId = openId === id ? null : id;
    play(openId ? 'open' : 'close');
  }

  async function openFolder(folder: 'firefox' | 'chromium') {
    try {
      await openExtensionFolder(folder);
      play('tap');
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
    }
  }
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">{t('Navigateurs')}</h2>
  <ul>
    {#each links as link (link.id)}
      <li>
        <div class="row">
          <span class="dot" class:on={link.connected} class:seen={!link.connected && link.lastSeen}></span>
          <div class="text">
            <div class="name">{link.name}</div>
            <div class="hint">{describe(link)}</div>
          </div>
          <button class="how" class:open={openId === link.id} onclick={() => toggle(link.id)}>
            {link.connected ? t('Réinstaller') : t('Installer')}
            <Icon name="forward" size={13} stroke={2.4} />
          </button>
        </div>
        {#if openId === link.id}
          {@const guide = STEPS[link.id]}
          <div class="guide" transition:slide={{ duration: 300, easing: cubicOut }}>
            <ol>
              {#each guide.steps as step, i (i)}
                <li>{t(step)}</li>
              {/each}
            </ol>
            <button class="folder" onclick={() => openFolder(guide.folder)}>
              <Icon name="doc" size={15} />
              {t("Ouvrir le dossier de l'extension")}
            </button>
            <p class="note">{t(guide.note)}</p>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  ul > li + li {
    border-top: 0.5px solid var(--line);
  }
  .row {
    display: grid;
    grid-template-columns: 10px minmax(0, 1fr) auto;
    align-items: center;
    gap: 14px;
    padding: 13px 0;
  }
  .dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--fg-3);
    opacity: 0.6;
  }
  .dot.seen {
    background: var(--fg-2);
  }
  .dot.on {
    background: var(--green);
    opacity: 1;
    box-shadow: 0 0 10px var(--green);
  }
  .name {
    font-weight: 500;
  }
  .hint {
    margin-top: 2px;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .how {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px 4px 6px 12px;
    border-radius: 999px;
    font-size: var(--fs-label);
    font-weight: 600;
    color: var(--blue);
    transition: background var(--dur-fast);
  }
  .how:hover {
    background: var(--blue-soft);
  }
  .how :global(svg) {
    transition: transform 0.35s var(--spring);
  }
  .how.open :global(svg) {
    transform: rotate(90deg);
  }
  .guide {
    padding: 0 0 16px 24px;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  ol {
    margin: 0 0 12px;
    padding-left: 18px;
    line-height: 1.7;
  }
  ol li::marker {
    color: var(--blue);
    font-weight: 600;
  }
  .folder {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 14px;
    border-radius: 999px;
    background: var(--fill-2);
    color: var(--fg);
    font-weight: 600;
    transition: transform 0.35s var(--spring);
  }
  .folder:active {
    transform: scale(0.95);
  }
  .note {
    margin: 10px 0 0;
    line-height: 1.5;
    color: var(--fg-3);
  }
</style>
