import * as api from '../api';
import { errorMessage, isAppError } from '../api';
import type { ComposeProject, ContainerSummary, DiskUsage, ImageSummary, NetworkSummary, VolumeSummary } from '../types';
import { app, refreshStatus } from './app.svelte';

export type Kind = 'containers' | 'images' | 'volumes' | 'networks' | 'compose' | 'disk';

class Data {
  containers = $state.raw<ContainerSummary[]>([]);
  images = $state.raw<ImageSummary[]>([]);
  volumes = $state.raw<VolumeSummary[]>([]);
  networks = $state.raw<NetworkSummary[]>([]);
  compose = $state.raw<ComposeProject[]>([]);
  disk = $state.raw<DiskUsage | null>(null);
  loaded = $state<Record<Kind, boolean>>({ containers: false, images: false, volumes: false, networks: false, compose: false, disk: false });
  errors = $state<Partial<Record<Kind, string>>>({});
  private inflight: Partial<Record<Kind, number>> = {};

  async load(kind: Kind) {
    const ticket = (this.inflight[kind] = (this.inflight[kind] ?? 0) + 1);
    try {
      switch (kind) {
        case 'containers': { const v = await api.listContainers(); if (ticket === this.inflight[kind]) this.containers = v; break; }
        case 'images': { const v = await api.listImages(); if (ticket === this.inflight[kind]) this.images = v; break; }
        case 'volumes': { const v = await api.listVolumes(); if (ticket === this.inflight[kind]) this.volumes = v; break; }
        case 'networks': { const v = await api.listNetworks(); if (ticket === this.inflight[kind]) this.networks = v; break; }
        case 'compose': { const v = await api.listComposeProjects(); if (ticket === this.inflight[kind]) this.compose = v; break; }
        case 'disk': { const v = await api.diskUsage(); if (ticket === this.inflight[kind]) this.disk = v; break; }
      }
      delete this.errors[kind];
    } catch (e) {
      this.errors[kind] = errorMessage(e);
      if (isAppError(e) && (e.code === 'docker_unavailable' || e.code === 'permission_denied') && app.status?.connected) void refreshStatus();
    } finally {
      this.loaded[kind] = true;
    }
  }

  /** Loads each kind that has not been loaded yet. */
  ensure(...kinds: Kind[]) {
    for (const k of kinds) if (!this.loaded[k]) void this.load(k);
  }

  /** Reloads every kind that has been loaded before. */
  reloadLoaded() {
    for (const k of Object.keys(this.loaded) as Kind[]) if (this.loaded[k]) void this.load(k);
  }
}
export const data = new Data();
