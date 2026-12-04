<script lang="ts">
  let { tabs, active = $bindable() }: { tabs: { id: string; label: string }[]; active: string } = $props();
</script>

<div class="tabs" role="tablist">
  {#each tabs as t (t.id)}
    <button role="tab" aria-selected={active === t.id} class:active={active === t.id} onclick={() => (active = t.id)}>{t.label}</button>
  {/each}
</div>

<style>
  .tabs { display: flex; gap: 2px; padding: 0 8px; border-bottom: 1px solid var(--border); }
  button { background: none; border: 0; border-bottom: 2px solid transparent; padding: 6px 10px; cursor: pointer; color: var(--text-muted); }
  button:hover { color: var(--text); }
  button.active { color: var(--text); border-bottom-color: var(--accent); }
</style>
