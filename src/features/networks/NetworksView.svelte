<script lang="ts">
  import { Copy, FileSearch, Link2, Plus, Trash2, Unlink } from 'lucide-svelte';
  import Table, { type Column } from '../../lib/components/Table.svelte';
  import EmptyState from '../../lib/components/EmptyState.svelte';
  import Dialog from '../../lib/components/Dialog.svelte';
  import { createNetwork, errorMessage, networkAction, removeNetwork } from '../../lib/api';
  import { app } from '../../lib/stores/app.svelte';
  import { data } from '../../lib/stores/data.svelte';
  import { confirmAction, inspectState, showMenu } from '../../lib/stores/dialogs.svelte';
  import { attempt } from '../../lib/stores/toasts.svelte';
  import type { NetworkSummary } from '../../lib/types';
  import { copyText, isRunning } from '../containers/actions';

  const columns: Column[] = [
    { key: 'name', label: 'Name', width: 'minmax(120px,1.5fr)' }, { key: 'driver', label: 'Driver', width: '80px' },
    { key: 'scope', label: 'Scope', width: '70px' }, { key: 'subnets', label: 'Subnets', width: 'minmax(100px,1.2fr)' },
    { key: 'containers', label: 'Containers', width: 'minmax(100px,1.5fr)' },
  ];
  let selected = $state(new Set<string>());
  let creating = $state(false);
  let form = $state({ name: '', internal: false, subnet: '' });
  let createError = $state('');
  let linking = $state<{ net: NetworkSummary; mode: 'connect' | 'disconnect' } | null>(null);
  let pick = $state('');
  let linkError = $state('');

  const rows = $derived.by(() => {
    const q = app.search.trim().toLowerCase();
    return data.networks.filter((n) => !q || n.name.toLowerCase().includes(q)).toSorted((a, b) => a.name.localeCompare(b.name));
  });
  const blocked = (n: NetworkSummary) => n.builtin ? 'Built-in networks cannot be removed' : n.containers.length ? 'Network has connected containers' : '';
  const choices = $derived(!linking ? [] : linking.mode === 'connect'
    ? data.containers.filter((c) => isRunning(c) && !linking!.net.containers.some((nc) => nc.id === c.id)).map((c) => ({ id: c.id, name: c.name }))
    : linking.net.containers.map((c) => ({ id: c.id, name: c.name })));

  async function remove(nets: NetworkSummary[]) {
    for (const n of nets) {
      if (blocked(n)) { await attempt(() => Promise.reject(new Error(`${n.name}: ${blocked(n)}`))); continue; }
      const ok = await confirmAction({ title: 'Remove network?', message: 'The network will be deleted.', confirmLabel: 'Remove', items: [n.name] });
      if (ok) await attempt(() => removeNetwork(n.id), `Removed ${n.name}`);
    }
    void data.load('networks');
  }

  function menu(nets: NetworkSummary[], x: number, y: number) {
    const one = nets.length === 1 ? nets[0] : null;
    showMenu(x, y, [
      ...(one ? [
        { label: 'Connect container…', icon: Link2, disabled: one.builtin && one.driver === 'null', onclick: () => open(one, 'connect') },
        { label: 'Disconnect container…', icon: Unlink, disabled: !one.containers.length, onclick: () => open(one, 'disconnect') },
        { label: 'Inspect', icon: FileSearch, onclick: () => (inspectState.target = { kind: 'network' as const, id: one.id, title: one.name }) },
        { label: 'Copy ID', icon: Copy, onclick: () => void copyText(one.id, 'Network ID copied') },
        { separator: true },
      ] : []),
      { label: 'Remove…', icon: Trash2, danger: true, disabled: nets.some((n) => !!blocked(n)), title: nets.map(blocked).find(Boolean) || undefined, onclick: () => void remove(nets) },
    ]);
  }
  function open(net: NetworkSummary, mode: 'connect' | 'disconnect') { linking = { net, mode }; pick = ''; linkError = ''; }

  async function create(e: Event) {
    e.preventDefault();
    try {
      await createNetwork({ name: form.name.trim(), internal: form.internal, subnet: form.subnet.trim() || null });
      creating = false; form = { name: '', internal: false, subnet: '' };
      void data.load('networks');
    } catch (err) { createError = errorMessage(err); }
  }
  async function link(e: Event) {
    e.preventDefault();
    if (!linking || !pick) return;
    try { await networkAction(linking.net.id, pick, linking.mode); linking = null; void data.load('networks'); }
    catch (err) { linkError = errorMessage(err); }
  }
