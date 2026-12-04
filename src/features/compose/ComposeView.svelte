<script lang="ts">
  import { ChevronDown, ChevronRight, FolderOpen, Play, RotateCw, Square, ArrowUp, ArrowDown, X } from 'lucide-svelte';
  import EmptyState from '../../lib/components/EmptyState.svelte';
  import StatusDot from '../../lib/components/StatusDot.svelte';
  import { composeAction, errorMessage, openComposeDir } from '../../lib/api';
  import { openStream, type OpenStream } from '../../lib/stream';
  import { stripAnsi } from '../../lib/format';
  import { app } from '../../lib/stores/app.svelte';
  import { data } from '../../lib/stores/data.svelte';
  import { confirmAction } from '../../lib/stores/dialogs.svelte';
  import { attempt, toast } from '../../lib/stores/toasts.svelte';
  import type { ComposeAction, ComposeProject, StreamEvent } from '../../lib/types';
  import { stateColor } from '../containers/actions';
  import { onDestroy } from 'svelte';

  let expanded = $state(new Set<string>());
  let drawer = $state<{ title: string; lines: string[]; busy: boolean; error: string } | null>(null);
  let stream: OpenStream | null = null;

  const projects = $derived.by(() => {
    const q = app.search.trim().toLowerCase();
    return data.compose.filter((p) => !q || p.name.toLowerCase().includes(q) || p.services.some((s) => s.name.toLowerCase().includes(q)));
  });
  const byId = $derived(new Map(data.containers.map((c) => [c.id, c])));

  function toggle(name: string) {
    const s = new Set(expanded);
    if (!s.delete(name)) s.add(name);
    expanded = s;
  }

  function closeDrawer() { stream?.cancel(); stream = null; drawer = null; }
  onDestroy(() => stream?.cancel());

  async function act(p: ComposeProject, action: ComposeAction) {
    if (action === 'down') {
      const ok = await confirmAction({
        title: `Run "compose down" for ${p.name}?`,
        message: 'Stops and removes this project\'s containers and networks. Named volumes are kept; container data not in a volume is lost.',
        confirmLabel: 'Down', items: p.services.map((s) => s.name),
      });
      if (!ok) return;
    }
    stream?.cancel();
    drawer = { title: `${p.name}: ${action}`, lines: [], busy: true, error: '' };
    const d = drawer!;
    stream = openStream<StreamEvent<string>>(
      (h) => composeAction(p.name, action, h),
      (ev) => {
        if (!d) return;
        if (ev.type === 'data') d.lines = [...d.lines, stripAnsi(ev.data)].slice(-2000);
        else if (ev.type === 'end') { d.busy = false; if (ev.cancelled) d.lines = [...d.lines, '(cancelled)']; void data.load('containers'); void data.load('compose'); }
        else { d.busy = false; d.error = ev.error.message; }
      },
      (e) => { d.busy = false; d.error = errorMessage(e); toast('error', errorMessage(e)); },
    );
  }
  const openDir = (p: ComposeProject) => attempt(() => openComposeDir(p.name));
</script>

<div class="view">
  <div class="toolbar"><h1>Compose projects</h1><span class="muted">{projects.length} shown</span></div>
  {#if !data.loaded.compose}
    <EmptyState title="Loading projects…" />
  {:else if data.errors.compose && !data.compose.length}
    <EmptyState title="Could not list Compose projects" text={data.errors.compose}><button class="btn" onclick={() => data.load('compose')}>Retry</button></EmptyState>
  {:else if !projects.length}
    <EmptyState title="No Compose projects" text="Containers started by docker compose are grouped here using their Compose labels." />
  {:else}
    <div class="scroll">
      {#each projects as p (p.name)}
        {@const open = expanded.has(p.name)}
        <div class="proj">
          <button class="btn icon ghost" onclick={() => toggle(p.name)} aria-expanded={open} aria-label="{open ? 'Collapse' : 'Expand'} {p.name}">
            {#if open}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}
          </button>
          <StatusDot color={p.running === 0 ? 'gray' : p.running === p.total ? 'green' : 'yellow'} title="{p.running}/{p.total} running" />
          <strong class="ellipsis">{p.name}</strong>
          <span class="muted">{p.running}/{p.total} running</span>
          <span class="muted mono ellipsis" title={p.workingDir ?? ''}>{p.workingDir ?? ''}</span>
          <div class="spacer"></div>
          <button class="btn" onclick={() => act(p, 'start')} title="Start existing services" disabled={drawer?.busy}><Play size={14} /> Start</button>
          <button class="btn" onclick={() => act(p, 'stop')} title="Stop services" disabled={drawer?.busy}><Square size={14} /> Stop</button>
          <button class="btn" onclick={() => act(p, 'restart')} title="Restart services" disabled={drawer?.busy}><RotateCw size={14} /> Restart</button>
          <button class="btn" onclick={() => act(p, 'up')} title="docker compose up -d" disabled={drawer?.busy}><ArrowUp size={14} /> Up</button>
          <button class="btn" onclick={() => act(p, 'down')} title="docker compose down" disabled={drawer?.busy}><ArrowDown size={14} /> Down</button>
          {#if p.dirAccessible}<button class="btn" onclick={() => openDir(p)} title={p.workingDir ?? ''}><FolderOpen size={14} /> Open folder</button>{/if}
        </div>
        {#if open}
          {#each p.services as s (s.name)}
            <div class="svc"><span class="ellipsis">{s.name}</span><span class="muted">{s.running}/{s.total} running</span></div>
            {#each s.containerIds as id (id)}
              {@const c = byId.get(id)}
              {#if c}
                <div class="ctr"><StatusDot color={stateColor(c)} title={c.state} /><span class="ellipsis">{c.name}</span><span class="muted ellipsis">{c.status}</span><span class="mono muted ellipsis">{c.image}</span></div>
              {/if}
            {/each}
          {/each}
        {/if}
      {/each}
    </div>
  {/if}

  {#if drawer}
    <div class="drawer">
      <div class="dh">
        <strong>{drawer.title}</strong>
        <span class="muted">{drawer.busy ? 'Running…' : drawer.error ? 'Failed' : 'Finished'}</span>
        <div class="spacer"></div>
        <button class="btn icon ghost" onclick={closeDrawer} title={drawer.busy ? 'Cancel and close' : 'Close'} aria-label="Close"><X size={14} /></button>
      </div>
      <pre class="out">{drawer.lines.join('\n')}{#if drawer.error}{'\n'}<span class="err-text">{drawer.error}</span>{/if}</pre>
    </div>
  {/if}
</div>

<style>
  .proj { display: flex; align-items: center; gap: 8px; padding: 4px 10px; height: 38px; border-bottom: 1px solid var(--border); background: var(--bg-elev); }
  .svc { display: flex; gap: 10px; padding: 4px 12px 4px 52px; font-weight: 500; }
  .ctr { display: grid; grid-template-columns: 12px minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1fr); gap: 10px; align-items: center; padding: 3px 12px 3px 72px; height: 28px; }
  .drawer { flex: none; height: 200px; border-top: 1px solid var(--border); display: flex; flex-direction: column; background: var(--term-bg); }
  .dh { display: flex; gap: 8px; align-items: center; padding: 4px 8px 4px 12px; border-bottom: 1px solid var(--border); }
  .drawer pre { overflow: auto; flex: 1; user-select: text; }
</style>
