<script lang="ts">
  import { Plus } from 'lucide-svelte';
  import Table, { type Column } from '../../lib/components/Table.svelte';
  import StatusDot from '../../lib/components/StatusDot.svelte';
  import EmptyState from '../../lib/components/EmptyState.svelte';
  import { app, setView } from '../../lib/stores/app.svelte';
  import { data } from '../../lib/stores/data.svelte';
  import { showMenu } from '../../lib/stores/dialogs.svelte';
  import type { ContainerSummary } from '../../lib/types';
  import { containerMenu, isRunning, openPort, publishedPorts, runContainerAction, stateColor } from './actions';
  import DetailPane from './DetailPane.svelte';
  import RunDialog from './RunDialog.svelte';

  const columns: Column[] = [
    { key: 'dot', label: '', width: '16px' }, { key: 'name', label: 'Name', width: 'minmax(120px,1.2fr)' },
    { key: 'image', label: 'Image', width: 'minmax(100px,1.2fr)' }, { key: 'ports', label: 'Ports', width: 'minmax(80px,1fr)' },
    { key: 'status', label: 'Status', width: 'minmax(100px,1fr)' },
  ];
  const filter = $derived(app.view.split(':')[1] ?? 'all');
  const rows = $derived.by(() => {
    const q = app.search.trim().toLowerCase();
    return data.containers
      .filter((c) => filter === 'all' || (filter === 'running' ? isRunning(c) : !isRunning(c)))
      .filter((c) => !q || c.name.toLowerCase().includes(q) || c.image.toLowerCase().includes(q) || c.id.startsWith(q))
      .toSorted((a, b) => a.name.localeCompare(b.name));
  });

  let selected = $state(new Set<string>());
  let detailOpen = $state(false);
  let tab = $state('overview');
  let height = $state(320);
  let showRun = $state(false);
  const current = $derived(selected.size === 1 ? data.containers.find((c) => selected.has(c.id)) : undefined);

  function onchange() { detailOpen = selected.size === 1; }
  function toTerminal() { tab = 'terminal'; detailOpen = true; }
  const menu = (cs: ContainerSummary[], x: number, y: number) => showMenu(x, y, containerMenu(cs, { onTerminal: toTerminal }));

  let dragging = false;
  function down(e: PointerEvent) { dragging = true; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); }
  function move(e: PointerEvent) {
    if (dragging) height = Math.min(innerHeight - 160, Math.max(140, innerHeight - e.clientY));
  }
</script>

<div class="view">
  <div class="toolbar">
    <h1>Containers</h1>
    <select value={filter} onchange={(e) => setView(`containers:${e.currentTarget.value}`)} aria-label="Filter containers">
      <option value="all">All</option><option value="running">Running</option><option value="stopped">Stopped</option>
    </select>
    <span class="muted">{rows.length} shown</span>
    <div class="spacer"></div>
    <button class="btn primary" onclick={() => (showRun = true)}><Plus size={14} /> Run</button>
  </div>

  {#if !data.loaded.containers}
    <EmptyState title="Loading containers…" />
  {:else if data.errors.containers && !data.containers.length}
    <EmptyState title="Could not list containers" text={data.errors.containers}>
      <button class="btn" onclick={() => data.load('containers')}>Retry</button>
    </EmptyState>
  {:else if !rows.length}
    <EmptyState title={app.search ? 'No matching containers' : 'No containers'} text={app.search ? '' : 'Use Run to start a container from an image.'} />
  {:else}
    <Table {rows} rowKey={(c) => c.id} {columns} bind:selected {onchange}
      onopen={() => { detailOpen = true; }} ondelete={(cs) => runContainerAction(cs, 'remove')} onmenu={menu}>
      {#snippet cell(c, key)}
        {#if key === 'dot'}<StatusDot color={stateColor(c)} title={c.state + (c.health ? ` (${c.health})` : '')} />
        {:else if key === 'name'}<span class="ellipsis" title={c.name}>{c.name}</span>
        {:else if key === 'image'}<span class="ellipsis mono muted" title={c.image}>{c.image}</span>
        {:else if key === 'ports'}
          <span class="ports ellipsis">
            {#each publishedPorts(c) as p (`${p.publicPort}/${p.privatePort}/${p.protocol}`)}
              {#if p.protocol === 'tcp'}
                <button class="link mono" title="Open http://localhost:{p.publicPort}" onclick={(e) => { e.stopPropagation(); void openPort(c, p.publicPort!); }}>{p.publicPort}</button><span class="muted mono">:{p.privatePort}</span>
              {:else}<span class="mono muted">{p.publicPort}:{p.privatePort}/{p.protocol}</span>{/if}
            {:else}<span class="muted">—</span>{/each}
          </span>
        {:else}<span class="ellipsis muted" title={c.status}>{c.status}</span>{/if}
      {/snippet}
    </Table>
  {/if}

  {#if detailOpen && current}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="split" role="separator" aria-orientation="horizontal" aria-label="Resize detail pane" onpointerdown={down} onpointermove={move} onpointerup={() => (dragging = false)}></div>
    <div class="detail" style:height="{height}px">
      <DetailPane container={current} bind:tab onclose={() => (detailOpen = false)} />
    </div>
  {/if}
</div>

{#if showRun}<RunDialog onclose={() => (showRun = false)} />{/if}

<style>
  .ports { display: inline-flex; gap: 8px; }
  .ports > :global(*) { white-space: nowrap; }
  .split { height: 5px; margin: -3px 0; cursor: row-resize; flex: none; position: relative; z-index: 2; touch-action: none; background: transparent; border-top: 1px solid var(--border); }
  .split:hover { background: color-mix(in srgb, var(--accent) 40%, transparent); }
  .detail { flex: none; display: flex; flex-direction: column; min-height: 0; background: var(--bg); max-height: 70vh; }
  @media (max-width: 900px) { .detail { width: 100%; } }
</style>