</script>

<div class="view">
  <div class="toolbar">
    <h1>Networks</h1><span class="muted">{rows.length} shown</span><div class="spacer"></div>
    <button class="btn primary" onclick={() => { creating = true; createError = ''; }}><Plus size={14} /> Create</button>
  </div>
  {#if !data.loaded.networks}
    <EmptyState title="Loading networks…" />
  {:else if data.errors.networks && !data.networks.length}
    <EmptyState title="Could not list networks" text={data.errors.networks}><button class="btn" onclick={() => data.load('networks')}>Retry</button></EmptyState>
  {:else if !rows.length}
    <EmptyState title={app.search ? 'No matching networks' : 'No networks'} />
  {:else}
    <Table {rows} rowKey={(n) => n.id} {columns} bind:selected onmenu={menu} ondelete={remove}>
      {#snippet cell(n, key)}
        {#if key === 'name'}<span class="ellipsis" title={n.name}>{n.name}</span>{#if n.builtin}<span class="badge">built-in</span>{/if}{#if n.internal}<span class="badge">internal</span>{/if}
        {:else if key === 'driver'}<span class="muted">{n.driver}</span>
        {:else if key === 'scope'}<span class="muted">{n.scope}</span>
        {:else if key === 'subnets'}<span class="ellipsis mono" title={n.subnets.join(', ')}>{n.subnets.join(', ') || '—'}</span>
        {:else}<span class="ellipsis" title={n.containers.map((c) => c.name).join(', ')}>{n.containers.map((c) => c.name).join(', ') || '—'}</span>{/if}
      {/snippet}
    </Table>
  {/if}
</div>

{#if creating}
  <Dialog title="Create network" onclose={() => (creating = false)} width={420}>
    <form id="net-form" onsubmit={create}>
      <div class="field"><label for="n-name">Name</label><input id="n-name" type="text" bind:value={form.name} required spellcheck="false" /></div>
      <div class="field"><label for="n-subnet">Subnet (optional)</label><input id="n-subnet" type="text" bind:value={form.subnet} placeholder="172.30.0.0/16" class="mono" spellcheck="false" /></div>
      <label><input type="checkbox" bind:checked={form.internal} /> Internal (no external connectivity)</label>
      <p class="note" style="margin-top:8px">Driver: bridge</p>
      {#if createError}<p class="err-text" role="alert">{createError}</p>{/if}
    </form>
    {#snippet footer()}
      <button class="btn" onclick={() => (creating = false)}>Cancel</button>
      <button class="btn primary" type="submit" form="net-form">Create</button>
    {/snippet}
  </Dialog>
{/if}

{#if linking}
  <Dialog title="{linking.mode === 'connect' ? 'Connect container to' : 'Disconnect container from'} {linking.net.name}" onclose={() => (linking = null)} width={420}>
    <form id="link-form" onsubmit={link}>
      {#if choices.length}
        <div class="field"><label for="l-c">Container</label>
          <select id="l-c" bind:value={pick} required><option value="" disabled>Select…</option>{#each choices as c (c.id)}<option value={c.id}>{c.name}</option>{/each}</select>
        </div>
      {:else}<p class="note">{linking.mode === 'connect' ? 'No running containers available to connect.' : 'No containers are connected.'}</p>{/if}
      {#if linkError}<p class="err-text" role="alert">{linkError}</p>{/if}
    </form>
    {#snippet footer()}
      <button class="btn" onclick={() => (linking = null)}>Cancel</button>
      <button class="btn primary" type="submit" form="link-form" disabled={!pick}>{linking?.mode === 'connect' ? 'Connect' : 'Disconnect'}</button>
    {/snippet}
  </Dialog>
{/if}
