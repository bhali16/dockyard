import { Copy, ExternalLink, Pause, Play, RotateCw, Square, Terminal, Trash2, FileSearch } from 'lucide-svelte';
import { containerAction, errorMessage, openContainerPort } from '../../lib/api';
import type { ContainerAction, ContainerSummary, PortMapping } from '../../lib/types';
import { confirmAction, inspectState, type MenuItem } from '../../lib/stores/dialogs.svelte';
import { data } from '../../lib/stores/data.svelte';
import { toast } from '../../lib/stores/toasts.svelte';

export const isRunning = (c: ContainerSummary) => c.state === 'running' || c.state === 'restarting';

export function stateColor(c: ContainerSummary): 'green' | 'yellow' | 'red' | 'gray' {
  switch (c.state) {
    case 'running': return c.health === 'unhealthy' ? 'red' : c.health === 'starting' ? 'yellow' : 'green';
    case 'paused': case 'restarting': case 'removing': return 'yellow';
    case 'dead': return 'red';
    default: return 'gray';
  }
}

/** Published TCP ports, de-duplicated across IPv4/IPv6 bindings. */
export function publishedPorts(c: ContainerSummary): PortMapping[] {
  const seen = new Set<string>();
  return c.ports.filter((p) => {
    if (p.publicPort == null) return false;
    const k = `${p.publicPort}/${p.privatePort}/${p.protocol}`;
    return seen.has(k) ? false : (seen.add(k), true);
  });
}

export async function openPort(c: ContainerSummary, port: number) {
  try { await openContainerPort(c.id, port); } catch (e) { toast('error', errorMessage(e)); }
}

export async function copyText(text: string, what = 'Copied') {
  try { await navigator.clipboard.writeText(text); toast('success', what); } catch (e) { toast('error', errorMessage(e)); }
}

export async function runContainerAction(cs: ContainerSummary[], action: ContainerAction) {
  if (!cs.length) return;
  if (action === 'remove') {
    const ok = await confirmAction({
      title: cs.length > 1 ? `Remove ${cs.length} containers?` : 'Remove container?',
      message: 'The container and its writable layer will be deleted. Running containers must be stopped first. This cannot be undone.',
      confirmLabel: 'Remove', items: cs.map((c) => c.name),
    });
    if (!ok) return;
  }
  const res = await Promise.allSettled(cs.map((c) => containerAction(c.id, action)));
  res.forEach((r, i) => { if (r.status === 'rejected') toast('error', `${cs[i].name}: ${errorMessage(r.reason)}`); });
  void data.load('containers');
  if (data.loaded.compose) void data.load('compose');
}

export function containerMenu(cs: ContainerSummary[], opts: { onTerminal?: (c: ContainerSummary) => void } = {}): MenuItem[] {
  const one = cs.length === 1 ? cs[0] : null;
  const any = (f: (c: ContainerSummary) => boolean) => cs.some(f);
  const act = (a: ContainerAction, f: (c: ContainerSummary) => boolean) => () => void runContainerAction(cs.filter(f), a);
  const items: MenuItem[] = [
    { label: 'Start', icon: Play, disabled: !any((c) => !isRunning(c) && c.state !== 'paused'), onclick: act('start', (c) => !isRunning(c) && c.state !== 'paused') },
    { label: 'Stop', icon: Square, disabled: !any(isRunning), onclick: act('stop', (c) => isRunning(c) || c.state === 'paused') },
    { label: 'Restart', icon: RotateCw, onclick: act('restart', () => true) },
    { label: 'Pause', icon: Pause, disabled: !any((c) => c.state === 'running'), onclick: act('pause', (c) => c.state === 'running') },
    { label: 'Unpause', icon: Play, disabled: !any((c) => c.state === 'paused'), onclick: act('unpause', (c) => c.state === 'paused') },
  ];
  if (one) {
    items.push({ separator: true });
    if (opts.onTerminal) items.push({ label: 'Terminal', icon: Terminal, disabled: !isRunning(one), onclick: () => opts.onTerminal?.(one) });
    items.push({ label: 'Inspect', icon: FileSearch, onclick: () => (inspectState.target = { kind: 'container', id: one.id, title: one.name }) });
    items.push({ label: 'Copy ID', icon: Copy, onclick: () => void copyText(one.id, 'Container ID copied') });
    for (const p of publishedPorts(one).filter((p) => p.protocol === 'tcp').slice(0, 4))
      items.push({ label: `Open localhost:${p.publicPort}`, icon: ExternalLink, onclick: () => void openPort(one, p.publicPort!) });
  }
  items.push({ separator: true }, { label: cs.length > 1 ? `Remove ${cs.length}…` : 'Remove…', icon: Trash2, danger: true, onclick: () => void runContainerAction(cs, 'remove') });
  return items;
}
