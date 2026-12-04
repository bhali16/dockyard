<script lang="ts">
  import Dialog from './Dialog.svelte';
  import { confirmState } from '../stores/dialogs.svelte';

  let typed = $state('');
  let cancelBtn: HTMLButtonElement | undefined = $state();
  const c = $derived(confirmState.current);
  const ok = $derived(!c?.requireText || typed === c.requireText);

  $effect(() => { if (c) { typed = ''; queueMicrotask(() => cancelBtn?.focus()); } });

  function done(v: boolean) {
    const cur = confirmState.current;
    confirmState.current = null;
    cur?.resolve(v);
  }
</script>

{#if c}
  <Dialog title={c.title} onclose={() => done(false)} width={420}>
    <p style="margin:0 0 8px">{c.message}</p>
    {#if c.items?.length}
      <ul class="items mono">
        {#each c.items.slice(0, 12) as it}<li>{it}</li>{/each}
        {#if c.items.length > 12}<li class="muted">and {c.items.length - 12} more</li>{/if}
      </ul>
    {/if}
    {#if c.requireText}
      <div class="field">
        <label for="confirm-typed">Type <strong class="mono">{c.requireText}</strong> to confirm</label>
        <input id="confirm-typed" type="text" bind:value={typed} autocomplete="off" spellcheck="false" />
      </div>
    {/if}
    {#snippet footer()}
      <button class="btn" bind:this={cancelBtn} onclick={() => done(false)}>Cancel</button>
      <button class="btn danger" disabled={!ok} onclick={() => done(true)}>{c.confirmLabel}</button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .items { margin: 0 0 10px; padding: 6px 6px 6px 22px; max-height: 160px; overflow: auto; background: var(--bg-elev); border-radius: var(--radius); }
</style>
