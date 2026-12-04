<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { X } from 'lucide-svelte';

  let { title, onclose, children, footer, width = 460 }: {
    title: string; onclose: () => void; children: Snippet; footer?: Snippet; width?: number;
  } = $props();
  let el: HTMLDialogElement;

  onMount(() => { el.showModal(); });
</script>

<dialog bind:this={el} oncancel={(e) => { e.preventDefault(); onclose(); }} style:width="min({width}px, 94vw)" aria-label={title}>
  <header>
    <h2>{title}</h2>
    <button class="btn icon ghost" onclick={onclose} aria-label="Close" title="Close"><X size={14} /></button>
  </header>
  <div class="body">{@render children()}</div>
  {#if footer}<footer>{@render footer()}</footer>{/if}
</dialog>

<style>
  dialog { padding: 0; border: 1px solid var(--border); border-radius: 8px; background: var(--bg); color: var(--text); max-height: 88vh; flex-direction: column; margin: auto; }
  dialog[open] { display: flex; }
  dialog::backdrop { background: rgb(0 0 0 / .45); }
  header { display: flex; align-items: center; justify-content: space-between; padding: 8px 8px 8px 14px; border-bottom: 1px solid var(--border); }
  .body { padding: 14px; overflow: auto; min-height: 0; }
  footer { display: flex; justify-content: flex-end; gap: 8px; padding: 10px 14px; border-top: 1px solid var(--border); }
</style>
