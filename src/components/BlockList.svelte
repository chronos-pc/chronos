<script lang="ts">
  import { plural } from '../lib/i18n.svelte';
  import { t } from '../lib/i18n.svelte';
  import AppIcon from './AppIcon.svelte';
  import Switch from './Switch.svelte';
  import { spotlight } from '../lib/actions';
  import { ruleStatus } from '../lib/format';
  import type { BlockRule } from '../lib/types';

  /** The first rules of the block list, on the dashboard. */
  let {
    rules,
    onopen,
    ontoggle,
  }: { rules: BlockRule[]; onopen: () => void; ontoggle: (rule: BlockRule) => void } = $props();

  const SHOWN = 4;
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">
    {t('Blocages')}
    <button class="link" onclick={onopen}>{rules.length > 0 ? t('Tout voir') : t('Ajouter')}</button>
  </h2>
  {#if rules.length === 0}
    <p class="empty">{t("Rien n'est en pause. Choisis des sites ou des logiciels à mettre en pause quand tu veux te concentrer.")}</p>
  {:else}
    <ul>
      {#each rules.slice(0, SHOWN) as rule (rule.id)}
        <li>
          <AppIcon category={rule.category} src={rule.icon} kind={rule.kind} name={rule.name} />
          <div class="middle">
            <div class="name">{rule.name}</div>
            <div class="rule" class:on={rule.active}>{ruleStatus(rule)}</div>
          </div>
          <Switch checked={rule.enabled} label={t('Activer le blocage de {name}', { name: rule.name })} onchange={() => ontoggle(rule)} />
        </li>
      {/each}
    </ul>
    {#if rules.length > SHOWN}
      <button class="more" onclick={onopen}>+ {plural(rules.length - SHOWN, '{n} autre', '{n} autres')}</button>
    {/if}
  {/if}
</section>

<style>
  .link {
    font-weight: 500;
    color: var(--blue);
  }
  .link:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    align-items: center;
    gap: 14px;
    padding: 10px 0;
    border-bottom: 0.5px solid var(--line);
  }
  li:last-child {
    border-bottom: 0;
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
    overflow: hidden;
    font-size: var(--fs-caption);
    color: var(--fg-3);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rule.on {
    color: var(--cat-social);
  }
  .empty {
    margin: 4px 0;
    line-height: 1.5;
    color: var(--fg-2);
  }
  .more {
    margin-top: 6px;
    font-size: var(--fs-label);
    color: var(--fg-2);
  }
  .more:hover {
    color: var(--fg);
  }
</style>
