<script lang="ts">
  import { RefreshCw, Search, Settings } from 'lucide-svelte';
  import StatusDot from './StatusDot.svelte';
  import { app, connState } from '../stores/app.svelte';
  import { refreshAll } from '../stores/live.svelte';

  const st = $derived(connState());
  const label = $derived({ loading: 'Connecting…', connected: 'Connected', disconnected: 'Disconnected', permission_denied: 'Permission denied' }[st]);
  const color = $derived(st === 'connected' ? 'green' : st === 'loading' ? 'yellow' : 'red');
  const tip = $derived(app.status
    ? `${app.status.endpoint} (${app.status.endpointSource})` + (app.status.serverVersion ? `\nDocker ${app.status.serverVersion}, API ${app.status.apiVersion ?? '?'}` : '') + (app.status.error ? `\n${app.status.error.message}` : '')
    : 'Connecting');
  let spinning = $state(false);
  async function refresh() { spinning = true; await refreshAll(); spinning = false; }
</script>

<header class="top">
  <strong>Dockyard</strong>
  <span class="conn" title={tip}><StatusDot {color} title={label} />{label}</span>
  <div class="search">
    <Search size={14} />
    <input type="text" placeholder="Filter current list" bind:value={app.search} aria-label="Filter current list" />
  </div>
  <button class="btn icon" onclick={refresh} title="Refresh" aria-label="Refresh"><RefreshCw size={14} class={spinning ? 'spin' : ''} /></button>
  <button class="btn icon" onclick={() => (app.showSettings = true)} title="Settings" aria-label="Settings"><Settings size={14} /></button>
</header>

<style>
  .top { display: flex; align-items: center; gap: 12px; height: 40px; padding: 0 10px; border-bottom: 1px solid var(--border); background: var(--bg-elev); flex: none; }
  .conn { display: inline-flex; align-items: center; gap: 6px; color: var(--text-muted); cursor: default; white-space: nowrap; }
  .search { position: relative; margin: 0 auto; width: min(360px, 40%); display: flex; align-items: center; }
  .search :global(svg) { position: absolute; left: 8px; color: var(--text-muted); pointer-events: none; }
  .search input { width: 100%; padding-left: 28px; }
  :global(.spin) { animation: spin .8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
