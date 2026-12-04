<script lang="ts">
  import { Copy, FileSearch, Plus, Trash2 } from 'lucide-svelte';
  import Table, { type Column } from '../../lib/components/Table.svelte';
  import EmptyState from '../../lib/components/EmptyState.svelte';
  import Dialog from '../../lib/components/Dialog.svelte';
  import { createVolume, errorMessage, removeVolume } from '../../lib/api';
  import { ageIso, bytes } from '../../lib/format';
  import { app } from '../../lib/stores/app.svelte';
  import { data } from '../../lib/stores/data.svelte';
  import { confirmAction, inspectState, showMenu } from '../../lib/stores/dialogs.svelte';
  import { attempt } from '../../lib/stores/toasts.svelte';
  import type { VolumeSummary } from '../../lib/types';
  import { copyText } from '../containers/actions';

  const columns: Column[] = [
    { key: 'name', label: 'Name', width: 'minmax(140px,2fr)' }, { key: 'driver', label: 'Driver', width: '80px' },
    { key: 'size', label: 'Size', width: '90px' }, { key: 'used', label: 'Used by', width: 'minmax(100px,1.5fr)' },
    { key: 'created', label: 'Created', width: '90px' },
  ];
  let selected = $state(new Set<string>());
  let creating = $state(false);
  let newName = $state('');
  let createError = $state('');

  const rows = $derived.by(() => {
    const q = app.search.trim().toLowerCase();
    return data.volumes.filter((v) => !q || v.name.toLowerCase().includes(q)).toSorted((a, b) => a.name.localeCompare(b.name));
  });

  async function remove(vols: VolumeSummary[]) {
    for (const v of vols) {
      if (v.usedBy.length) { await attempt(() => Promise.reject(new Error(`${v.name} is in use by ${v.usedBy.join(', ')}`))); continue; }
      const ok = await confirmAction({
        title: 'Delete volume and its data?',
        message: `All data stored in this volume will be permanently deleted. This cannot be undone.`,
        confirmLabel: 'Delete volume', requireText: v.name, items: [v.name],
      });
      if (!ok) continue;
      await attempt(() => removeVolume(v.name), `Removed ${v.name}`);
    }
    void data.load('volumes');
  }

  function menu(vols: VolumeSummary[], x: number, y: number) {
    const one = vols.length === 1 ? vols[0] : null;
    showMenu(x, y, [
      ...(one ? [
        { label: 'Inspect', icon: FileSearch, onclick: () => (inspectState.target = { kind: 'volume' as const, id: one.name, title: one.name }) },
        { label: 'Copy name', icon: Copy, onclick: () => void copyText(one.name, 'Volume name copied') },
        { separator: true },
      ] : []),
      { label: 'Remove…', icon: Trash2, danger: true, disabled: vols.some((v) => v.usedBy.length > 0), title: vols.some((v) => v.usedBy.length > 0) ? 'Volume is in use by a container' : undefined, onclick: () => void remove(vols) },
    ]);
  }

  async function create(e: Event) {
    e.preventDefault();
    try { await createVolume(newName.trim()); creating = false; newName = ''; void data.load('volumes'); }
    catch (err) { createError = errorMessage(err); }
  }
</script>

<div class="view">
  <div class="toolbar">
    <h1>Volumes</h1><span class="muted">{rows.length} shown</span><div class="spacer"></div>
    <button class="btn primary" onclick={() => { creating = true; createError = ''; }}><Plus size={14} /> Create</button>
  </div>
  {#if !data.loaded.volumes}
    <EmptyState title="Loading volumes…" />
  {:else if data.errors.volumes && !data.volumes.length}
    <EmptyState title="Could not list volumes" text={data.errors.volumes}><button class="btn" onclick={() => data.load('volumes')}>Retry</button></EmptyState>
  {:else if !rows.length}
    <EmptyState title={app.search ? 'No matching volumes' : 'No volumes'} text="Volumes keep data outside the container lifecycle." />
  {:else}
    <Table {rows} rowKey={(v) => v.name} {columns} bind:selected onmenu={menu} ondelete={remove}>
      {#snippet cell(v, key)}
        {#if key === 'name'}<span class="ellipsis mono" title={v.name}>{v.name}</span>{#if v.anonymous}<span class="badge">anonymous</span>{/if}
        {:else if key === 'driver'}<span class="muted">{v.driver}</span>
        {:else if key === 'size'}<span>{bytes(v.size)}</span>
        {:else if key === 'used'}<span class="ellipsis" title={v.usedBy.join(', ')}>{v.usedBy.length ? v.usedBy.join(', ') : '—'}</span>
        {:else}<span class="muted">{ageIso(v.createdAt)}</span>{/if}
      {/snippet}
    </Table>
  {/if}
</div>

{#if creating}
  <Dialog title="Create volume" onclose={() => (creating = false)} width={400}>
    <form id="vol-form" onsubmit={create}>
      <div class="field"><label for="v-name">Name</label><input id="v-name" type="text" bind:value={newName} required spellcheck="false" /></div>
      {#if createError}<p class="err-text" role="alert">{createError}</p>{/if}
    </form>
    {#snippet footer()}
      <button class="btn" onclick={() => (creating = false)}>Cancel</button>
      <button class="btn primary" type="submit" form="vol-form">Create</button>
    {/snippet}
  </Dialog>
{/if}
