// Shared DTO contract. Mirrors src-tauri/src/dto.rs and error.rs. Change both together.

export type ErrorCode =
  | 'docker_unavailable' | 'permission_denied' | 'not_found' | 'conflict'
  | 'invalid_argument' | 'cli_missing' | 'unsupported' | 'cancelled' | 'internal';

export interface AppError { code: ErrorCode; message: string; details: string | null }

export interface DockerStatus {
  connected: boolean;
  endpoint: string;
  endpointSource: 'settings' | 'docker_host' | 'context' | 'default';
  serverVersion: string | null;
  apiVersion: string | null;
  os: string | null;
  arch: string | null;
  error: AppError | null;
}

export type Theme = 'system' | 'light' | 'dark';
export interface Settings { theme: Theme; sidebarWidth: number; selectedView: string; socketPath: string | null }

export type ContainerState = 'created' | 'running' | 'paused' | 'restarting' | 'removing' | 'exited' | 'dead' | 'unknown';
export interface PortMapping { ip: string | null; privatePort: number; publicPort: number | null; protocol: string }
export interface ContainerSummary {
  id: string; name: string; image: string; imageId: string; command: string;
  state: ContainerState; status: string; health: string | null; ports: PortMapping[];
  created: number; composeProject: string | null; composeService: string | null;
}
export type ContainerAction = 'start' | 'stop' | 'restart' | 'pause' | 'unpause' | 'remove';
export interface PortBinding { hostIp: string | null; hostPort: number; containerPort: number; protocol: 'tcp' | 'udp' }
export interface MountSpec { kind: 'bind' | 'volume'; source: string; target: string; readOnly: boolean }
export interface CreateContainerRequest {
  image: string; name: string | null; env: string[]; ports: PortBinding[]; mounts: MountSpec[];
  command: string[] | null; start: boolean;
}

export type ResourceKind = 'container' | 'image' | 'volume' | 'network';

export interface ImageSummary {
  id: string; repoTags: string[]; size: number; created: number; containers: number;
  dangling: boolean; platform: string | null;
}
export interface PullProgress { layer: string | null; status: string; current: number | null; total: number | null }

export interface VolumeSummary {
  name: string; driver: string; mountpoint: string; createdAt: string | null; scope: string;
  anonymous: boolean; usedBy: string[]; size: number | null;
}

export interface NetworkContainer { id: string; name: string; ipv4: string | null }
export interface NetworkSummary {
  id: string; name: string; driver: string; scope: string; internal: boolean; subnets: string[];
  containers: NetworkContainer[]; builtin: boolean; created: string | null;
}
export interface CreateNetworkRequest { name: string; internal: boolean; subnet: string | null }
export type NetworkAction = 'connect' | 'disconnect';

export interface ComposeService { name: string; containerIds: string[]; running: number; total: number }
export interface ComposeProject {
  name: string; workingDir: string | null; configFiles: string[]; dirAccessible: boolean;
  services: ComposeService[]; running: number; total: number;
}
export type ComposeAction = 'start' | 'stop' | 'restart' | 'up' | 'down';

export interface UsageCategory { count: number; active: number; size: number }
export interface DiskUsage { images: UsageCategory; containers: UsageCategory; volumes: UsageCategory; buildCache: UsageCategory }

export type CleanupCategory = 'stopped_containers' | 'dangling_images' | 'unused_networks' | 'anonymous_volumes' | 'build_cache';
export interface CleanupItem { id: string; label: string; size: number | null }
export interface CleanupPreviewGroup { category: CleanupCategory; items: CleanupItem[] }
export interface CleanupPreview { groups: CleanupPreviewGroup[] }
export interface CleanupCategoryResult { category: CleanupCategory; deleted: string[]; spaceReclaimed: number; error: string | null }

export interface BuildRequest { contextDir: string; dockerfile: string | null; tag: string | null; noCache: boolean }

export interface LogOptions { tail: number; timestamps: boolean; follow: boolean }
export interface LogLine { stream: 'stdout' | 'stderr'; text: string }

export type StreamEvent<T> =
  | { type: 'data'; data: T }
  | { type: 'end'; cancelled: boolean }
  | { type: 'error'; error: AppError };

export interface StatsSample {
  cpuPercent: number; memUsage: number; memLimit: number; netRx: number; netTx: number;
  blkRead: number; blkWrite: number; pids: number;
}

export type ExecEvent =
  | { type: 'output'; data: string } // base64 bytes
  | { type: 'exit'; code: number | null }
  | { type: 'error'; error: AppError };

export interface ResourceChanges {
  containers: boolean; images: boolean; volumes: boolean; networks: boolean;
  reconnected: boolean; connected: boolean;
}
