<script lang="ts">
  /* Creates or edits an activity of the user's: a name, a color, and whether its time
     counts toward the daily goal. Used by the category sheet and by Réglages. */
  import { untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import Switch from './Switch.svelte';
  import { focusAndSelect } from '../lib/actions';
  import { fetchActivities, saveActivity } from '../lib/api';
  import { COLORS, setActivities, type Activity } from '../lib/categories.svelte';
  import { t } from '../lib/i18n.svelte';
  import { play } from '../lib/sound';

  let {
    activity = null,
    onsaved,
    oncancel,
  }: {
    /** The activity edited; null to create one. */
    activity?: Activity | null;
    onsaved: (activity: Activity) => void;
    oncancel: () => void;
  } = $props();

  // The form starts from the activity as it was when opened.
  const start = untrack(() => activity);
  let name = $state(start?.name ?? '');
  let color = $state(start?.color ?? COLORS[0]);
  let inGoal = $state(start?.inGoal ?? true);
  let error = $state('');
  let busy = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = '';
    try {
      const saved = await saveActivity({ id: activity?.id, name, color, inGoal });
      setActivities(await fetchActivities());
      play('success');
      onsaved(saved);
    } catch (reason) {
      play('off');
      error = t(String(reason));
    } finally {
      busy = false;
    }
  }
</script>

<form class="form" onsubmit={submit}>
  <input
    class="name"
    bind:value={name}
    maxlength={30}
    placeholder={t("Nom de l'activité (ex. : Sport, Jeux, Études)")}
    aria-label={t("Nom de l'activité")}
    use:focusAndSelect
  />
  <div class="colors" role="radiogroup" aria-label={t('Couleur')}>
    {#each COLORS as swatch (swatch)}
      <button
        type="button"
        class="swatch"
        role="radio"
        aria-checked={color === swatch}
        aria-label={swatch}
        style:--c={swatch}
        onclick={() => {
          color = swatch;
          play('tap');
        }}
      >
        {#if color === swatch}<Icon name="check" size={13} stroke={3} />{/if}
      </button>
    {/each}
  </div>
  <div class="goal">
    <div>
      <div class="label">{t("Compte dans l'objectif du jour")}</div>
      <div class="hint">{t("Son temps s'ajoute à celui que tu te fixes chaque jour.")}</div>
    </div>
    <Switch checked={inGoal} label={t("Compte dans l'objectif du jour")} onchange={() => (inGoal = !inGoal)} />
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="actions">
    <button type="button" class="ghost" onclick={oncancel} disabled={busy}>{t('Annuler')}</button>
    <button type="submit" class="go" disabled={busy || !name.trim()}>
      {activity ? t('Enregistrer') : t('Créer')}
    </button>
  </div>
</form>

<style>
  .form {
    display: grid;
    gap: 14px;
  }
  .name {
    height: 46px;
    padding: 0 14px;
    border: 0;
    border-radius: var(--r-tile);
    background: var(--fill-2);
    box-shadow: inset 0 0 0 0.5px var(--line);
    color: var(--fg);
    font: inherit;
    font-weight: 600;
    user-select: text;
  }
  .name:focus-visible {
    outline: 2px solid var(--blue);
  }
  .colors {
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    gap: 8px;
  }
  .swatch {
    aspect-ratio: 1;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--c);
    color: #0b0b0c;
    box-shadow: 0 0 0 2px transparent;
    transition:
      transform 0.35s var(--spring),
      box-shadow var(--dur-fast);
  }
  .swatch:active {
    transform: scale(0.88);
  }
  .swatch[aria-checked='true'] {
    box-shadow:
      0 0 0 2px var(--bg),
      0 0 0 4px var(--c);
  }
  .goal {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 14px;
  }
  .label {
    font-weight: 500;
  }
  .hint {
    margin-top: 2px;
    font-size: var(--fs-caption);
    color: var(--fg-2);
  }
  .error {
    margin: 0;
    font-size: var(--fs-label);
    color: var(--red);
  }
  .actions {
    display: flex;
    gap: 10px;
  }
  .actions button {
    flex: 1;
    height: 44px;
    border-radius: var(--r-pill);
    font-weight: 600;
    transition:
      transform 0.35s var(--spring),
      opacity 0.2s;
  }
  .actions button:active {
    transform: scale(0.95);
  }
  .actions button:disabled {
    opacity: 0.45;
  }
  .ghost {
    background: var(--fill-2);
  }
  .go {
    background: var(--blue);
    color: var(--on-accent);
  }
</style>
