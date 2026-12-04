<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Terminal } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import '@xterm/xterm/css/xterm.css';
  import { execResize, execStart, execWrite, errorMessage, streamCancel } from '../../lib/api';
  import { app } from '../../lib/stores/app.svelte';
  import { toast } from '../../lib/stores/toasts.svelte';

  let { id, running }: { id: string; running: boolean } = $props();
  let host: HTMLDivElement;
  let reconnectBtn = $state<HTMLButtonElement>();
  let phase = $state<'idle' | 'running' | 'exited' | 'error'>('idle');
  let message = $state('');
  let term: Terminal;
  let fit: FitAddon;
  let session: string | null = null;
  let gen = 0;
  let destroyed = false;

  const css = (n: string) => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
  const themeOf = () => ({ background: css('--term-bg'), foreground: css('--term-fg'), cursor: css('--accent'), selectionBackground: css('--bg-selected') });
  const b64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

  function closeSession() {
    gen++;
    if (session) void streamCancel(session).catch(() => {});
    session = null;
  }

  /** Nearest selected tab button in an ancestor (the detail pane's tab bar). */
  function activeTab(): HTMLElement | null {
    for (let el = host.parentElement; el; el = el.parentElement) {
      const t = el.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]');
      if (t) return t;
    }
    return null;
  }

  /** Leave xterm when the session ends so keyboard focus is not trapped. */
  async function ended() {
    session = null;
    term.blur();
    await tick();
    reconnectBtn?.focus();
  }

  function start() {
    closeSession();
    const my = gen;
    term.reset();
    phase = 'running'; message = '';
    try { fit.fit(); } catch { /* hidden */ }
    execStart(id, term.cols, term.rows, (ev) => {
      if (my !== gen) return;
      if (ev.type === 'output') term.write(b64(ev.data));
      else if (ev.type === 'exit') { phase = 'exited'; message = ev.code == null ? 'Session ended' : `Exited with code ${ev.code}`; void ended(); }
      else { phase = 'error'; message = ev.error.message; void ended(); }
    }).then(
      (sid) => { if (my !== gen || destroyed) void streamCancel(sid).catch(() => {}); else { session = sid; term.focus(); } },
      (e) => { if (my === gen) { phase = 'error'; message = errorMessage(e); } },
    );
  }

  onMount(() => {
    term = new Terminal({ fontFamily: 'ui-monospace, "JetBrains Mono", monospace', fontSize: 13, cursorBlink: true, theme: themeOf(), scrollback: 5000 });
    fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host);
    term.attachCustomKeyEventHandler((e) => {
      if (e.type === 'keydown' && e.ctrlKey && e.shiftKey) {
        // Escape hatch: plain Tab belongs to the shell, Ctrl+Shift+Tab returns focus to the tab bar.
        if (e.code === 'Tab') { term.blur(); activeTab()?.focus(); return false; }
        if (e.code === 'KeyC') { const s = term.getSelection(); if (s) void navigator.clipboard.writeText(s).catch((er) => toast('error', errorMessage(er))); return false; }
        if (e.code === 'KeyV') { void navigator.clipboard.readText().then((t) => term.paste(t)).catch((er) => toast('error', errorMessage(er))); return false; }
      }
      return true;
    });
    term.onData((d) => { if (session) void execWrite(session, d).catch(() => {}); });
    const ro = new ResizeObserver(() => {
      if (!host.clientWidth || !host.clientHeight) return;
      try { fit.fit(); } catch { return; }
      if (session) void execResize(session, term.cols, term.rows).catch(() => {});
    });
    ro.observe(host);
    if (running) requestAnimationFrame(start);
    return () => { destroyed = true; ro.disconnect(); closeSession(); term.dispose(); };
  });

  $effect(() => { void app.resolved; if (term) term.options.theme = themeOf(); });
</script>

<div class="wrap">
  <div class="term" bind:this={host}></div>
  {#if !running && phase === 'idle'}
    <div class="msg muted">The container is not running. Start it to open a terminal.</div>
  {:else if phase === 'exited' || phase === 'error'}
    <div class="msg" class:err-text={phase === 'error'}>
      {message}
      <button class="btn" bind:this={reconnectBtn} onclick={start} disabled={!running}>Reconnect</button>
    </div>
  {/if}
</div>

<style>
  .wrap { position: relative; flex: 1; min-height: 0; background: var(--term-bg); display: flex; flex-direction: column; }
  .term { flex: 1; min-height: 0; padding: 4px 6px; overflow: hidden; }
  .msg { position: absolute; left: 0; right: 0; bottom: 0; padding: 6px 10px; background: var(--bg-elev); border-top: 1px solid var(--border); display: flex; gap: 10px; align-items: center; }
</style>
