import { streamCancel } from './api';

export interface OpenStream { cancel(): void }

/**
 * Starts a backend stream and guarantees it is cancelled exactly once, even if
 * cancel() is called before the stream id arrives. Events after cancel are dropped.
 */
export function openStream<E>(
  start: (h: (e: E) => void) => Promise<string>,
  onEvent: (e: E) => void,
  onFail: (e: unknown) => void,
): OpenStream {
  let dead = false;
  let id: string | null = null;
  start((e) => { if (!dead) onEvent(e); }).then(
    (sid) => { if (dead) void streamCancel(sid).catch(() => {}); else id = sid; },
    (err) => { if (!dead) onFail(err); },
  );
  return {
    cancel() {
      if (dead) return;
      dead = true;
      if (id) void streamCancel(id).catch(() => {});
    },
  };
}
