<script lang="ts">
  import { Box, Eraser, HardDrive, Hammer, Layers, Network, Play, Boxes, Container } from 'lucide-svelte';
  import { app, saveSettings, setView } from '../stores/app.svelte';
  import { data } from '../stores/data.svelte';
  import { bytes } from '../format';

  const groups = [
    { title: 'Containers', items: [
      { id: 'containers:all', label: 'All', icon: Container },
      { id: 'containers:running', label: 'Running', icon: Play },
      { id: 'compose', label: 'Compose', icon: Boxes },
    ] },
    { title: '', items: [
      { id: 'images', label: 'Images', icon: Layers },
      { id: 'volumes', label: 'Volumes', icon: HardDrive },
      { id: 'networks', label: 'Networks', icon: Network },
      { id: 'builds', label: 'Builds', icon: Hammer },
      { id: 'cleanup', label: 'Cleanup', icon: Eraser },
    ] },
  ];
  const cur = $derived(app.view.startsWith('containers:') && app.view !== 'containers:running' ? 'containers:all' : app.view);
  const d = $derived(data.disk);
  const usage = $derived(d ? [
    ['Images', d.images], ['Containers', d.containers], ['Volumes', d.volumes], ['Build cache', d.buildCache],
  ] as const : []);

  let resizing = false;
  function down(e: PointerEvent) { resizing = true; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); }
  function move(e: PointerEvent) { if (resizing) app.settings.sidebarWidth = Math.min(360, Math.max(150, Math.round(e.clientX))); }
  function up() {
    if (!resizing) return;
    resizing = false;
    void saveSettings({ sidebarWidth: app.settings.sidebarWidth }).catch(() => {});
  }
</script>

<nav class="side" style:--w="{app.settings.sidebarWidth}px" aria-label="Resources">
  {#each groups as g}
    {#if g.title}<div class="group">{g.title}</div>{:else}<div class="sep"></div>{/if}
    {#each g.items as it (it.id)}
      {@const Icon = it.icon}
      <button class="item" class:active={cur === it.id} onclick={() => setView(it.id)} title={it.label} aria-current={cur === it.id ? 'page' : undefined}>
        <Icon size={15} /><span class="lbl">{it.label}</span>
        {#if it.id === 'containers:all' && data.loaded.containers}<span class="count">{data.containers.length}</span>{/if}
        {#if it.id === 'containers:running' && data.loaded.containers}<span class="count">{data.containers.filter((c) => c.state === 'running').length}</span>{/if}
      </button>
    {/each}
  {/each}
  <div class="spacer"></div>
  {#if d}
    <div class="disk" title="Disk usage reported by the daemon (shared layers are counted once)">
      <div class="group">Disk usage</div>
      {#each usage as [name, u]}
        <div class="line"><span>{name}</span><span class="mono">{bytes(u.size)}</span></div>
      {/each}
    </div>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class="handle" role="separator" aria-orientation="vertical" aria-label="Resize sidebar" onpointerdown={down} onpointermove={move} onpointerup={up}></div>
</nav>

<style>
  .side { position: relative; width: var(--w); flex: none; display: flex; flex-direction: column; padding: 8px 6px; border-right: 1px solid var(--border); background: var(--bg-elev); overflow: hidden auto; }
  .group { padding: 8px 8px 4px; font-size: 11px; letter-spacing: .06em; text-transform: uppercase; color: var(--text-muted); }
  .sep { height: 8px; }
  .item { display: flex; align-items: center; gap: 8px; height: 28px; padding: 0 8px; background: none; border: 0; border-radius: var(--radius); cursor: pointer; text-align: left; }
  .item:hover { background: var(--bg-hover); }
  .item.active { background: var(--bg-selected); }
  .lbl { flex: 1; }
  .count { color: var(--text-muted); font-size: 12px; }
  .spacer { flex: 1; }
  .disk { padding: 4px 8px 4px; border-top: 1px solid var(--border); }
  .disk .group { padding-left: 0; }
  .line { display: flex; justify-content: space-between; font-size: 12px; color: var(--text-muted); line-height: 1.7; }
  .handle { position: absolute; top: 0; right: -3px; width: 6px; height: 100%; cursor: col-resize; touch-action: none; }
  .handle:hover { background: color-mix(in srgb, var(--accent) 35%, transparent); }
  @media (max-width: 900px) {
    .side { width: 48px; padding: 8px 4px; }
    .lbl, .count, .group, .disk, .handle { display: none; }
    .item { justify-content: center; padding: 0; }
  }
</style>
