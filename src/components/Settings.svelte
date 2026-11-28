<script lang="ts">
  import { locale, setLang, t, type Lang } from '../lib/i18n.svelte';
  import Segmented from './Segmented.svelte';
  import { onMount } from 'svelte';
  import AccountCard from './AccountCard.svelte';
  import ActivitiesCard from './ActivitiesCard.svelte';
  import BrowsersCard from './BrowsersCard.svelte';
  import UpdatesCard from './UpdatesCard.svelte';
  import Icon from './Icon.svelte';
  import Slider from './Slider.svelte';
  import Switch from './Switch.svelte';
  import { spotlight } from '../lib/actions';
  import { fetchAutostart, fetchGoal, fetchSiteIcons, saveAutostart, saveGoal, saveSiteIcons } from '../lib/api';
  import { formatMinutes } from '../lib/format';
  import { prefs, setTheme, setVolume } from '../lib/prefs.svelte';
  import { play } from '../lib/sound';
  import { THEMES, type ThemeId } from '../lib/theme';
  import { showToast } from '../lib/toast.svelte';

  let autostart = $state(false);

  // Language: every text follows at once, and the app (notifications, tray menu) too.
  const LANGUAGES: { value: Lang; label: string }[] = [
    { value: 'fr', label: 'Français' },
    { value: 'en', label: 'English' },
  ];
  let lang = $state<Lang>(locale.lang);
  $effect(() => {
    if (lang !== locale.lang) {
      setLang(lang);
      play('segment');
    }
  });
  let siteIcons = $state(true);
  /** Daily goal in minutes (0: none). */
  let goal = $state(0);

  onMount(() => {
    fetchAutostart()
      .then((enabled) => (autostart = enabled))
      .catch(() => (autostart = false));
    fetchSiteIcons()
      .then((enabled) => (siteIcons = enabled))
      .catch(() => {});
    fetchGoal()
      .then((minutes) => (goal = minutes))
      .catch(() => {});
  });

  let lastGoalSound = 0;
  function previewGoal(minutes: number) {
    goal = minutes;
    const now = performance.now();
    if (now - lastGoalSound < 90) return;
    lastGoalSound = now;
    play('tap');
  }

  async function commitGoal(minutes: number) {
    goal = minutes;
    try {
      await saveGoal(minutes);
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
    }
  }

  async function toggleSiteIcons() {
    const next = !siteIcons;
    try {
      await saveSiteIcons(next);
      siteIcons = next;
      play(next ? 'on' : 'off');
      showToast(
        next ? 'Les logos arrivent dans quelques secondes' : 'Logos des sites retirés',
        next ? 'check' : 'close',
        next ? 'var(--green)' : 'var(--fg-2)',
      );
    } catch (error) {
      play('off');
      showToast(String(error), 'close', 'var(--fg-2)');
    }
  }

  async function toggleAutostart() {
    const next = !autostart;
    try {
      await saveAutostart(next);
      autostart = next;
      play(next ? 'on' : 'off');
      showToast(
        next ? 'Lancement avec Windows activé' : 'Lancement avec Windows désactivé',
        next ? 'check' : 'close',
        next ? 'var(--green)' : 'var(--fg-2)',
      );
    } catch (error) {
      play('off');
      showToast(String(error), 'close', 'var(--fg-2)');
    }
  }

  /** While the knob moves, a knock now and then lets the user hear the level. */
  let lastPreview = 0;
  function previewVolume(value: number) {
    setVolume(value);
    const now = performance.now();
    if (now - lastPreview < 120) return;
    lastPreview = now;
    play('tap');
  }

  function chooseTheme(id: ThemeId) {
    if (id === prefs.theme) return;
    setTheme(id);
    play('segment');
  }
</script>

<header class="header" data-tauri-drag-region>
  <h1 data-tauri-drag-region>{t('Réglages')}</h1>
</header>

