<script lang="ts">
  import { plural } from '../lib/i18n.svelte';
  import { t } from '../lib/i18n.svelte';
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { cubicOut } from 'svelte/easing';
  import { crossfade, fade } from 'svelte/transition';
  import Icon from './Icon.svelte';
  import { focusAndSelect, spotlight } from '../lib/actions';
  import { addTask, clearDoneTasks, deleteTask, fetchTasks, renameTask, setTaskDone } from '../lib/api';
  import { formatClock, formatDoneAt, startOfDay } from '../lib/format';
  import { play } from '../lib/sound';
  import { showToast } from '../lib/toast.svelte';
  import type { Task } from '../lib/types';

  let {
    focusTaskId = null,
    focusLeft = 0,
    breakLeft = 0,
    reload = 0,
    onfocus,
    onstopfocus,
  }: {
    /** The task of the Focus session running, if any. */
    focusTaskId?: number | null;
    /** Seconds left in the Focus session, or in the break that follows it. */
    focusLeft?: number;
    breakLeft?: number;
    /** Changes when the tasks changed elsewhere (validated from a notification). */
    reload?: number;
    onfocus: (task: Task) => void;
    onstopfocus: () => void;
  } = $props();

  /** A task just validated stays in place this long (checked, crossed out), then moves down. */
  const SETTLE_MS = 700;
  const MAX_TITLE = 200;

  let tasks = $state<Task[]>([]);
  let loaded = $state(false);
  let draft = $state('');
  let adding = $state(false);
  /** Tasks validated a moment ago, still shown among the tasks to do. */
  let settling = $state<number[]>([]);
  let editingId = $state<number | null>(null);
  let editText = $state('');

  const todo = $derived(
    tasks
      .filter((task) => task.done === null || settling.includes(task.id))
      .sort((a, b) => a.created - b.created || a.id - b.id),
  );
  const done = $derived(
    tasks
      .filter((task) => task.done !== null && !settling.includes(task.id))
      .sort((a, b) => (b.done ?? 0) - (a.done ?? 0) || b.id - a.id),
  );
  const left = $derived(tasks.filter((task) => task.done === null).length);
  const summary = $derived.by(() => {
    const today = startOfDay(Date.now() / 1000);
    const doneToday = tasks.filter((task) => task.done !== null && task.done >= today).length;
    const head =
      left > 0 ? t('{n} à faire', { n: left }) : tasks.length > 0 ? t('Tout est fait') : t('Note ce que tu as à faire, puis valide-le');
    const line = doneToday > 0 ? `${head} · ${plural(doneToday, "{n} terminée aujourd'hui", "{n} terminées aujourd'hui")}` : head;
    return breakLeft > 0 ? `${line} · ${t('pause encore {time}', { time: formatClock(breakLeft) })}` : line;
  });

  // A task moving between "À faire" and "Terminées" glides from one list to the other.
  const [send, receive] = crossfade({
    duration: 450,
    easing: cubicOut,
    fallback: (node) => fade(node, { duration: 180 }),
  });

  async function load() {
    try {
      tasks = await fetchTasks();
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
    } finally {
      loaded = true;
    }
  }

  onMount(() => {
    void load();
  });

  // Validated from a notification card: show it.
  let firstRun = true;
  $effect(() => {
    void reload;
    if (firstRun) {
      firstRun = false;
      return;
    }
    void load();
  });

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (!draft.trim() || adding) return;
    adding = true;
    try {
      tasks.push(await addTask(draft));
      draft = '';
      play('tap');
    } catch (error) {
      play('off');
      showToast(String(error), 'close', 'var(--fg-2)');
    } finally {
      adding = false;
    }
  }

  async function toggle(task: Task) {
    const validating = task.done === null;
    task.done = validating ? Math.floor(Date.now() / 1000) : null;
    if (validating) {
      play('check');
      settling.push(task.id);
      setTimeout(() => {
        settling = settling.filter((id) => id !== task.id);
      }, SETTLE_MS);
    } else {
      settling = settling.filter((id) => id !== task.id);
      play('uncheck');
    }
    try {
      await setTaskDone(task.id, validating);
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
      await load();
    }
  }

  async function remove(task: Task) {
    tasks = tasks.filter((other) => other.id !== task.id);
    play('close');
    try {
      await deleteTask(task.id);
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
      await load();
    }
  }

  function startEdit(task: Task) {
    editingId = task.id;
    editText = task.title;
  }

  /** Saves the new title (an empty one keeps the old). */
  async function commitEdit(task: Task) {
    if (editingId !== task.id) return;
    editingId = null;
    const title = editText.split(/\s+/).filter(Boolean).join(' ');
    if (!title || title === task.title) return;
    const before = task.title;
    task.title = title;
    try {
      await renameTask(task.id, title);
      play('tap');
    } catch (error) {
      task.title = before;
      showToast(String(error), 'close', 'var(--fg-2)');
    }
  }

  function onEditKey(event: KeyboardEvent, task: Task) {
    if (event.key === 'Enter') {
      event.preventDefault();
      void commitEdit(task);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      editingId = null;
    }
  }

  async function clearDone() {
    const count = done.length;
    tasks = tasks.filter((task) => task.done === null);
    settling = [];
    play('off');
    try {
      await clearDoneTasks();
      showToast(plural(count, 'Tâche terminée effacée', '{n} tâches terminées effacées'), 'check', 'var(--fg-2)');
    } catch (error) {
      showToast(String(error), 'close', 'var(--fg-2)');
      await load();
    }
  }
