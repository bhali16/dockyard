<script lang="ts">
  import { Copy, Download, Pause, Play } from 'lucide-svelte';
  import { logsSubscribe, errorMessage } from '../../lib/api';
  import { openStream } from '../../lib/stream';
  import { download, stripAnsi } from '../../lib/format';
  import { toast } from '../../lib/stores/toasts.svelte';
  import { untrack } from 'svelte';
  import type { LogLine, StreamEvent } from '../../lib/types';

  const MAX_LINES = 10_000, MAX_BYTES = 5 * 1024 * 1024, MAX_DOM = 2000;
  interface Line { n: number; err: boolean; text: string }

  let { id }: { id: string } = $props();
  let tail = $state(200);
  let timestamps = $state(false);
  let paused = $state(false);
  let query = $state('');
  let status = $state<'live' | 'ended' | 'error'>('live');
  let error = $state('');
  let view = $state.raw<Line[]>([]);
  let total = $state(0);
  let box: HTMLDivElement | undefined = $state();

  let buf: Line[] = [];
  let bytes = 0;
  let seq = 0;
  let raf = 0;
  let stick = true;

  function push(lines: { stream: string; text: string }[]) {
    for (const l of lines) {
      const text = stripAnsi(l.text.replace(/\r?\n$/, ''));
      buf.push({ n: ++seq, err: l.stream === 'stderr', text });
      bytes += text.length * 2 + 16;
    }
    while (buf.length > MAX_LINES || bytes > MAX_BYTES) { bytes -= buf.shift()!.text.length * 2 + 16; }
    schedule();
  }
  function schedule() { if (!raf && !paused) raf = requestAnimationFrame(flush); }
  function flush() {
    raf = 0;
    if (paused) return;
    const q = query.trim().toLowerCase();
    const src = q ? buf.filter((l) => l.text.toLowerCase().includes(q)) : buf;
    total = src.length;
    view = src.length > MAX_DOM ? src.slice(-MAX_DOM) : src.slice();
    if (stick) queueMicrotask(() => box && (box.scrollTop = box.scrollHeight));
  }

  $effect(() => {
    const opts = { tail, timestamps, follow: true };
    untrack(() => { buf = []; bytes = 0; view = []; total = 0; status = 'live'; error = ''; stick = true; });
    const s = openStream<StreamEvent<LogLine[]>>(
      (h) => logsSubscribe(id, opts, h),
      (ev) => {
        if (ev.type === 'data') push(ev.data);
        else if (ev.type === 'end') status = 'ended';
        else { status = 'error'; error = ev.error.message; }
      },
      (e) => { status = 'error'; error = errorMessage(e); },
    );
    return () => { s.cancel(); cancelAnimationFrame(raf); raf = 0; };
  });
  $effect(() => { void query; void paused; untrack(() => { cancelAnimationFrame(raf); raf = 0; schedule(); }); });

  const fullText = () => buf.filter((l) => !query.trim() || l.text.toLowerCase().includes(query.trim().toLowerCase())).map((l) => l.text).join('\n');
  async function copy() { try { await navigator.clipboard.writeText(fullText()); toast('success', 'Logs copied'); } catch (e) { toast('error', errorMessage(e)); } }
  function onscroll() { if (box) stick = box.scrollHeight - box.scrollTop - box.clientHeight < 24; }
</script>

<div class="logs">
  <div class="bar">
    <select bind:value={tail} aria-label="Tail lines" title="Initial history">
      {#each [100, 200, 1000, 5000] as n}<option value={n}>Last {n}</option>{/each}
      <option value={0}>All</option>
    </select>
    <label><input type="checkbox" bind:checked={timestamps} /> Timestamps</label>
    <button class="btn" onclick={() => (paused = !paused)} title={paused ? 'Resume appending' : 'Pause appending (output keeps buffering)'}>
      {#if paused}<Play size={14} /> Resume{:else}<Pause size={14} /> Pause{/if}
    </button>
    <input type="text" placeholder="Search logs" bind:value={query} aria-label="Search logs" />
    <button class="btn" onclick={copy} title="Copy"><Copy size={14} /></button>
    <button class="btn" onclick={() => download(`${id.slice(0, 12)}.log`, fullText())} title="Download"><Download size={14} /></button>
    <span class="muted st">{status === 'live' ? 'Following' : status === 'ended' ? 'Stream ended' : 'Error'}</span>
  </div>
  <div class="box mono" bind:this={box} {onscroll}>
    {#if total > view.length}<div class="muted">Showing last {view.length} of {total} buffered lines. Download for the full buffer.</div>{/if}
    {#each view as l (l.n)}<div class="ln" class:err={l.err}>{l.text}</div>{/each}
    {#if error}<div class="err-text">{error}</div>{/if}
    {#if !view.length && !error}<div class="muted">{status === 'live' ? 'No output yet.' : 'No output.'}</div>{/if}
  </div>
</div>

<style>
  .logs { display: flex; flex-direction: column; min-height: 0; }
  .bar { display: flex; gap: 8px; align-items: center; padding: 6px 10px; border-bottom: 1px solid var(--border); flex-wrap: wrap; }
  .bar input[type='text'] { flex: 1; min-width: 120px; }
  .bar label { display: inline-flex; gap: 4px; align-items: center; }
  .st { margin-left: auto; }
  .box { flex: 1; overflow: auto; padding: 6px 10px; background: var(--term-bg); user-select: text; min-height: 0; }
  .ln { white-space: pre-wrap; overflow-wrap: anywhere; }
  .ln.err { color: var(--red); background: color-mix(in srgb, var(--red) 8%, transparent); }
</style>
