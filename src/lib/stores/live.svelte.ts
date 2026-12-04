import { eventsSubscribe } from '../api';
import type { ResourceChanges, StreamEvent } from '../types';
import { app, loadSettings, refreshStatus } from './app.svelte';
import { data } from './data.svelte';

let diskTimer: ReturnType<typeof setTimeout> | undefined;
function scheduleDisk() {
  clearTimeout(diskTimer);
  diskTimer = setTimeout(() => { if (data.loaded.disk) void data.load('disk'); }, 3000);
}

function onEvent(ev: StreamEvent<ResourceChanges>) {
  if (ev.type === 'error') { void refreshStatus(); return; }
  if (ev.type !== 'data') return;
  const c = ev.data;
  if (!c.connected) { void refreshStatus(); return; }
  if (c.reconnected || !app.status?.connected) {
    void refreshAll();
    scheduleDisk();
    return;
  }
  if (c.containers) { void data.load('containers'); if (data.loaded.compose) void data.load('compose'); }
  if (c.images) void data.load('images');
  if (c.volumes) void data.load('volumes');
  if (c.networks) void data.load('networks');
  if (c.containers || c.images || c.volumes) scheduleDisk();
}

let started = false;
/** Loads settings and status, then subscribes to daemon events once for the app lifetime. */
export async function startLive() {
  if (started) return;
  started = true;
  await loadSettings();
  await refreshStatus();
  if (app.status?.connected) { void data.load('containers'); void data.load('disk'); }
  try { await eventsSubscribe(onEvent); } catch { /* status banner will show problems */ }
}

export async function refreshAll() {
  await refreshStatus();
  if (app.status?.connected) {
    data.reloadLoaded();
    data.ensure('containers', 'disk');
  }
}
