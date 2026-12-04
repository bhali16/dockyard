import { errorMessage } from '../api';

export interface Toast { id: number; kind: 'info' | 'success' | 'error'; message: string }
export const toasts = $state<{ items: Toast[] }>({ items: [] });
let next = 0;

export function dismissToast(id: number) {
  toasts.items = toasts.items.filter((t) => t.id !== id);
}

export function toast(kind: Toast['kind'], message: string) {
  const id = ++next;
  toasts.items = [...toasts.items.slice(-4), { id, kind, message }];
  setTimeout(() => dismissToast(id), kind === 'error' ? 9000 : 4000);
}

/** Runs an async action; failures become error toasts. Returns undefined on failure. */
export async function attempt<T>(fn: () => Promise<T>, okMessage?: string): Promise<T | undefined> {
  try {
    const r = await fn();
    if (okMessage) toast('success', okMessage);
    return r;
  } catch (e) {
    toast('error', errorMessage(e));
    return undefined;
  }
}
