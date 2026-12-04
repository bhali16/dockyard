<script lang="ts">
  import { ArrowDownToLine, Copy, FileSearch, Play, Tag, Trash2 } from 'lucide-svelte';
  import Table, { type Column } from '../../lib/components/Table.svelte';
  import EmptyState from '../../lib/components/EmptyState.svelte';
  import { removeImage } from '../../lib/api';
  import { age, bytes, shortId } from '../../lib/format';
  import { app } from '../../lib/stores/app.svelte';
  import { data } from '../../lib/stores/data.svelte';
  import { confirmAction, inspectState, showMenu } from '../../lib/stores/dialogs.svelte';
  import { toast } from '../../lib/stores/toasts.svelte';
  import type { ImageSummary } from '../../lib/types';
  import { copyText } from '../containers/actions';
  import RunDialog from '../containers/RunDialog.svelte';
  import PullDialog from './PullDialog.svelte';
  import TagDialog from './TagDialog.svelte';

  const columns: Column[] = [
    { key: 'tags', label: 'Tags', width: 'minmax(140px,2fr)' }, { key: 'id', label: 'ID', width: '110px' },
    { key: 'size', label: 'Size', width: '90px' }, { key: 'age', label: 'Created', width: '90px' },
    { key: 'platform', label: 'Platform', width: '100px' }, { key: 'containers', label: 'Containers', width: '80px' },
  ];
  let filter = $state<'all' | 'dangling'>('all');
  let selected = $state(new Set<string>());
  let pull = $state(false);
  let tagging = $state<ImageSummary | null>(null);
  let running = $state<ImageSummary | null>(null);

  const rows = $derived.by(() => {
    const q = app.search.trim().toLowerCase();
    return data.images
      .filter((i) => filter === 'all' || i.dangling)
      .filter((i) => !q || i.repoTags.some((t) => t.toLowerCase().includes(q)) || i.id.replace('sha256:', '').startsWith(q))
      .toSorted((a, b) => b.created - a.created);
  });
  const label = (i: ImageSummary) => i.repoTags[0] ?? shortId(i.id);

  async function remove(imgs: ImageSummary[]) {
    const ok = await confirmAction({
      title: imgs.length > 1 ? `Remove ${imgs.length} images?` : 'Remove image?',
      message: 'Images in use by containers cannot be removed. Layers shared with other images are kept.',
      confirmLabel: 'Remove', items: imgs.map(label),
    });
    if (!ok) return;
    for (const i of imgs) {
      // Untag each tag (removing by ID fails without force when multiply tagged);
      // the daemon deletes the image after its last tag goes.
      const refs = i.repoTags.length ? i.repoTags : [i.id];
      for (const ref of refs) {
        try { await removeImage(ref); } catch (e) { toast('error', `${ref}: ${(e as { message?: string }).message ?? e}`); break; }
      }
    }
    void data.load('images');
  }

  function menu(imgs: ImageSummary[], x: number, y: number) {
    const one = imgs.length === 1 ? imgs[0] : null;
    showMenu(x, y, [
      ...(one ? [
        { label: 'Run…', icon: Play, onclick: () => (running = one) },
        { label: 'Tag…', icon: Tag, onclick: () => (tagging = one) },
        { label: 'Inspect', icon: FileSearch, onclick: () => (inspectState.target = { kind: 'image' as const, id: one.id, title: label(one) }) },
        { label: 'Copy ID', icon: Copy, onclick: () => void copyText(one.id, 'Image ID copied') },
        { separator: true },
      ] : []),
      { label: imgs.length > 1 ? `Remove ${imgs.length}…` : 'Remove…', icon: Trash2, danger: true, onclick: () => void remove(imgs) },
    ]);
  }
</script>

<div class="view">
  <div class="toolbar">
    <h1>Images</h1>
    <select bind:value={filter} aria-label="Filter images"><option value="all">All</option><option value="dangling">Dangling</option></select>
    <span class="muted">{rows.length} shown</span>
    <div class="spacer"></div>
    <button class="btn primary" onclick={() => (pull = true)}><ArrowDownToLine size={14} /> Pull</button>
  </div>
  {#if !data.loaded.images}
    <EmptyState title="Loading images…" />
  {:else if data.errors.images && !data.images.length}
    <EmptyState title="Could not list images" text={data.errors.images}><button class="btn" onclick={() => data.load('images')}>Retry</button></EmptyState>
  {:else if !rows.length}
    <EmptyState title={app.search ? 'No matching images' : filter === 'dangling' ? 'No dangling images' : 'No images'} text={filter === 'dangling' ? 'Dangling images are untagged layers left behind by rebuilds.' : 'Pull an image to get started.'} />
  {:else}
    <Table {rows} rowKey={(i) => i.id} {columns} bind:selected onmenu={menu} ondelete={remove} onopen={(i) => (running = i)}>
      {#snippet cell(i, key)}
        {#if key === 'tags'}
          {#if i.repoTags.length}<span class="ellipsis mono" title={i.repoTags.join('\n')}>{i.repoTags.join(', ')}</span>
          {:else}<span class="muted">&lt;none&gt;</span>{#if i.dangling}<span class="badge">dangling</span>{/if}{/if}
        {:else if key === 'id'}<span class="mono muted">{shortId(i.id)}</span>
        {:else if key === 'size'}<span title="Total image size. Layers may be shared with other images.">{bytes(i.size)}</span>
        {:else if key === 'age'}<span class="muted">{age(i.created)}</span>
        {:else if key === 'platform'}<span class="muted">{i.platform ?? '—'}</span>
        {:else}<span>{i.containers < 0 ? '—' : i.containers}</span>{/if}
      {/snippet}
    </Table>
  {/if}
</div>

{#if pull}<PullDialog onclose={() => (pull = false)} />{/if}
{#if tagging}<TagDialog image={tagging} onclose={() => (tagging = null)} />{/if}
{#if running}<RunDialog image={running.repoTags[0] ?? running.id} onclose={() => (running = null)} />{/if}
