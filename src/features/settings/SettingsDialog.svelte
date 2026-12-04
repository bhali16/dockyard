<script lang="ts">
  import Dialog from '../../lib/components/Dialog.svelte';
  import { app, reconnect, saveSettings } from '../../lib/stores/app.svelte';
  import { refreshAll } from '../../lib/stores/live.svelte';
  import { errorMessage } from '../../lib/api';
  import { toast } from '../../lib/stores/toasts.svelte';
  import type { Theme } from '../../lib/types';

  let socket = $state(app.settings.socketPath ?? '');
  let busy = $state(false);
  let error = $state('');
  const s = $derived(app.status);

  async function setTheme(t: Theme) {
    try { await saveSettings({ theme: t }); } catch (e) { toast('error', errorMessage(e)); }
  }
  async function apply(e: Event) {
    e.preventDefault();
    error = '';
    const path = socket.trim();
    if (path && !path.startsWith('/')) { error = 'Socket path must be absolute (start with /)'; return; }
    busy = true;
    try {
      await saveSettings({ socketPath: path || null });
      await reconnect();
      await refreshAll();
    } catch (err) { error = errorMessage(err); }
    finally { busy = false; }
  }
</script>

<Dialog title="Settings" onclose={() => (app.showSettings = false)} width={500}>
  <div class="field"><label for="s-theme">Theme</label>
    <select id="s-theme" value={app.settings.theme} onchange={(e) => setTheme(e.currentTarget.value as Theme)}>
      <option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option>
    </select>
  </div>
  <form onsubmit={apply}>
    <div class="field"><label for="s-sock">Docker socket path override (optional)</label>
      <div class="row-inline">
        <input id="s-sock" type="text" class="mono" bind:value={socket} placeholder="Automatic (DOCKER_HOST, context, default)" spellcheck="false" />
        <button class="btn primary" type="submit" disabled={busy}>{busy ? 'Connecting…' : 'Save and reconnect'}</button>
      </div>
    </div>
    {#if error}<p class="err-text" role="alert">{error}</p>{/if}
  </form>
  <dl class="kv" style="padding:0">
    <dt>Status</dt><dd>{s ? (s.connected ? 'Connected' : 'Disconnected') : 'Unknown'}</dd>
    <dt>Endpoint</dt><dd class="mono">{s?.endpoint ?? '—'}</dd>
    <dt>Source</dt><dd>{s?.endpointSource ?? '—'}</dd>
    <dt>Docker version</dt><dd>{s?.serverVersion ?? '—'}{s?.apiVersion ? ` (API ${s.apiVersion})` : ''}</dd>
    <dt>Platform</dt><dd>{[s?.os, s?.arch].filter(Boolean).join(' / ') || '—'}</dd>
  </dl>
  {#snippet footer()}<button class="btn" onclick={() => (app.showSettings = false)}>Close</button>{/snippet}
</Dialog>
