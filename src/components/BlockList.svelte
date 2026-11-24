<script lang="ts">
  import AppIcon from './AppIcon.svelte';
  import Switch from './Switch.svelte';
  import { spotlight } from '../lib/actions';
  import { BLOCK_RULES, type BlockRule } from '../lib/mock';
  import { play } from '../lib/sound';
  import { showToast } from '../lib/toast.svelte';

  // Local copy: these switches are a demo until blocking exists (roadmap step 4).
  const rules = $state<BlockRule[]>(BLOCK_RULES.map((rule) => ({ ...rule })));

  function toggle(rule: BlockRule) {
    rule.enabled = !rule.enabled;
    play(rule.enabled ? 'on' : 'off');
    showToast(
      rule.enabled ? `${rule.name} est en pause` : `${rule.name} est débloqué`,
      rule.enabled ? 'lock' : 'unlock',
      rule.enabled ? 'var(--green)' : 'var(--fg-2)',
    );
  }
</script>

<section class="card glass spot" use:spotlight>
  <h2 class="card-title">Blocages <span class="hint">aperçu · arrive à l'étape 4</span></h2>
  <ul>
    {#each rules as rule (rule.id)}
      <li>
        <AppIcon icon={rule.icon} category={rule.category} />
        <div class="middle">
          <div class="name">{rule.name}</div>
          <div class="rule">{rule.rule}</div>
        </div>
        <Switch checked={rule.enabled} label={`Bloquer ${rule.name}`} onchange={() => toggle(rule)} />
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
</style>
