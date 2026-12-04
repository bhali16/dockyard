<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, text = '', children }: { title: string; text?: string; children?: Snippet } = $props();
</script>

<div class="empty">
  <strong>{title}</strong>
  {#if text}<p class="muted">{text}</p>{/if}
  {@render children?.()}
</div>

<style>
  .empty { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; padding: 40px 20px; text-align: center; flex: 1; }
  p { margin: 0; max-width: 520px; white-space: pre-line; }
</style>
