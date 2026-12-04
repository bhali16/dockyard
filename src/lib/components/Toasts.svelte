<script lang="ts">
  import { X } from 'lucide-svelte';
  import { dismissToast, toasts } from '../stores/toasts.svelte';
</script>

<div class="toasts" aria-live="polite">
  {#each toasts.items as t (t.id)}
    <div class="toast {t.kind}" role={t.kind === 'error' ? 'alert' : 'status'}>
      <span>{t.message}</span>
      <button class="btn icon ghost" onclick={() => dismissToast(t.id)} aria-label="Dismiss"><X size={12} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; right: 12px; bottom: 12px; display: flex; flex-direction: column; gap: 6px; z-index: 100; max-width: 420px; }
  .toast { display: flex; align-items: flex-start; gap: 8px; padding: 8px 8px 8px 12px; background: var(--bg-elev); border: 1px solid var(--border); border-left: 3px solid var(--accent); border-radius: var(--radius); box-shadow: 0 4px 16px rgb(0 0 0 / .25); overflow-wrap: anywhere; }
  .toast.error { border-left-color: var(--red); } .toast.success { border-left-color: var(--green); }
  .toast span { flex: 1; padding-top: 3px; }
</style>
