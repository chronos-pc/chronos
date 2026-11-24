<script lang="ts">
  import { onMount } from 'svelte';
  import Switch from './Switch.svelte';
  import { spotlight } from '../lib/actions';
  import { fetchAutostart, saveAutostart } from '../lib/api';
  import { prefs, setSound } from '../lib/prefs.svelte';
  import { play } from '../lib/sound';
  import { showToast } from '../lib/toast.svelte';

  let autostart = $state(false);

  onMount(() => {
    fetchAutostart()
      .then((enabled) => (autostart = enabled))
      .catch(() => (autostart = false));
  });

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

  function toggleSound() {
    const on = !prefs.sound;
    setSound(on);
    showToast(on ? 'Sons activés' : 'Sons coupés', on ? 'sound' : 'mute', 'var(--blue)');
  }
</script>

<header class="header" data-tauri-drag-region>
  <h1 data-tauri-drag-region>Réglages</h1>
</header>

<div class="stack">
  <section class="card glass spot" use:spotlight>
    <h2 class="card-title">Général</h2>
    <ul>
      <li>
        <div>
          <div class="name">Lancer avec Windows</div>
          <div class="hint">L'appli démarre discrètement près de l'horloge pour ne rien manquer de ta journée.</div>
        </div>
        <Switch checked={autostart} label="Lancer avec Windows" onchange={toggleAutostart} />
      </li>
      <li>
        <div>
          <div class="name">Sons de l'interface</div>
          <div class="hint">De petits sons confirment chaque action.</div>
        </div>
        <Switch checked={prefs.sound} label="Sons de l'interface" onchange={toggleSound} />
      </li>
    </ul>
  </section>

  <section class="card glass spot" use:spotlight>
    <h2 class="card-title">Confidentialité</h2>
    <p class="text">
      L'appli enregistre seulement le nom des logiciels que tu utilises et le temps passé dessus.
      Jamais le contenu de tes fenêtres, ni ce que tu tapes. Tout reste sur ce PC : rien n'est
      envoyé sur Internet.
    </p>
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
</style>
