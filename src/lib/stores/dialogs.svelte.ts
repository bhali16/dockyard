import type { Play } from 'lucide-svelte';

/** All lucide icons share one component type. */
export type IconType = typeof Play;

export interface ConfirmOpts {
  title: string;
  message: string;
  confirmLabel: string;
  items?: string[];
  /** User must type this exact text to enable the confirm button. */
  requireText?: string;
}
export const confirmState = $state<{ current: (ConfirmOpts & { resolve: (v: boolean) => void }) | null }>({ current: null });

export function confirmAction(opts: ConfirmOpts): Promise<boolean> {
  confirmState.current?.resolve(false);
  return new Promise((resolve) => { confirmState.current = { ...opts, resolve }; });
}

export interface MenuItem {
  label?: string;
  icon?: IconType;
  onclick?: () => void;
  danger?: boolean;
  disabled?: boolean;
  title?: string;
  separator?: boolean;
}
export const menuState = $state<{ open: boolean; x: number; y: number; items: MenuItem[] }>({ open: false, x: 0, y: 0, items: [] });

export function showMenu(x: number, y: number, items: MenuItem[]) {
  menuState.x = x; menuState.y = y; menuState.items = items; menuState.open = true;
}
export function hideMenu() { menuState.open = false; }

export const inspectState = $state<{ target: { kind: 'container' | 'image' | 'volume' | 'network'; id: string; title: string } | null }>({ target: null });