<div class="stack">
  <section class="card glass spot" use:spotlight>
    <h2 class="card-title">{t('Apparence')}</h2>
    <div class="themes" role="radiogroup" aria-label={t('Style de couleurs')}>
      {#each THEMES as theme (theme.id)}
        <button class="theme" role="radio" aria-checked={prefs.theme === theme.id} onclick={() => chooseTheme(theme.id)}>
          <!-- Drawn in its own colors: data-theme applies the style to this preview only. -->
          <span class="preview" data-theme={theme.id} aria-hidden="true">
            <i></i><i></i><i></i>
            <span class="ring"></span>
            {#if prefs.theme === theme.id}
              <span class="tick"><Icon name="check" size={13} stroke={2.6} /></span>
            {/if}
          </span>
          <span class="theme-name">{t(theme.name)}</span>
        </button>
      {/each}
    </div>
  </section>

  <section class="card glass spot" use:spotlight>
    <h2 class="card-title">{t('Général')}</h2>
    <ul>
      <li>
        <div>
          <div class="name">{t('Langue')}</div>
          <div class="hint">{t("Celle de l'interface, des notifications et de la page de pause des sites.")}</div>
        </div>
        <Segmented bind:value={lang} options={LANGUAGES} />
      </li>
      <li>
        <div>
          <div class="name">{t('Lancer avec Windows')}</div>
          <div class="hint">{t("L'appli démarre discrètement près de l'horloge pour ne rien manquer de ta journée.")}</div>
        </div>
        <Switch checked={autostart} label={t('Lancer avec Windows')} onchange={toggleAutostart} />
      </li>
      <li>
        <div>
          <div class="name">{t('Objectif du jour')}</div>
          <div class="hint">{t("Le temps d'écran que tu te fixes. Chronos te prévient un quart d'heure avant, puis quand tu l'atteins.")}</div>
        </div>
        <div class="volume">
          <Icon name="target" size={18} />
          <Slider
            value={goal}
            max={600}
            step={30}
            label={t('Objectif du jour')}
            valuetext={goal > 0 ? formatMinutes(goal) : t('Aucun')}
            oninput={previewGoal}
            onchange={commitGoal}
          />
          <span class="level">{goal > 0 ? formatMinutes(goal) : t('Aucun')}</span>
        </div>
      </li>
      <li>
        <div>
          <div class="name">{t('Volume des sons')}</div>
          <div class="hint">{t('De petits sons confirment chaque action. Tout à gauche : silence.')}</div>
        </div>
        <div class="volume">
          <Icon name={prefs.volume > 0 ? 'sound' : 'mute'} size={18} />
          <Slider
            value={prefs.volume}
            step={5}
            label={t('Volume des sons')}
            valuetext={prefs.volume > 0 ? `${prefs.volume} %` : t('Muet')}
            oninput={previewVolume}
            onchange={previewVolume}
          />
          <span class="level">{prefs.volume > 0 ? `${prefs.volume} %` : t('Muet')}</span>
        </div>
      </li>
    </ul>
  </section>

  <ActivitiesCard />

  <AccountCard />

  <BrowsersCard />

  <UpdatesCard />

  <section class="card glass spot" use:spotlight>
    <h2 class="card-title">{t('Confidentialité')}</h2>
    <p class="text">
      {t("L'appli enregistre seulement le nom des logiciels et des sites que tu utilises, et le temps passé dessus. Jamais le contenu de tes fenêtres, ni ce que tu tapes. Tout reste sur ce PC, tes tâches aussi : rien de tout cela n'est envoyé sur Internet.")}
    </p>
    <ul class="after-text">
      <li>
        <div>
          <div class="name">{t('Logos des sites')}</div>
          <div class="hint">
            {t('Chronos télécharge une fois le logo de chaque site, directement depuis ce site et sans cookies. Désactivé : les initiales reviennent.')}
          </div>
        </div>
        <Switch checked={siteIcons} label={t('Logos des sites')} onchange={toggleSiteIcons} />
      </li>
    </ul>
  </section>
</div>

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
  .stack {
    display: grid;
    gap: 16px;
    max-width: 760px;
  }
  .stack .card {
    height: auto;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 20px;
    padding: 14px 0;
    border-bottom: 0.5px solid var(--line);
  }
  li:last-child {
    border-bottom: 0;
    padding-bottom: 4px;
  }
  .name {
    font-weight: 500;
  }
  .hint {
    margin-top: 3px;
    font-size: var(--fs-label);
    line-height: 1.45;
    color: var(--fg-2);
  }
  .text {
    max-width: 62ch;
    margin: 0;
    line-height: 1.55;
    color: var(--fg-2);
  }
  .after-text {
    margin-top: 10px;
    border-top: 0.5px solid var(--line);
  }

  /* Volume */
  .volume {
    display: grid;
    grid-template-columns: 18px 180px 52px;
    align-items: center;
    gap: 12px;
    color: var(--fg-2);
  }
  .level {
    font-size: var(--fs-label);
    font-weight: 500;
    text-align: right;
    color: var(--fg);
  }

  /* Color styles: a small preview of each, in its own colors */
  .themes {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 14px;
  }
  .theme {
    display: grid;
    justify-items: center;
    gap: 9px;
    min-width: 0;
    border-radius: 18px;
    transition: transform 0.35s var(--spring);
  }
  .theme:active {
    transform: scale(0.95);
  }
  .preview {
    position: relative;
    width: 100%;
    aspect-ratio: 4 / 3;
    overflow: hidden;
    border-radius: 16px;
    background: var(--bg);
    box-shadow: inset 0 0 0 0.5px var(--line);
    outline: 2px solid transparent;
    outline-offset: 3px;
    transition: outline-color var(--dur-fast);
  }
  .theme[aria-checked='true'] .preview {
    outline-color: var(--blue);
  }
  .preview i {
    position: absolute;
    border-radius: 50%;
    filter: blur(12px);
  }
  .preview i:nth-child(1) {
    width: 70%;
    height: 90%;
    left: -20%;
    top: -30%;
    background: var(--halo-1);
    opacity: 0.55;
  }
  .preview i:nth-child(2) {
    width: 60%;
    height: 80%;
    right: -20%;
    top: 10%;
    background: var(--halo-2);
    opacity: 0.45;
  }
  .preview i:nth-child(3) {
    width: 55%;
    height: 75%;
    left: 25%;
    bottom: -40%;
    background: var(--halo-3);
    opacity: 0.5;
  }
  .ring {
    position: absolute;
    inset: 0;
    width: 38%;
    aspect-ratio: 1;
    margin: auto;
    border-radius: 50%;
    background: conic-gradient(
      var(--cat-work) 0 38%,
      var(--cat-social) 0 64%,
      var(--cat-video) 0 84%,
      var(--cat-other) 0
    );
    -webkit-mask: radial-gradient(farthest-side, transparent 60%, #000 62%);
    mask: radial-gradient(farthest-side, transparent 60%, #000 62%);
  }
  .tick {
    position: absolute;
    right: 7px;
    bottom: 7px;
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--blue);
    color: var(--on-accent);
  }
  .theme-name {
    max-width: 100%;
    overflow: hidden;
    font-size: var(--fs-label);
    color: var(--fg-2);
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: color var(--dur-fast);
  }
  .theme[aria-checked='true'] .theme-name {
    color: var(--fg);
    font-weight: 600;
  }
</style>
