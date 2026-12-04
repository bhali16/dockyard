<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { FolderOpen, Hammer, Square } from 'lucide-svelte';
  import StatusDot from '../../lib/components/StatusDot.svelte';
  import { toast } from '../../lib/stores/toasts.svelte';
  import { cancelBuild, builds, startBuild, type BuildEntry } from './builds.svelte';

  let contextDir = $state('');
  let dockerfile = $state('');
  let tag = $state('');
  let noCache = $state(false);
  let viewing = $state<number | null>(null);
  const current = $derived(builds.items.find((b) => b.n === viewing) ?? builds.items[0]);
  const color = (b: BuildEntry) => ({ running: 'yellow', success: 'green', failed: 'red', cancelled: 'gray' } as const)[b.status];

  async function pickDir() {
    const p = await open({ directory: true, multiple: false }).catch(() => null);
    if (typeof p === 'string') contextDir = p;
  }
  async function pickFile() {
    const p = await open({ directory: false, multiple: false, defaultPath: contextDir || undefined }).catch(() => null);
    if (typeof p === 'string') dockerfile = p;
  }
  function start(e: Event) {
    e.preventDefault();
    if (!contextDir) { toast('error', 'Choose a build context directory first'); return; }
    viewing = startBuild({ contextDir, dockerfile: dockerfile || null, tag: tag.trim() || null, noCache }).n;
  }
</script>

<div class="view">
  <div class="toolbar"><h1>Builds</h1></div>
  <form class="form" onsubmit={start}>
    <div class="field wide"><label for="b-ctx">Build context</label>
      <div class="row-inline"><input id="b-ctx" type="text" class="mono" bind:value={contextDir} placeholder="Choose a directory" readonly /><button type="button" class="btn" onclick={pickDir}><FolderOpen size={14} /> Choose…</button></div>
    </div>
    <div class="field wide"><label for="b-df">Dockerfile (optional, defaults to Dockerfile in the context)</label>
      <div class="row-inline"><input id="b-df" type="text" class="mono" bind:value={dockerfile} placeholder="Default" readonly />
        <button type="button" class="btn" onclick={pickFile}>Choose…</button>
        {#if dockerfile}<button type="button" class="btn ghost" onclick={() => (dockerfile = '')}>Clear</button>{/if}</div>
    </div>
    <div class="field"><label for="b-tag">Tag (optional)</label><input id="b-tag" type="text" bind:value={tag} placeholder="myapp:dev" spellcheck="false" /></div>
    <label class="nc"><input type="checkbox" bind:checked={noCache} /> No cache</label>
    <button class="btn primary" type="submit" disabled={!contextDir}><Hammer size={14} /> Start build</button>
  </form>
  <p class="note pad">Build history only covers builds started in this app session.</p>

  {#if builds.items.length}
    <div class="body">
      <div class="hist">
        {#each builds.items as b (b.n)}
          <button class="h" class:active={current?.n === b.n} onclick={() => (viewing = b.n)}>
            <StatusDot color={color(b)} title={b.status} />
            <span class="ellipsis mono">{b.request.tag ?? b.request.contextDir}</span>
            <span class="muted">{b.status}</span>
          </button>
        {/each}
      </div>
      {#if current}
        <div class="out-wrap">
          <div class="oh">
            <strong class="ellipsis">{current.request.tag ?? current.request.contextDir}</strong>
            <span class:err-text={current.status === 'failed'} class="muted">
              {current.status === 'running' ? 'Building…' : current.status === 'success' ? 'Build succeeded' : current.status === 'failed' ? 'Build failed' : 'Cancelled'}
            </span>
            <div class="spacer"></div>
            {#if current.status === 'running'}<button class="btn" onclick={() => cancelBuild(current)}><Square size={14} /> Cancel</button>{/if}
          </div>
          <pre class="out scroll mono">{current.lines.join('\n')}{#if current.error}{'\n'}<span class="err-text">{current.error}</span>{/if}</pre>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .form { display: flex; flex-wrap: wrap; gap: 10px 14px; align-items: flex-end; padding: 12px 12px 0; }
  .form .wide { flex: 1 1 320px; margin: 0; } .form .field { margin: 0; }
  .nc { display: inline-flex; gap: 4px; align-items: center; height: 26px; }
  .pad { padding: 8px 12px 0; }
  .body { display: flex; flex: 1; min-height: 0; border-top: 1px solid var(--border); margin-top: 6px; }
  .hist { width: 220px; flex: none; border-right: 1px solid var(--border); overflow: auto; }
  .h { display: flex; gap: 6px; align-items: center; width: 100%; padding: 6px 10px; background: none; border: 0; cursor: pointer; text-align: left; }
  .h:hover { background: var(--bg-hover); } .h.active { background: var(--bg-selected); }
  .out-wrap { flex: 1; min-width: 0; display: flex; flex-direction: column; background: var(--term-bg); }
  .oh { display: flex; gap: 10px; align-items: center; padding: 4px 10px; border-bottom: 1px solid var(--border); background: var(--bg-elev); }
  .out-wrap pre { user-select: text; }
  @media (max-width: 900px) { .hist { width: 120px; } }
</style>