</script>

{#snippet checkbox(task: Task)}
  <button
    class="check"
    role="checkbox"
    aria-checked={task.done !== null}
    aria-label={task.done === null ? t('Valider : {title}', { title: task.title }) : t('Remettre à faire : {title}', { title: task.title })}
    title={task.done === null ? t('Valider') : t('Remettre à faire')}
    onclick={() => toggle(task)}
  >
    <Icon name="check" size={14} stroke={2.8} />
  </button>
{/snippet}

{#snippet focusButton(task: Task)}
  {#if focusTaskId === task.id && focusLeft > 0}
    <button class="focusing" title={t('Arrêter le Focus')} onclick={onstopfocus}>
      <Icon name="bolt" size={13} />
      <span>{formatClock(focusLeft)}</span>
    </button>
  {:else if task.done === null && focusLeft <= 0}
    <button
      class="start"
      aria-label={t('Focus 25 min : {title}', { title: task.title })}
      title={t('Focus 25 min sur cette tâche')}
      onclick={() => onfocus(task)}
    >
      <Icon name="focus" size={17} />
    </button>
  {/if}
{/snippet}

{#snippet removeButton(task: Task)}
  <button class="remove" aria-label={t('Supprimer : {title}', { title: task.title })} title={t('Supprimer')} onclick={() => remove(task)}>
    <Icon name="close" size={14} />
  </button>
{/snippet}

<header class="header" data-tauri-drag-region>
  <h1 data-tauri-drag-region>{t('Tâches')}</h1>
  <p class="sub" data-tauri-drag-region>{summary}</p>
</header>

<div class="stack">
  <form class="composer glass" onsubmit={add}>
    <Icon name="plus" size={18} />
    <input
      bind:value={draft}
      placeholder={t('Nouvelle tâche…')}
      maxlength={MAX_TITLE}
      aria-label={t('Nouvelle tâche')}
      use:focusAndSelect
    />
    <button class="add" type="submit" disabled={!draft.trim() || adding}>{t('Ajouter')}</button>
  </form>

  <section class="card glass spot" use:spotlight>
    <h2 class="card-title">
      <span>{t('À faire')}</span>
      {#if left > 0}<span class="hint">{left}</span>{/if}
    </h2>
    <ul class="list todo">
      {#each todo as task (task.id)}
        <li
          class="task"
          class:checked={task.done !== null}
          class:in-focus={focusTaskId === task.id && focusLeft > 0}
          animate:flip={{ duration: 350, easing: cubicOut }}
          in:receive={{ key: task.id }}
          out:send={{ key: task.id }}
        >
          {@render checkbox(task)}
          {#if editingId === task.id}
            <input
              class="edit"
              bind:value={editText}
              maxlength={MAX_TITLE}
              aria-label={t('Modifier la tâche')}
              use:focusAndSelect
              onkeydown={(event) => onEditKey(event, task)}
              onblur={() => commitEdit(task)}
            />
          {:else}
            <button class="title" title={t('Modifier')} onclick={() => startEdit(task)}>{task.title}</button>
          {/if}
          {@render focusButton(task)}
          {@render removeButton(task)}
        </li>
      {/each}
    </ul>
    {#if loaded && todo.length === 0}
      <div class="empty" in:fade={{ duration: 250 }}>
        <div class="empty-icon" class:all-done={done.length > 0}>
          <Icon name={done.length > 0 ? 'check' : 'tasks'} size={24} />
        </div>
        <p class="empty-title">{done.length > 0 ? t('Tout est fait. Bien joué !') : t("Rien à faire pour l'instant")}</p>
        <p>{t("Écris une tâche ci-dessus, puis valide-la d'un clic quand elle est faite.")}</p>
      </div>
    {/if}
  </section>

  {#if done.length > 0 || settling.length > 0}
    <section class="card glass spot" use:spotlight transition:fade={{ duration: 250 }}>
      <h2 class="card-title">
        <span>{t('Terminées')} {#if done.length > 0}<span class="hint">{done.length}</span>{/if}</span>
        <button class="clear" onclick={clearDone} disabled={done.length === 0}>{t('Tout effacer')}</button>
      </h2>
      <ul class="list">
        {#each done as task (task.id)}
          <li
            class="task checked"
            animate:flip={{ duration: 350, easing: cubicOut }}
            in:receive={{ key: task.id }}
            out:send={{ key: task.id }}
          >
            {@render checkbox(task)}
            <span class="title static">{task.title}</span>
            <span class="when">{formatDoneAt(task.done ?? 0)}</span>
            {@render removeButton(task)}
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  .header {
    margin-bottom: 20px;
  }
  h1 {
    margin: 0;
    font-size: var(--fs-title);
    font-weight: 600;
    letter-spacing: -0.6px;
  }
  .sub {
    margin: 3px 0 0;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .stack {
    display: grid;
    gap: 16px;
    max-width: 760px;
  }
  .card {
    height: auto;
  }

  /* New task */
  .composer {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 7px 7px 7px 20px;
    border-radius: var(--r-pill);
    color: var(--fg-2);
    transition: box-shadow var(--dur-fast);
  }
  .composer:focus-within {
    box-shadow:
      var(--shadow-card),
      inset 0 0 0 1.5px var(--blue);
  }
  .composer input {
    height: 42px;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--fg);
    font: inherit;
    font-size: 15px;
    outline: none;
    user-select: text;
  }
  .composer input::placeholder {
    color: var(--fg-3);
  }
  .add {
    height: 42px;
    padding: 0 20px;
    border-radius: var(--r-pill);
    background: var(--blue);
    color: var(--on-accent);
    font-weight: 600;
    box-shadow: inset 0 1px 0 var(--glass-rim-strong);
    transition:
      transform 0.35s var(--spring),
      opacity 0.2s;
  }
  .add:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .add:not(:disabled):active {
    transform: scale(0.94);
  }

  /* Lists */
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .task {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr);
    grid-auto-flow: column;
    grid-auto-columns: auto;
    align-items: center;
    gap: 14px;
    min-height: 50px;
    padding: 5px 0;
  }
  .task + .task {
    border-top: 0.5px solid var(--line);
  }
  .check {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: transparent;
    box-shadow: inset 0 0 0 1.6px var(--fg-3);
    transition:
      background 0.25s var(--ease),
      box-shadow 0.25s,
      color 0.2s,
      transform 0.35s var(--spring);
  }
  .check:hover {
    box-shadow: inset 0 0 0 1.6px var(--fg-2);
    color: var(--fg-3);
  }
  .check:active {
    transform: scale(0.86);
  }
  .task.checked .check {
    background: var(--green);
    box-shadow: none;
    color: var(--knob-on);
  }
  /* Just validated: the circle pops and the tick draws itself. */
  .todo .task.checked .check {
    animation: pop 0.45s var(--ease);
  }
  .todo .task.checked .check :global(path) {
    stroke-dasharray: 20;
    animation: draw 0.35s 0.08s var(--ease) both;
  }
  @keyframes pop {
    0% {
      transform: scale(0.7);
    }
    55% {
      transform: scale(1.14);
    }
    100% {
      transform: scale(1);
    }
  }
  @keyframes draw {
    from {
      stroke-dashoffset: 20;
    }
    to {
      stroke-dashoffset: 0;
    }
  }
  .title {
    justify-self: start;
    max-width: 100%;
    padding: 5px 0;
    text-align: left;
    line-height: 1.4;
    overflow-wrap: anywhere;
    cursor: text;
    text-decoration: line-through 1.5px transparent;
    transition:
      color 0.3s,
      text-decoration-color 0.3s;
  }
  .task.checked .title {
    color: var(--fg-3);
    text-decoration-color: var(--fg-3);
  }
  .title.static {
    cursor: default;
  }
  .edit {
    width: calc(100% + 10px);
    height: 36px;
    margin-left: -10px;
    padding: 0 10px;
    border: 0;
    border-radius: 10px;
    background: var(--fill-1);
    box-shadow: inset 0 0 0 1.5px var(--blue);
    color: var(--fg);
    font: inherit;
    outline: none;
    user-select: text;
  }
  .when {
    font-size: var(--fs-caption);
    color: var(--fg-3);
    white-space: nowrap;
  }
  .start {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--blue);
    opacity: 0;
    transition:
      opacity 0.2s,
      background 0.2s,
      transform 0.35s var(--spring);
  }
  .task:hover .start,
  .start:focus-visible {
    opacity: 1;
  }
  .start:hover {
    background: var(--blue-soft);
  }
  .start:active,
  .focusing:active {
    transform: scale(0.9);
  }
  .focusing {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 28px;
    padding: 0 11px 0 9px;
    border-radius: 999px;
    background: var(--blue);
    color: var(--on-accent);
    font-size: var(--fs-caption);
    font-weight: 600;
    box-shadow: 0 0 18px var(--blue-glow);
    transition: transform 0.35s var(--spring);
  }
  .in-focus .title {
    font-weight: 600;
  }
  .remove {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--fg-3);
    opacity: 0;
    transition:
      opacity 0.2s,
      background 0.2s,
      color 0.2s,
      transform 0.35s var(--spring);
  }
  .task:hover .remove,
  .remove:focus-visible {
    opacity: 1;
  }
  .remove:hover {
    background: var(--fill-2);
    color: var(--fg);
  }
  .remove:active {
    transform: scale(0.88);
  }
  .clear {
    font-size: var(--fs-label);
    font-weight: 500;
    color: var(--blue);
    transition: opacity 0.2s;
  }
  .clear:disabled {
    opacity: 0.4;
    cursor: default;
  }

  /* Nothing to do */
  .empty {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 14px 16px 8px;
    text-align: center;
  }
  .empty-icon {
    width: 56px;
    height: 56px;
    display: grid;
    place-items: center;
    border-radius: 18px;
    background: var(--fill-2);
    box-shadow: inset 0 1px 0 var(--edge-light);
    color: var(--fg-2);
  }
  .empty-icon.all-done {
    color: var(--green);
  }
  .empty p {
    max-width: 46ch;
    margin: 0;
    font-size: var(--fs-label);
    line-height: 1.5;
    color: var(--fg-2);
  }
  .empty .empty-title {
    margin-top: 6px;
    font-size: 16px;
    font-weight: 600;
    color: var(--fg);
  }
</style>
