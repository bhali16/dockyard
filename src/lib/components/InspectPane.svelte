<script lang="ts">
  import { inspectResource, errorMessage } from '../api';
  import type { ResourceKind } from '../types';
  import { toast } from '../stores/toasts.svelte';
  import { Copy, Eye, EyeOff } from 'lucide-svelte';

  let { kind, id }: { kind: ResourceKind; id: string } = $props();
  let reveal = $state(false);
  let text = $state('');
  let error = $state('');
  let loading = $state(true);

  $effect(() => {
    const k = kind, i = id, r = reveal;
    let stale = false;
    loading = true;
    inspectResource(k, i, r).then(
      (v) => { if (!stale) { text = JSON.stringify(v, null, 2); error = ''; loading = false; } },
      (e) => { if (!stale) { error = errorMessage(e); loading = false; } },
    );
    return () => { stale = true; };
  });

  async function copy() {
    try { await navigator.clipboard.writeText(text); toast('success', 'Copied'); } catch (e) { toast('error', errorMessage(e)); }
  }
</script>

<div class="pane">
  <div class="bar">
    {#if kind === 'container'}
      <button class="btn" onclick={() => (reveal = !reveal)} title="Environment values are redacted by default">
        {#if reveal}<EyeOff size={14} /> Hide env{:else}<Eye size={14} /> Reveal env{/if}
      </button>
    {/if}
    <button class="btn" onclick={copy} disabled={!text}><Copy size={14} /> Copy</button>
    {#if reveal}<span class="muted">Secrets are visible.</span>{/if}
  </div>
  <div class="scroll">
    {#if error}<pre class="out err-text">{error}</pre>
    {:else if loading && !text}<pre class="out muted">Loading…</pre>
    {:else}<pre class="out">{text}</pre>{/if}
  </div>
</div>

<style>
  .pane { display: flex; flex-direction: column; min-height: 0; height: 100%; }
  .bar { display: flex; gap: 8px; align-items: center; padding: 6px 10px; border-bottom: 1px solid var(--border); }
</style>
