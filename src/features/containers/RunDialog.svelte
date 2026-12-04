<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { FolderOpen, Plus, X } from 'lucide-svelte';
  import Dialog from '../../lib/components/Dialog.svelte';
  import { createContainer, errorMessage } from '../../lib/api';
  import { splitArgs } from '../../lib/format';
  import { data } from '../../lib/stores/data.svelte';
  import { toast } from '../../lib/stores/toasts.svelte';
  import type { CreateContainerRequest, MountSpec, PortBinding } from '../../lib/types';

  let { onclose, image: initial = '' }: { onclose: () => void; image?: string } = $props();
  // svelte-ignore state_referenced_locally
  let image = $state(initial);
  let name = $state('');
  let command = $state('');
  let start = $state(true);
  let env = $state<{ k: string; v: string }[]>([]);
  let ports = $state<{ hostPort: string; containerPort: string; protocol: 'tcp' | 'udp' }[]>([]);
  let mounts = $state<MountSpec[]>([]);
  let error = $state('');
  let busy = $state(false);

  async function browse(m: MountSpec) {
    const p = await open({ directory: true, multiple: false }).catch(() => null);
    if (typeof p === 'string') m.source = p;
  }

  function port(s: string, label: string): number {
    const n = Number(s);
    if (!Number.isInteger(n) || n < 1 || n > 65535) throw new Error(`${label} must be a port between 1 and 65535`);
    return n;
  }

  async function submit(e: Event) {
    e.preventDefault();
    error = '';
    try {
      if (!image.trim()) throw new Error('Image is required');
      const pb: PortBinding[] = ports.filter((p) => p.hostPort || p.containerPort).map((p) => ({
        hostIp: null, hostPort: port(p.hostPort, 'Host port'), containerPort: port(p.containerPort, 'Container port'), protocol: p.protocol,
      }));
      const ms = mounts.filter((m) => m.source || m.target);
      for (const m of ms) if (!m.source.trim() || !m.target.startsWith('/')) throw new Error('Mounts need a source and an absolute container path');
      const req: CreateContainerRequest = {
        image: image.trim(), name: name.trim() || null,
        env: env.filter((r) => r.k.trim()).map((r) => `${r.k.trim()}=${r.v}`),
        ports: pb, mounts: ms, command: command.trim() ? splitArgs(command) : null, start,
      };
      busy = true;
      await createContainer(req);
      toast('success', start ? 'Container started' : 'Container created');
      void data.load('containers');
      onclose();
    } catch (err) {
      error = errorMessage(err);
    } finally { busy = false; }
  }
</script>

<Dialog title="Run container" {onclose} width={560}>
  <form id="run-form" onsubmit={submit}>
    <div class="field"><label for="r-image">Image</label><input id="r-image" type="text" bind:value={image} placeholder="nginx:latest" required spellcheck="false" /></div>
    <div class="field"><label for="r-name">Name (optional)</label><input id="r-name" type="text" bind:value={name} spellcheck="false" /></div>

    <div class="field"><span class="lbl">Environment</span>
      {#each env as r, i}
        <div class="row-inline">
          <input type="text" placeholder="KEY" bind:value={r.k} aria-label="Variable name" spellcheck="false" />
          <input type="password" placeholder="value" bind:value={r.v} aria-label="Variable value" autocomplete="off" />
          <button type="button" class="btn icon ghost" onclick={() => env.splice(i, 1)} aria-label="Remove variable"><X size={14} /></button>
        </div>
      {/each}
      <div><button type="button" class="btn" onclick={() => env.push({ k: '', v: '' })}><Plus size={14} /> Variable</button></div>
    </div>

    <div class="field"><span class="lbl">Ports</span>
      {#each ports as p, i}
        <div class="row-inline">
          <input type="number" min="1" max="65535" placeholder="Host" bind:value={p.hostPort} aria-label="Host port" />
          <input type="number" min="1" max="65535" placeholder="Container" bind:value={p.containerPort} aria-label="Container port" />
          <select bind:value={p.protocol} aria-label="Protocol"><option>tcp</option><option>udp</option></select>
          <button type="button" class="btn icon ghost" onclick={() => ports.splice(i, 1)} aria-label="Remove port"><X size={14} /></button>
        </div>
      {/each}
      <div><button type="button" class="btn" onclick={() => ports.push({ hostPort: '', containerPort: '', protocol: 'tcp' })}><Plus size={14} /> Port</button></div>
    </div>

    <div class="field"><span class="lbl">Mounts</span>
      {#each mounts as m, i}
        <div class="row-inline">
          <select bind:value={m.kind} aria-label="Mount type"><option value="bind">bind</option><option value="volume">volume</option></select>
          <input type="text" bind:value={m.source} placeholder={m.kind === 'bind' ? '/host/path' : 'volume name'} aria-label="Source" spellcheck="false" />
          {#if m.kind === 'bind'}<button type="button" class="btn icon" onclick={() => browse(m)} title="Choose folder" aria-label="Choose folder"><FolderOpen size={14} /></button>{/if}
          <input type="text" bind:value={m.target} placeholder="/container/path" aria-label="Container path" spellcheck="false" />
          <label title="Read only"><input type="checkbox" bind:checked={m.readOnly} /> ro</label>
          <button type="button" class="btn icon ghost" onclick={() => mounts.splice(i, 1)} aria-label="Remove mount"><X size={14} /></button>
        </div>
      {/each}
      <div><button type="button" class="btn" onclick={() => mounts.push({ kind: 'bind', source: '', target: '', readOnly: false })}><Plus size={14} /> Mount</button></div>
    </div>

    <div class="field"><label for="r-cmd">Command (optional, overrides image default)</label><input id="r-cmd" type="text" bind:value={command} placeholder={'sh -c "echo hello"'} class="mono" spellcheck="false" /></div>
    <label><input type="checkbox" bind:checked={start} /> Start after creating</label>
    {#if error}<p class="err-text" role="alert">{error}</p>{/if}
  </form>
  {#snippet footer()}
    <button class="btn" onclick={onclose}>Cancel</button>
    <button class="btn primary" type="submit" form="run-form" disabled={busy}>{busy ? 'Working…' : start ? 'Run' : 'Create'}</button>
  {/snippet}
</Dialog>
