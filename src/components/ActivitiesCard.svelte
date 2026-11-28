<script lang="ts">
  /* Réglages → Activités: which ones count toward the daily goal; create, edit (the
     user's own) and delete any of them but "Autre", where their apps go. */
  import { slide } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import ActivityForm from './ActivityForm.svelte';
  import Icon from './Icon.svelte';
  import Switch from './Switch.svelte';
  import { spotlight } from '../lib/actions';
  import { deleteActivity, fetchActivities, restoreActivities, saveActivity } from '../lib/api';
  import { activities, categoryList, setActivities } from '../lib/categories.svelte';
  import { t } from '../lib/i18n.svelte';
  import { play } from '../lib/sound';
  import { showToast } from '../lib/toast.svelte';

  const BUILT_IN = ['work', 'social', 'video', 'other'];
  /** Some built-in activity was deleted: offer to bring them back. */
  const builtInMissing = $derived(BUILT_IN.some((id) => !activities.list.some((a) => a.id === id)));

  async function restore() {
    try {
      await restoreActivities();
      setActivities(await fetchActivities());
      play('success');
    } catch (error) {
      showToast(t(String(error)), 'close', 'var(--fg-2)');
    }
  }

  /** The activity being edited ('new' for the creation form). */
  let editing = $state<string | null>(null);
  let confirming = $state<string | null>(null);

  async function toggleGoal(id: string) {
    const activity = activities.list.find((a) => a.id === id);
    if (!activity) return;
    try {
      await saveActivity({
        id,
        name: activity.name ?? undefined,
        color: activity.color ?? undefined,
        inGoal: !activity.inGoal,
      });
      setActivities(await fetchActivities());
      play(activity.inGoal ? 'off' : 'on');
    } catch (error) {
      showToast(t(String(error)), 'close', 'var(--fg-2)');
    }
  }

  async function remove(id: string, label: string) {
    if (confirming !== id) {
      confirming = id;
      play('tap');
      return;
    }
    confirming = null;
    try {
      await deleteActivity(id);
      setActivities(await fetchActivities());
      play('off');
      showToast(t('{name} supprimée : ses logiciels et sites passent dans « Autre »', { name: label }), 'check', 'var(--fg-2)');
    } catch (error) {
      showToast(t(String(error)), 'close', 'var(--fg-2)');
    }
  }
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">{t('Activités')}</h2>
  <p class="intro">{t("Choisis celles qui comptent dans l'objectif du jour : le temps des autres n'est pas déduit.")}</p>
  <ul>
    {#each categoryList() as category (category.id)}
      <li>
        <div class="row">
          <span class="dot" style:background={category.color} style:color={category.color}></span>
          <span class="name">{category.label}</span>
          {#if !category.builtin}
            <button class="icon" title={t('Modifier')} aria-label={t('Modifier')} onclick={() => (editing = editing === category.id ? null : category.id)}>
              <Icon name="pencil" size={15} />
            </button>
          {/if}
          {#if category.id !== 'other'}
            <button
              class="icon danger"
              class:confirm={confirming === category.id}
              title={t('Supprimer')}
              aria-label={t('Supprimer')}
              onclick={() => remove(category.id, category.label)}
              onblur={() => (confirming = null)}
            >
              {#if confirming === category.id}{t('Supprimer ?')}{:else}<Icon name="close" size={15} />{/if}
            </button>
          {/if}
          <span class="goal-label">{t('Objectif')}</span>
          <Switch checked={category.inGoal} label={t('{name} compte dans l\'objectif', { name: category.label })} onchange={() => toggleGoal(category.id)} />
        </div>
        {#if editing === category.id}
          <div class="edit" transition:slide={{ duration: 280, easing: cubicOut }}>
            <ActivityForm
              activity={activities.list.find((a) => a.id === category.id) ?? null}
              onsaved={() => (editing = null)}
              oncancel={() => (editing = null)}
            />
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  {#if editing === 'new'}
    <div class="edit" transition:slide={{ duration: 280, easing: cubicOut }}>
      <ActivityForm onsaved={() => (editing = null)} oncancel={() => (editing = null)} />
    </div>
  {:else}
    <button
      class="add"
      onclick={() => {
        editing = 'new';
        play('open');
      }}
    >
      <Icon name="plus" size={16} stroke={2.4} />{t('Ajouter une activité')}
    </button>
  {/if}
  {#if builtInMissing}
    <button class="add restore" onclick={restore}>{t('Rétablir les activités de base')}</button>
  {/if}
  <p class="note">{t('« Autre » reste toujours : les logiciels et sites d\'une activité supprimée y vont.')}</p>
</section>

<style>
  .intro {
    margin: 0 0 6px;
    font-size: var(--fs-label);
    line-height: 1.5;
    color: var(--fg-2);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li + li {
    border-top: 0.5px solid var(--line);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
  }
  .dot {
    width: 10px;
    height: 10px;
    flex: none;
    border-radius: 50%;
    box-shadow: 0 0 10px currentColor;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-weight: 500;
  }
  .goal-label {
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
  .icon {
    height: 30px;
    min-width: 30px;
    padding: 0 8px;
    display: grid;
    place-items: center;
    border-radius: 999px;
    color: var(--fg-3);
    font-size: var(--fs-caption);
    font-weight: 600;
    transition:
      background 0.2s,
      color 0.2s;
  }
  .icon:hover {
    background: var(--fill-2);
    color: var(--fg);
  }
  .icon.danger.confirm {
    background: color-mix(in srgb, var(--red) 18%, transparent);
    color: var(--red);
  }
  .edit {
    padding: 4px 0 16px;
  }
  .note {
    margin: 10px 0 0;
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
  .restore {
    color: var(--fg-2);
  }
  .add {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
    padding: 8px 2px;
    font-weight: 600;
    color: var(--blue);
  }
</style>
