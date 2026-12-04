// Typed wrappers over Tauri commands. The ONLY place the UI calls invoke().
// Rejections carry an AppError object.
import { invoke, Channel } from '@tauri-apps/api/core';
import type * as T from '../types';

type Handler<E> = (event: E) => void;
function channel<E>(handler: Handler<E>): Channel<E> {
  const ch = new Channel<E>();
  ch.onmessage = handler;
  return ch;
}

export function isAppError(e: unknown): e is T.AppError {
  return typeof e === 'object' && e !== null && 'code' in e && 'message' in e;
}
export function errorMessage(e: unknown): string {
  if (isAppError(e)) return e.message;
  return e instanceof Error ? e.message : String(e);
}

// status & settings
export const dockerStatus = () => invoke<T.DockerStatus>('docker_status');
export const dockerReconnect = () => invoke<T.DockerStatus>('docker_reconnect');
export const getSettings = () => invoke<T.Settings>('get_settings');
export const setSettings = (settings: T.Settings) => invoke<T.Settings>('set_settings', { settings });
export const eventsSubscribe = (h: Handler<T.StreamEvent<T.ResourceChanges>>) =>
  invoke<string>('events_subscribe', { onEvent: channel(h) });

// containers
export const listContainers = () => invoke<T.ContainerSummary[]>('list_containers');
export const inspectResource = (kind: T.ResourceKind, id: string, revealEnv = false) =>
  invoke<unknown>('inspect_resource', { kind, id, revealEnv });
export const containerAction = (id: string, action: T.ContainerAction) =>
  invoke<void>('container_action', { id, action });
export const createContainer = (request: T.CreateContainerRequest) =>
  invoke<string>('create_container', { request });
export const openContainerPort = (id: string, publicPort: number) =>
  invoke<void>('open_container_port', { id, publicPort });

// images
export const listImages = () => invoke<T.ImageSummary[]>('list_images');
export const pullImage = (reference: string, h: Handler<T.StreamEvent<T.PullProgress>>) =>
  invoke<string>('pull_image', { reference, onEvent: channel(h) });
export const tagImage = (source: string, repo: string, tag: string) =>
  invoke<void>('tag_image', { source, repo, tag });
export const removeImage = (id: string) => invoke<string[]>('remove_image', { id });

// volumes
export const listVolumes = () => invoke<T.VolumeSummary[]>('list_volumes');
export const createVolume = (name: string) => invoke<void>('create_volume', { name });
export const removeVolume = (name: string) => invoke<void>('remove_volume', { name });

// networks
export const listNetworks = () => invoke<T.NetworkSummary[]>('list_networks');
export const createNetwork = (request: T.CreateNetworkRequest) => invoke<string>('create_network', { request });
export const removeNetwork = (id: string) => invoke<void>('remove_network', { id });
export const networkAction = (network: string, container: string, action: T.NetworkAction) =>
  invoke<void>('network_action', { network, container, action });

// compose
export const listComposeProjects = () => invoke<T.ComposeProject[]>('list_compose_projects');
export const composeAction = (project: string, action: T.ComposeAction, h: Handler<T.StreamEvent<string>>) =>
  invoke<string>('compose_action', { project, action, onEvent: channel(h) });
export const openComposeDir = (project: string) => invoke<void>('open_compose_dir', { project });

// disk & cleanup
export const diskUsage = () => invoke<T.DiskUsage>('disk_usage');
export const cleanupPreview = () => invoke<T.CleanupPreview>('cleanup_preview');
export const cleanupExecute = (categories: T.CleanupCategory[]) =>
  invoke<T.CleanupCategoryResult[]>('cleanup_execute', { categories });

// builds (output lines streamed as strings)
export const buildStart = (request: T.BuildRequest, h: Handler<T.StreamEvent<string>>) =>
  invoke<string>('build_start', { request, onEvent: channel(h) });
export const buildCancel = (id: string) => invoke<void>('build_cancel', { id });

// streams
export const logsSubscribe = (id: string, options: T.LogOptions, h: Handler<T.StreamEvent<T.LogLine[]>>) =>
  invoke<string>('logs_subscribe', { id, options, onEvent: channel(h) });
export const statsSubscribe = (id: string, h: Handler<T.StreamEvent<T.StatsSample>>) =>
  invoke<string>('stats_subscribe', { id, onEvent: channel(h) });
export const execStart = (containerId: string, cols: number, rows: number, h: Handler<T.ExecEvent>) =>
  invoke<string>('exec_start', { containerId, cols, rows, onEvent: channel(h) });
export const execWrite = (sessionId: string, data: string) => invoke<void>('exec_write', { sessionId, data });
export const execResize = (sessionId: string, cols: number, rows: number) =>
  invoke<void>('exec_resize', { sessionId, cols, rows });
/** Cancels any stream, exec session or long-running operation. Idempotent. */
export const streamCancel = (id: string) => invoke<void>('stream_cancel', { id });
