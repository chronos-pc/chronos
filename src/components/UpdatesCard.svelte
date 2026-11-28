<script lang="ts">
  /* Réglages → Mises à jour: the version, a check button, and automatic installation. */
  import { onMount } from 'svelte';
  import Switch from './Switch.svelte';
  import { spotlight } from '../lib/actions';
  import { checkUpdate, fetchUpdateInfo, installUpdate, saveAutoUpdate } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { play } from '../lib/sound';
  import { showToast } from '../lib/toast.svelte';
  import type { UpdateInfo } from '../lib/types';

  let info = $state<UpdateInfo | null>(null);
  let checking = $state(false);
  let installing = $state(false);
  let checked = $state(false);

  onMount(() => {
    fetchUpdateInfo()
      .then((value) => (info = value))
      .catch(() => {});
  });

  async function check() {
    if (checking) return;
    checking = true;
    play('tap');
    try {
      info = await checkUpdate();
      checked = true;
      if (info.available) play('success');
    } catch (error) {
      showToast(t(String(error)), 'close', 'var(--fg-2)');
    } finally {
      checking = false;
    }
  }

  async function install() {
    installing = true;
    play('success');
    try {
      // The app closes, the installer replaces it and starts it again.
      await installUpdate();
    } catch (error) {
      installing = false;
      showToast(t(String(error)), 'close', 'var(--fg-2)');
    }
  }

  async function toggleAuto() {
    if (!info) return;
    const next = !info.auto;
    try {
      await saveAutoUpdate(next);
      info.auto = next;
      play(next ? 'on' : 'off');
    } catch (error) {
      showToast(t(String(error)), 'close', 'var(--fg-2)');
    }
  }
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">{t('Mises à jour')}</h2>
  <ul>
    <li>
      <div>
        <div class="name">Chronos {info?.current ?? ''}</div>
        <div class="hint">
          {#if !info?.configured}
            {t('Les mises à jour automatiques arriveront avec la publication de Chronos.')}
          {:else if info.available}
            {t('La version {version} est disponible.', { version: info.available })}
          {:else if checked}
            {t('Tu as la dernière version.')}
          {:else}
            {t('Chronos vérifie chaque jour si une nouvelle version existe.')}
          {/if}
        </div>
      </div>
      {#if info?.available}
        <button class="primary" onclick={install} disabled={installing}>
          {installing ? t('Installation…') : t('Installer')}
        </button>
      {:else}
        <button class="pill" onclick={check} disabled={!info?.configured || checking}>
          {checking ? t('Recherche…') : t('Rechercher')}
        </button>
      {/if}
    </li>
    <li>
      <div>
        <div class="name">{t('Installer automatiquement')}</div>
        <div class="hint">{t("Au démarrage de Windows, Chronos installe tout seul une nouvelle version. Sinon, il te la propose.")}</div>
      </div>
      <Switch checked={info?.auto ?? true} label={t('Installer automatiquement')} onchange={toggleAuto} />
    </li>
  </ul>
</section>

<style>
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
  .primary,
  .pill {
    height: 36px;
    padding: 0 18px;
    border-radius: 999px;
    font-weight: 600;
    transition:
      transform 0.35s var(--spring),
      opacity 0.2s;
  }
  .primary {
    background: var(--blue);
    color: var(--on-accent);
  }
  .pill {
    background: var(--fill-2);
  }
  .primary:active,
  .pill:active {
    transform: scale(0.95);
  }
  button:disabled {
    opacity: 0.45;
  }
</style>
