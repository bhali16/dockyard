<script lang="ts">
  import { statsSubscribe, errorMessage } from '../../lib/api';
  import { openStream } from '../../lib/stream';
  import { bytes } from '../../lib/format';
  import type { StatsSample, StreamEvent } from '../../lib/types';
  import { untrack } from 'svelte';

  let { id, running }: { id: string; running: boolean } = $props();
  let samples = $state.raw<StatsSample[]>([]);
  let error = $state('');
  const last = $derived(samples.at(-1));

  $effect(() => {
    if (!running) return;
    untrack(() => { samples = []; error = ''; });
    const s = openStream<StreamEvent<StatsSample>>(
      (h) => statsSubscribe(id, h),
      (ev) => {
        if (ev.type === 'data') samples = [...samples.slice(-59), ev.data];
        else if (ev.type === 'error') error = ev.error.message;
      },
      (e) => (error = errorMessage(e)),
    );
    return () => s.cancel();
  });

  function path(vals: number[], max: number): string {
    if (vals.length < 2) return '';
    const m = Math.max(max, 1e-9);
    return vals.map((v, i) => `${i ? 'L' : 'M'}${((i / 59) * 200).toFixed(1)},${(30 - Math.min(1, v / m) * 28 - 1).toFixed(1)}`).join('');
  }
  const cpu = $derived(path(samples.map((s) => s.cpuPercent), Math.max(100, ...samples.map((s) => s.cpuPercent))));
  const mem = $derived(path(samples.map((s) => s.memUsage), Math.max(...samples.map((s) => s.memLimit), 1)));
</script>

{#if !running}
  <p class="note" style="padding:12px">Stats are only available while the container is running.</p>
{:else}
  <div class="grid">
    <div class="card">
      <div class="lbl">CPU</div><div class="val">{last ? last.cpuPercent.toFixed(1) : '—'}%</div>
      <svg viewBox="0 0 200 30" preserveAspectRatio="none"><path d={cpu} /></svg>
    </div>
    <div class="card">
      <div class="lbl">Memory</div>
      <div class="val">{last ? `${bytes(last.memUsage)} / ${last.memLimit ? bytes(last.memLimit) : 'no limit'}` : '—'}</div>
      <svg viewBox="0 0 200 30" preserveAspectRatio="none"><path d={mem} /></svg>
    </div>
    <div class="card"><div class="lbl">Network rx / tx</div><div class="val">{last ? `${bytes(last.netRx)} / ${bytes(last.netTx)}` : '—'}</div></div>
    <div class="card"><div class="lbl">Block read / write</div><div class="val">{last ? `${bytes(last.blkRead)} / ${bytes(last.blkWrite)}` : '—'}</div></div>
    <div class="card"><div class="lbl">PIDs</div><div class="val">{last ? last.pids : '—'}</div></div>
  </div>
  {#if error}<p class="err-text" style="padding:0 12px">{error}</p>{/if}
{/if}

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 10px; padding: 12px; align-content: start; }
  .card { border: 1px solid var(--border); border-radius: var(--radius); padding: 8px 10px; background: var(--bg-elev); }
  .lbl { color: var(--text-muted); font-size: 12px; } .val { font: 13px var(--mono); margin: 2px 0 4px; }
  svg { width: 100%; height: 30px; display: block; } path { fill: none; stroke: var(--accent); stroke-width: 1.5; vector-effect: non-scaling-stroke; }
</style>
