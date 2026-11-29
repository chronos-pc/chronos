<script lang="ts">
  import { plural } from '../lib/i18n.svelte';
  import { t } from '../lib/i18n.svelte';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import Switch from './Switch.svelte';
  import { spotlight } from '../lib/actions';
  import { describeRule, formatClockTime, ruleStatus } from '../lib/format';
  import type { BlockRule, BlockingOverview } from '../lib/types';

  let {
    overview,
    onadd,
    onedit,
    ontoggle,
    onstopfocus,
  }: {
    overview: BlockingOverview;
    onadd: () => void;
    onedit: (rule: BlockRule) => void;
    ontoggle: (rule: BlockRule) => void;
    onstopfocus: () => void;
  } = $props();

  const paused = $derived(overview.rules.filter((rule) => rule.active).length);
</script>

<header class="header" data-tauri-drag-region>
  <div class="titles" data-tauri-drag-region>
    <h1 data-tauri-drag-region>{t('Blocages')}</h1>
    <p class="sub" data-tauri-drag-region>
      {#if overview.rules.length === 0}
        Choisis les sites et les logiciels à mettre en pause.
      {:else}
        {plural(overview.rules.length, '{n} règle', '{n} règles')} · {t('{n} en pause maintenant', { n: paused })}
      {/if}
    </p>
  </div>
  <button class="cta" onclick={onadd}><Icon name="plus" size={16} /><span>{t('Ajouter')}</span></button>
</header>

{#if overview.focusUntil}
  <section class="focus glass">
    <Icon name="bolt" size={20} />
    <div class="focus-text">
      <strong>{t("Mode Focus jusqu'à {time}", { time: formatClockTime(overview.focusUntil) })}</strong>
      <span>{t('Tout ce qui est dans ta liste est en pause, même les règles désactivées.')}</span>
    </div>
    <button class="ghost" onclick={onstopfocus}>{t('Arrêter')}</button>
  </section>
{/if}

<section class="card glass spot" use:spotlight>
  {#if overview.rules.length === 0}
    <div class="empty">
      <div class="empty-icon"><Icon name="shield" size={26} /></div>
      <h2>{t("Aucun blocage pour l'instant")}</h2>
      <p>
        {t('Ajoute un site comme instagram.com ou un logiciel comme Discord, puis choisis quand le mettre en pause : toujours, à certaines heures, ou après un temps par jour.')}
      </p>
      <button class="cta" onclick={onadd}><Icon name="plus" size={16} /><span>{t('Ajouter un blocage')}</span></button>
    </div>
  {:else}
    <h2 class="card-title">{t('Ta liste')} <span class="hint">{t('clique sur une règle pour la modifier')}</span></h2>
    <ul>
      {#each overview.rules as rule (rule.id)}
        <li class:active={rule.active}>
          <button class="row" onclick={() => onedit(rule)}>
            <AppIcon category={rule.category} src={rule.icon} kind={rule.kind} name={rule.name} />
            <div class="middle">
              <div class="name">{rule.name}</div>
              <div class="rule">{describeRule(rule)}</div>
            </div>
            <span class="status" class:on={rule.active} class:snoozed={rule.snoozedUntil !== null}>
              {#if rule.active}<span class="dot"></span>{/if}{ruleStatus(rule)}
            </span>
          </button>
          <Switch checked={rule.enabled} label={t('Activer le blocage de {name}', { name: rule.name })} onchange={() => ontoggle(rule)} />
        </li>
      {/each}
    </ul>
  {/if}
</section>

<p class="footnote">
  {t("Depuis la page de pause, tu peux débloquer 5 minutes, et chaque règle se coupe d'un clic : tout de suite, ou après l'attente choisie dans la règle.")}
</p>

<style>
  .header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 20px;
  }
  .titles {
    min-width: 0;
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
  .cta {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 42px;
    padding: 0 18px;
    border-radius: var(--r-pill);
    background: var(--blue);
    color: var(--on-accent);
    font-weight: 600;
    box-shadow:
      inset 0 1px 0 var(--glass-rim-strong),
      0 8px 24px -8px var(--blue-glow);
    transition:
      transform 0.35s var(--spring),
      filter 0.2s;
  }
  .cta:hover {
    filter: brightness(1.08);
  }
  .cta:active {
    transform: scale(0.94);
  }
  .focus {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 16px;
    padding: 16px 18px;
    border-radius: var(--r-tile);
    color: var(--green);
    background: linear-gradient(180deg, var(--green-soft), color-mix(in srgb, var(--green) 5%, transparent));
  }
  .focus-text {
    flex: 1;
    display: grid;
    gap: 2px;
    color: var(--fg);
  }
  .focus-text span {
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .ghost {
    height: 36px;
    padding: 0 16px;
    border-radius: var(--r-pill);
    background: var(--fill-2);
    font-weight: 600;
    color: var(--fg);
    transition: transform 0.35s var(--spring);
  }
  .ghost:active {
    transform: scale(0.94);
  }
  .card {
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
    gap: 14px;
  }
  li + li {
    border-top: 0.5px solid var(--line);
  }
  .row {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    align-items: center;
    gap: 14px;
    margin-left: -8px;
    padding: 10px 8px;
    border-radius: 16px;
    text-align: left;
    transition:
      background var(--dur-fast),
      transform 0.35s var(--spring);
  }
  .row:hover {
    background: var(--fill-1);
  }
  .row:active {
    transform: scale(0.99);
  }
  .middle {
    min-width: 0;
  }
  .name {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rule {
    margin-top: 1px;
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    max-width: 260px;
    padding: 4px 10px;
    overflow: hidden;
    border-radius: var(--r-pill);
    font-size: var(--fs-caption);
    color: var(--fg-3);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status.on {
    background: color-mix(in srgb, var(--cat-social) 14%, transparent);
    color: var(--fg);
  }
  .status.snoozed {
    background: var(--fill-1);
    color: var(--fg-2);
  }
  .dot {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: var(--cat-social);
    box-shadow: 0 0 8px var(--cat-social);
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 28px 16px 16px;
    text-align: center;
  }
  .empty-icon {
    width: 64px;
    height: 64px;
    margin-bottom: 4px;
    display: grid;
    place-items: center;
    border-radius: 20px;
    background: var(--fill-2);
    box-shadow: inset 0 1px 0 var(--edge-light);
  }
  .empty h2 {
    margin: 0;
    font-size: var(--fs-sheet);
    font-weight: 600;
    letter-spacing: -0.3px;
  }
  .empty p {
    max-width: 48ch;
    margin: 0 0 8px;
    line-height: 1.5;
    color: var(--fg-2);
  }
  .footnote {
    max-width: 70ch;
    margin: 16px 4px 0;
    font-size: var(--fs-caption);
    color: var(--fg-3);
  }
</style>
