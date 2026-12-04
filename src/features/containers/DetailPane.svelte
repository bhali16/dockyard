<script lang="ts">
  import { FileSearch, Pause, Play, RotateCw, Square, Terminal, Trash2, X } from 'lucide-svelte';
  import Tabs from '../../lib/components/Tabs.svelte';
  import StatusDot from '../../lib/components/StatusDot.svelte';
  import InspectPane from '../../lib/components/InspectPane.svelte';
  import type { ContainerSummary } from '../../lib/types';
  import { isRunning, runContainerAction, stateColor } from './actions';
  import OverviewTab from './OverviewTab.svelte';
  import LogsTab from './LogsTab.svelte';
  import TerminalTab from './TerminalTab.svelte';
  import StatsTab from './StatsTab.svelte';

  let { container: c, tab = $bindable(), onclose }: { container: ContainerSummary; tab: string; onclose: () => void } = $props();
  const tabs = [
    { id: 'overview', label: 'Overview' }, { id: 'logs', label: 'Logs' }, { id: 'terminal', label: 'Terminal' },
    { id: 'stats', label: 'Stats' }, { id: 'inspect', label: 'Inspect' },
  ];
  const running = $derived(isRunning(c));
  // Keep a terminal session alive when switching tabs, but only once it was opened.
  let termVisited = $state(false);
  $effect(() => { if (tab === 'terminal') termVisited = true; });
</script>

<div class="head">
  <StatusDot color={stateColor(c)} title={c.state} />
  <strong class="ellipsis" title={c.name}>{c.name}</strong>
  <span class="muted">{c.state}</span>
  <div class="spacer"></div>
  {#if running}
    <button class="btn" onclick={() => runContainerAction([c], 'stop')} title="Stop"><Square size={14} /> Stop</button>
    <button class="btn" onclick={() => runContainerAction([c], 'restart')} title="Restart"><RotateCw size={14} /> Restart</button>
    <button class="btn" onclick={() => runContainerAction([c], 'pause')} disabled={c.state !== 'running'} title="Pause"><Pause size={14} /> Pause</button>
  {:else if c.state === 'paused'}
    <button class="btn" onclick={() => runContainerAction([c], 'unpause')} title="Unpause"><Play size={14} /> Unpause</button>
  {:else}
    <button class="btn" onclick={() => runContainerAction([c], 'start')} title="Start"><Play size={14} /> Start</button>
  {/if}
  <button class="btn" onclick={() => (tab = 'terminal')} disabled={!running} title="Open terminal"><Terminal size={14} /></button>
  <button class="btn" onclick={() => (tab = 'inspect')} title="Inspect"><FileSearch size={14} /></button>
  <button class="btn danger" onclick={() => runContainerAction([c], 'remove')} title="Remove…"><Trash2 size={14} /></button>
  <button class="btn icon ghost" onclick={onclose} title="Close detail pane" aria-label="Close detail pane"><X size={14} /></button>
</div>
<Tabs {tabs} bind:active={tab} />

<div class="content">
  {#key c.id}
    {#if tab === 'overview'}<OverviewTab {c} />{/if}
    {#if tab === 'logs'}<LogsTab id={c.id} />{/if}
    {#if termVisited}<div class="fill" hidden={tab !== 'terminal'}><TerminalTab id={c.id} running={running} /></div>{/if}
    {#if tab === 'stats'}<StatsTab id={c.id} running={running} />{/if}
    {#if tab === 'inspect'}<InspectPane kind="container" id={c.id} />{/if}
  {/key}
</div>

<style>
  .head { display: flex; align-items: center; gap: 8px; padding: 6px 10px; flex: none; }
  .content { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; }
  .fill { flex: 1; min-height: 0; display: flex; }
  .fill[hidden] { display: none; }
  .content > :global(*) { flex: 1; min-height: 0; }
</style>
