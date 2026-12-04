<script lang="ts">
  import { RefreshCw, Trash2 } from 'lucide-svelte';
  import EmptyState from '../../lib/components/EmptyState.svelte';
  import { cleanupExecute, cleanupPreview, errorMessage } from '../../lib/api';
  import { bytes, shortId } from '../../lib/format';
  import { data } from '../../lib/stores/data.svelte';
  import { confirmAction } from '../../lib/stores/dialogs.svelte';
  import { toast } from '../../lib/stores/toasts.svelte';
  import type { CleanupCategory, CleanupCategoryResult, CleanupPreview } from '../../lib/types';
  import { onMount } from 'svelte';

  const INFO: Record<CleanupCategory, { title: string; text: string }> = {
    stopped_containers: { title: 'Stopped containers', text: 'Containers that are not running (exited, created or dead). Their writable layers are deleted.' },
    dangling_images: { title: 'Dangling images', text: 'Untagged images with no name, usually left behind by rebuilds. This is narrower than "unused" images: tagged images that no container uses are not included.' },
    unused_networks: { title: 'Unused networks', text: 'User-defined networks with no connected containers.' },
    anonymous_volumes: { title: 'Anonymous volumes', text: 'Only anonymous (unnamed) volumes not used by any container. Named volumes are never listed or removed here. Their data is permanently deleted.' },
    build_cache: { title: 'Build cache', text: 'Cached build layers. Removing them makes the next builds slower.' },
  };

  let preview = $state<CleanupPreview | null>(null);
  let loading = $state(false);
  let error = $state('');
  let checked = $state(new Set<CleanupCategory>());
  let results = $state<CleanupCategoryResult[] | null>(null);
  let running = $state(false);

  async function load() {
    loading = true; error = '';
    try { preview = await cleanupPreview(); checked = new Set(); results = null; }
    catch (e) { error = errorMessage(e); }
    finally { loading = false; }
  }
  onMount(load);

  function toggle(c: CleanupCategory) {
    const s = new Set(checked);
    if (!s.delete(c)) s.add(c);
    checked = s;
  }
  const label = (id: string, l: string) => l || shortId(id);

  async function execute() {
    const cats = (preview?.groups ?? []).map((g) => g.category).filter((c) => checked.has(c));
    if (!cats.length) return;
    const ok = await confirmAction({
      title: 'Clean up selected categories?',
      message: 'Items are re-checked by the daemon at execution time, so the final list may differ from the preview. This cannot be undone.',
      confirmLabel: 'Clean up', items: cats.map((c) => INFO[c].title),
    });
    if (!ok) return;
    running = true;
    try {
      results = await cleanupExecute(cats);
      const failed = results.filter((r) => r.error).length;
      toast(failed ? 'error' : 'success', failed ? `Cleanup finished with ${failed} failed categor${failed > 1 ? 'ies' : 'y'}` : 'Cleanup finished');
      checked = new Set();
      void data.load('disk');
      try { preview = await cleanupPreview(); } catch { /* keep old preview */ }
    } catch (e) { toast('error', errorMessage(e)); }
    finally { running = false; }
  }
  const total = $derived(results?.reduce((n, r) => n + r.spaceReclaimed, 0) ?? 0);
</script>

<div class="view">
  <div class="toolbar">
    <h1>Cleanup</h1>
    <button class="btn" onclick={load} disabled={loading || running}><RefreshCw size={14} /> Re-scan</button>
    <div class="spacer"></div>
    <button class="btn danger" disabled={!checked.size || running} onclick={execute}><Trash2 size={14} /> Clean up selected ({checked.size})</button>
  </div>
  <div class="scroll body">
    <p class="note">The preview may change as daemon state changes; the daemon re-checks everything when you run the cleanup. Nothing is selected by default.</p>
    {#if loading && !preview}<EmptyState title="Scanning…" />
    {:else if error}<EmptyState title="Could not preview cleanup" text={error}><button class="btn" onclick={load}>Retry</button></EmptyState>
    {:else if preview}
      {#each preview.groups as g (g.category)}
        {@const info = INFO[g.category]}
        <section class="grp">
          <label class="gh">
            <input type="checkbox" checked={checked.has(g.category)} disabled={!g.items.length || running} onchange={() => toggle(g.category)} />
            <strong>{info.title}</strong><span class="muted">{g.items.length} item{g.items.length === 1 ? '' : 's'}</span>
          </label>
          <p class="note">{info.text}</p>
          {#if g.items.length}
            <details><summary>Show items</summary>
              <ul class="mono">{#each g.items.slice(0, 200) as it (it.id)}<li><span class="ellipsis">{label(it.id, it.label)}</span><span class="muted">{it.size != null ? bytes(it.size) : ''}</span></li>{/each}
                {#if g.items.length > 200}<li class="muted">and {g.items.length - 200} more</li>{/if}</ul>
            </details>
          {/if}
        </section>
      {/each}
    {/if}

    {#if results}
      <section class="grp res">
        <strong>Results</strong>
        {#each results as r (r.category)}
          <div class="rr">
            <span>{INFO[r.category].title}</span>
            <span>{r.deleted.length} deleted</span>
            <span class="muted">{bytes(r.spaceReclaimed)} reclaimed (daemon-reported)</span>
          </div>
          {#if r.error}<p class="err-text">{r.error}</p>{/if}
        {/each}
        <p class="note">Total reported by the daemon: {bytes(total)}</p>
      </section>
    {/if}
  </div>
</div>

<style>
  .body { padding: 10px 12px; }
  .grp { border: 1px solid var(--border); border-radius: var(--radius); padding: 8px 10px; margin-bottom: 8px; background: var(--bg-elev); }
  .gh { display: flex; gap: 8px; align-items: center; margin-bottom: 4px; }
  .grp .note { margin: 0 0 4px; }
  ul { margin: 4px 0 0; padding: 0; list-style: none; max-height: 180px; overflow: auto; }
  li { display: flex; justify-content: space-between; gap: 10px; padding: 1px 0; }
  .rr { display: grid; grid-template-columns: 1fr 100px 1.4fr; gap: 10px; padding: 3px 0; }
  summary { cursor: pointer; color: var(--text-muted); }
</style>
