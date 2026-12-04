import { dockerReconnect, dockerStatus, getSettings, setSettings } from '../api';
import type { DockerStatus, Settings, Theme } from '../types';

export const app = $state({
  status: null as DockerStatus | null,
  settings: { theme: 'system', sidebarWidth: 200, selectedView: 'containers:all', socketPath: null } as Settings,
  view: 'containers:all',
  search: '',
  resolved: 'dark' as 'light' | 'dark',
  showSettings: false,
});

const mq = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null;

export function applyTheme(theme: Theme = app.settings.theme) {
  const root = document.documentElement;
  if (theme === 'system') root.removeAttribute('data-theme');
  else root.setAttribute('data-theme', theme);
  app.resolved = theme === 'system' ? (mq?.matches ? 'dark' : 'light') : theme;
}
mq?.addEventListener('change', () => applyTheme());

export async function saveSettings(patch: Partial<Settings>) {
  app.settings = await setSettings({ ...app.settings, ...patch });
  applyTheme();
}

export function setView(view: string) {
  app.view = view;
  app.search = '';
  void saveSettings({ selectedView: view }).catch(() => {});
}

export async function loadSettings() {
  try {
    app.settings = await getSettings();
    app.view = app.settings.selectedView || 'containers:all';
  } catch { /* defaults */ }
  applyTheme();
}

export async function refreshStatus(): Promise<DockerStatus | null> {
  try { app.status = await dockerStatus(); } catch { /* keep previous */ }
  return app.status;
}

export async function reconnect(): Promise<DockerStatus | null> {
  try { app.status = await dockerReconnect(); } catch { /* keep previous */ }
  return app.status;
}

export const connState = () => {
  const s = app.status;
  if (!s) return 'loading' as const;
  if (s.connected) return 'connected' as const;
  return s.error?.code === 'permission_denied' ? ('permission_denied' as const) : ('disconnected' as const);
};
