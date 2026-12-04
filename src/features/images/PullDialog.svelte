<script lang="ts">
  import { onDestroy } from 'svelte';
  import Dialog from '../../lib/components/Dialog.svelte';
  import { pullImage, errorMessage } from '../../lib/api';
  import { openStream, type OpenStream } from '../../lib/stream';
  import { bytes } from '../../lib/format';
  import type { PullProgress, StreamEvent } from '../../lib/types';
  import { data } from '../../lib/stores/data.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let ref = $state('');
  let busy = $state(false);
  let done = $state(false);
  let error = $state('');
  let general = $state('');
  let layers = $state<Record<string, { status: string; current: number | null; total: number | null }>>({});
  let stream: OpenStream | null = null;

  function begin(e: Event) {
    e.preventDefault();
    if (!ref.trim()) return;
    busy = true; done = false; error = ''; general = ''; layers = {};
    stream = openStream<StreamEvent<PullProgress>>(
      (h) => pullImage(ref.trim(), h),
      (ev) => {
        if (ev.type === 'data') {
          const p = ev.data;
          if (p.layer) layers[p.layer] = { status: p.status, current: p.current, total: p.total };
          else general = p.status;
        } else if (ev.type === 'end') { busy = false; done = !ev.cancelled; if (ev.cancelled) general = 'Cancelled'; void data.load('images'); }
        else { busy = false; error = ev.error.message; }
      },
      (e2) => { busy = false; error = errorMessage(e2); },
    );
  }
  function cancelOrClose() { stream?.cancel(); stream = null; onclose(); }
  onDestroy(() => stream?.cancel());
</script>

<Dialog title="Pull image" onclose={cancelOrClose} width={560}>
  <form id="pull-form" onsubmit={begin}>
    <div class="field">
      <label for="pull-ref">Image reference</label>
      <input id="pull-ref" type="text" bind:value={ref} placeholder="alpine:latest" disabled={busy} spellcheck="false" />
    </div>
  </form>
  {#if general}<p class="note">{general}</p>{/if}
  <div class="layers">
    {#each Object.entries(layers) as [id, l] (id)}
      <div class="layer">
        <span class="mono">{id.slice(0, 12)}</span>
        <progress max={l.total ?? 0} value={l.current ?? 0} class:ind={!l.total}></progress>
        <span class="muted ellipsis" title={l.status}>{l.status}{l.total ? ` ${bytes(l.current)} / ${bytes(l.total)}` : ''}</span>
      </div>
    {/each}
  </div>
  {#if error}<p class="err-text" role="alert">{error}</p>{/if}
  {#if done}<p>Pull complete.</p>{/if}
  {#snippet footer()}
    <button class="btn" onclick={cancelOrClose}>{busy ? 'Cancel pull' : 'Close'}</button>
    <button class="btn primary" type="submit" form="pull-form" disabled={busy || !ref.trim()}>Pull</button>
  {/snippet}
</Dialog>

<style>
  .layers { max-height: 260px; overflow: auto; }
  .layer { display: grid; grid-template-columns: 100px 1fr 1.2fr; gap: 8px; align-items: center; padding: 2px 0; font-size: 12px; }
  progress { width: 100%; height: 6px; }
</style>
