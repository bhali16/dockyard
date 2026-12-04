<script lang="ts">
  import { Copy } from 'lucide-svelte';
  import type { ContainerSummary } from '../../lib/types';
  import { age } from '../../lib/format';
  import { copyText, openPort, publishedPorts } from './actions';
  let { c }: { c: ContainerSummary } = $props();
</script>

<dl class="kv">
  <dt>ID</dt><dd class="mono">{c.id} <button class="btn icon ghost" title="Copy ID" aria-label="Copy ID" onclick={() => copyText(c.id, 'Container ID copied')}><Copy size={12} /></button></dd>
  <dt>Image</dt><dd class="mono">{c.image}</dd>
  <dt>Command</dt><dd class="mono">{c.command || '—'}</dd>
  <dt>State</dt><dd>{c.state}{c.health ? ` (${c.health})` : ''} · {c.status}</dd>
  <dt>Created</dt><dd>{age(c.created)}</dd>
  <dt>Ports</dt>
  <dd>
    {#each c.ports as p}
      <span class="mono">
        {#if p.publicPort != null}{p.ip ?? ''}:{#if p.protocol === 'tcp'}<button class="link" onclick={() => openPort(c, p.publicPort!)}>{p.publicPort}</button>{:else}{p.publicPort}{/if}→{/if}{p.privatePort}/{p.protocol}
      </span>{' '}
    {:else}—{/each}
    {#if publishedPorts(c).length === 0 && c.ports.length}<span class="muted">(not published)</span>{/if}
  </dd>
  {#if c.composeProject}<dt>Compose</dt><dd>{c.composeProject}{c.composeService ? ` / ${c.composeService}` : ''}</dd>{/if}
</dl>
