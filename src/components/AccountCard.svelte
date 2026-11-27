<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  /* Réglages → Compte: create an account or log in, then see the sync and the account's PCs. */
  import { onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import Icon from './Icon.svelte';
  import { spotlight } from '../lib/actions';
  import { formatMinutes } from '../lib/format';
  import { play } from '../lib/sound';
  import { sheetIn, sheetOut } from '../lib/transitions';
  import { showToast } from '../lib/toast.svelte';
  import {
    account,
    ACCOUNTS_AVAILABLE,
    DEFAULT_SERVER,
    deleteAccount,
    fetchDevices,
    signIn,
    signOut,
    syncNow,
    type Device,
  } from '../lib/sync.svelte';

  let devices = $state<Device[]>([]);
  let now = $state(Date.now());

  // Sign-in sheet
  let sheet = $state<'signup' | 'login' | null>(null);
  let email = $state('');
  let password = $state('');
  let confirm = $state('');
  let server = $state(DEFAULT_SERVER);
  let showServer = $state(!DEFAULT_SERVER);
  let busy = $state(false);
  let error = $state('');
  let confirmDelete = $state(false);

  async function loadDevices() {
    if (!account.signedIn) return;
    devices = await fetchDevices().catch(() => []);
  }

  onMount(() => {
    void loadDevices();
    const timer = setInterval(() => {
      now = Date.now();
      void loadDevices();
    }, 30_000);
    const onSynced = () => void loadDevices();
    window.addEventListener('chronos-synced', onSynced);
    return () => {
      clearInterval(timer);
      window.removeEventListener('chronos-synced', onSynced);
    };
  });

  $effect(() => {
    // Refresh the PCs after each sync.
    void account.lastSync;
    void loadDevices();
  });

  const lastSyncText = $derived.by(() => {
    if (account.syncing) return 'Synchronisation…';
    if (!account.lastSync) return t('Pas encore synchronisé');
    const minutes = Math.floor((now - account.lastSync) / 60_000);
    return minutes < 1 ? t("Synchronisé à l'instant") : t('Synchronisé il y a {time}', { time: formatMinutes(minutes) });
  });

  function openSheet(mode: 'signup' | 'login') {
    sheet = mode;
    email = account.email || email;
    password = '';
    confirm = '';
    server = account.server || server || DEFAULT_SERVER;
    error = '';
    play('open');
  }

  function closeSheet() {
    if (busy) return;
    sheet = null;
    play('close');
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !sheet) return;
    if (sheet === 'signup' && password !== confirm) {
      error = t('Les deux mots de passe ne sont pas identiques');
      return;
    }
    busy = true;
    error = '';
    try {
      await signIn(server, email, password, sheet === 'signup');
      play('success');
      showToast(sheet === 'signup' ? t('Compte créé : tes données sont synchronisées') : t('Connecté'), 'check', 'var(--green)');
      sheet = null;
      password = '';
      confirm = '';
      await loadDevices();
    } catch (reason) {
      play('off');
      error = String(reason);
    } finally {
      busy = false;
    }
  }

  async function syncAgain() {
    play('tap');
    await syncNow();
    if (account.error) showToast(account.error, 'close', 'var(--fg-2)');
  }

  async function logOut() {
    await signOut();
    devices = [];
    play('off');
    showToast('Déconnecté : tes données restent sur ce PC', 'check', 'var(--fg-2)');
  }

  async function removeAccount() {
    if (!confirmDelete) {
      confirmDelete = true;
      play('tap');
      return;
    }
    try {
      await deleteAccount();
      confirmDelete = false;
      devices = [];
      play('off');
      showToast('Compte supprimé du serveur', 'check', 'var(--fg-2)');
    } catch (reason) {
      showToast(String(reason), 'close', 'var(--fg-2)');
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (sheet && event.key === 'Escape') closeSheet();
  }
</script>

<svelte:window {onkeydown} />

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">{t('Compte')}</h2>
  {#if account.signedIn}
    <div class="who">
      <span class="avatar">{account.email.charAt(0).toUpperCase()}</span>
      <div class="text">
        <div class="name">{account.email}</div>
        <div class="hint" class:error={account.error}>{account.error ? t(account.error) : lastSyncText}</div>
      </div>
      <button class="pill" onclick={syncAgain} disabled={account.syncing}>{t('Synchroniser')}</button>
    </div>

    {#if devices.length}
      <ul class="devices">
        {#each devices as device (device.name + device.thisPc)}
          <li>
            <Icon name="window" size={17} />
            <span class="device">{device.name}{#if device.thisPc}<em> {t('· ce PC')}</em>{/if}</span>
            <span class="figures">
              {t("{today} aujourd'hui · {week} sur 7 jours", { today: formatMinutes(device.todayMinutes), week: formatMinutes(device.weekMinutes) })}
            </span>
          </li>
        {/each}
      </ul>
    {/if}

    <p class="note">
      {t("Tes tâches, tes blocages, tes rappels et ton objectif sont les mêmes sur tous tes PC connectés à ce compte. Tout est chiffré sur ce PC avant d'être envoyé.")}
    </p>
    <div class="actions">
      <button class="link" onclick={logOut}>{t('Se déconnecter')}</button>
      <button class="link danger" onclick={removeAccount} onblur={() => (confirmDelete = false)}>
        {confirmDelete ? t('Confirmer la suppression') : t('Supprimer le compte')}
      </button>
    </div>
  {:else if !ACCOUNTS_AVAILABLE}
    <div class="soon">
      <span class="badge">{t('Bientôt')}</span>
      <p class="intro">
        {t("Les comptes ne sont pas encore disponibles. Ils permettront de retrouver tes tâches, tes blocages et ton objectif sur tous tes PC. En attendant, tout fonctionne sur ce PC, sans compte.")}
      </p>
    </div>
  {:else}
    <p class="intro">
      {t('Retrouve tes tâches, tes blocages et ton objectif sur tous tes PC, et le temps passé sur chacun. Tout est chiffré sur ce PC avec ton mot de passe : même le serveur ne peut rien lire.')}
    </p>
    {#if account.error}<p class="hint error">{t(account.error)}</p>{/if}
    <div class="actions">
      <button class="primary" onclick={() => openSheet('signup')}>{t('Créer un compte')}</button>
      <button class="pill" onclick={() => openSheet('login')}>{t('Se connecter')}</button>
    </div>
  {/if}
</section>

{#if sheet}
  <div
    class="scrim"
    role="presentation"
    transition:fade={{ duration: 250 }}
    onclick={(event) => {
      if (event.target === event.currentTarget) closeSheet();
    }}
  >
    <div class="sheet glass" role="dialog" aria-modal="true" aria-labelledby="account-title" in:sheetIn out:sheetOut>
    <form class="form" onsubmit={submit}>
      <h3 id="account-title">{sheet === 'signup' ? t('Créer un compte') : t('Se connecter')}</h3>
      <label>
        <span>{t('Adresse e-mail')}</span>
        <input type="email" bind:value={email} autocomplete="email" required />
      </label>
      <label>
        <span>{t('Mot de passe')}</span>
        <input type="password" bind:value={password} autocomplete={sheet === 'signup' ? 'new-password' : 'current-password'} required />
      </label>
      {#if sheet === 'signup'}
        <label>
          <span>{t('Confirme le mot de passe')}</span>
          <input type="password" bind:value={confirm} autocomplete="new-password" required />
        </label>
        <p class="warning">
          <Icon name="lock" size={15} />
          <span>
            {t("Ton mot de passe chiffre tes données : personne ne peut le retrouver ni le réinitialiser, pas même Chronos. Note-le bien. Si tu l'oublies, tes données restent sur tes PC, mais la copie du compte est perdue.")}
          </span>
        </p>
      {/if}
      {#if showServer}
        <label>
          <span>{t('Adresse du serveur')}</span>
          <input type="url" bind:value={server} placeholder="https://sync.exemple.fr" required />
        </label>
      {:else}
        <button type="button" class="link small" onclick={() => (showServer = true)}>{t('Utiliser un autre serveur')}</button>
      {/if}
      {#if error}<p class="hint error" role="alert">{t(error)}</p>{/if}
      <div class="sheet-actions">
        <button type="button" class="pill" onclick={closeSheet} disabled={busy}>{t('Annuler')}</button>
        <button type="submit" class="primary" disabled={busy}>
          {busy ? t('Un instant…') : sheet === 'signup' ? t('Créer le compte') : t('Se connecter')}
        </button>
      </div>
    </form>
    </div>
  </div>
{/if}

<style>
  .soon {
    display: grid;
    justify-items: start;
    gap: 10px;
  }
  .badge {
    padding: 3px 10px;
    border-radius: 999px;
    background: var(--blue-soft);
    color: var(--blue);
    font-size: var(--fs-caption);
    font-weight: 600;
  }
  .intro,
  .note {
    margin: 0;
    max-width: 62ch;
    line-height: 1.55;
    color: var(--fg-2);
  }
  .note {
    margin-top: 12px;
    font-size: var(--fs-label);
    color: var(--fg-3);
  }
  .who {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    align-items: center;
    gap: 14px;
  }
  .avatar {
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--blue-soft);
    color: var(--blue);
    font-weight: 700;
    font-size: 17px;
  }
  .name {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hint {
    margin-top: 2px;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .hint.error {
    color: var(--red);
  }
  .devices {
    margin: 16px 0 0;
    padding: 0;
    list-style: none;
    border-top: 0.5px solid var(--line);
  }
  .devices li {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 11px 0;
    border-bottom: 0.5px solid var(--line);
    color: var(--fg-2);
  }
  .device {
    color: var(--fg);
    font-weight: 500;
  }
  .device em {
    font-style: normal;
    color: var(--fg-3);
    font-weight: 400;
  }
  .figures {
    font-size: var(--fs-label);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 16px;
  }
  .primary,
  .pill {
    height: 38px;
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
    opacity: 0.5;
  }
  .link {
    padding: 6px 2px;
    font-size: var(--fs-label);
    font-weight: 600;
    color: var(--blue);
  }
  .link.danger {
    color: var(--red);
  }
  .link.small {
    align-self: start;
    padding: 0;
  }

  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    padding: 24px;
    background: var(--scrim);
  }
  .sheet {
    width: min(420px, 100%);
    padding: 26px;
    border-radius: var(--r-sheet);
  }
  .form {
    display: grid;
    gap: 14px;
  }
  h3 {
    margin: 0 0 4px;
    font-size: var(--fs-sheet);
    font-weight: 600;
    letter-spacing: -0.3px;
  }
  label {
    display: grid;
    gap: 6px;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  input {
    height: 44px;
    padding: 0 14px;
    border: 0;
    border-radius: var(--r-tile);
    background: var(--fill-2);
    box-shadow: inset 0 0 0 0.5px var(--line);
    color: var(--fg);
    font: inherit;
    user-select: text;
  }
  input:focus-visible {
    outline: 2px solid var(--blue);
  }
  .warning {
    display: grid;
    grid-template-columns: 16px 1fr;
    gap: 10px;
    margin: 0;
    padding: 12px 14px;
    border-radius: var(--r-tile);
    background: var(--fill-1);
    font-size: var(--fs-caption);
    line-height: 1.5;
    color: var(--fg-2);
  }
  .warning :global(svg) {
    margin-top: 2px;
    color: var(--blue);
  }
  .sheet-actions {
    display: flex;
    gap: 10px;
    margin-top: 6px;
  }
  .sheet-actions button {
    flex: 1;
    height: 48px;
  }
</style>
