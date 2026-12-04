import { buildCancel, buildStart, errorMessage } from '../../lib/api';
import { openStream, type OpenStream } from '../../lib/stream';
import { stripAnsi } from '../../lib/format';
import { data } from '../../lib/stores/data.svelte';
import type { BuildRequest, StreamEvent } from '../../lib/types';

export interface BuildEntry {
  n: number; request: BuildRequest; status: 'running' | 'success' | 'failed' | 'cancelled';
  lines: string[]; error: string; id: string | null; started: number;
}
export const builds = $state<{ items: BuildEntry[] }>({ items: [] });
const streams = new Map<number, OpenStream>();
let counter = 0;
const MAX_LINES = 5000;

/** Starts a build; history lives only in memory for this app session. */
export function startBuild(request: BuildRequest): BuildEntry {
  const entry: BuildEntry = $state({ n: ++counter, request, status: 'running', lines: [], error: '', id: null, started: Date.now() });
  builds.items = [entry, ...builds.items];
  const finish = (status: BuildEntry['status']) => { entry.status = status; streams.delete(entry.n); void data.load('images'); };
  streams.set(entry.n, openStream<StreamEvent<string>>(
    (h) => buildStart(request, h).then((id) => { entry.id = id; return id; }),
    (ev) => {
      if (ev.type === 'data') {
        const add = stripAnsi(ev.data).split(/\r?\n|\r/).filter((l) => l.length);
        entry.lines = entry.lines.concat(add).slice(-MAX_LINES);
      } else if (ev.type === 'end') finish(ev.cancelled ? 'cancelled' : entry.error ? 'failed' : 'success');
      else { entry.error = ev.error.message; finish(ev.error.code === 'cancelled' ? 'cancelled' : 'failed'); }
    },
    (e) => { entry.error = errorMessage(e); finish('failed'); },
  ));
  return entry;
}

export async function cancelBuild(entry: BuildEntry) {
  if (entry.id) { try { await buildCancel(entry.id); return; } catch { /* fall through to stream cancel */ } }
  streams.get(entry.n)?.cancel();
  entry.status = 'cancelled';
}
