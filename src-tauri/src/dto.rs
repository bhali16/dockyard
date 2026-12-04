//! Shared DTO contract between Rust and the Svelte UI.
//! Mirrors `src/lib/types/index.ts`. Change both together.
//! All structs serialize camelCase; enums serialize snake_case.

use serde::{Deserialize, Serialize};

// ---------- status / settings ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerStatus {
    pub connected: bool,
    /// e.g. "unix:///var/run/docker.sock"
    pub endpoint: String,
    /// How the endpoint was chosen: "settings" | "docker_host" | "context" | "default"
    pub endpoint_source: String,
    pub server_version: Option<String>,
    pub api_version: Option<String>,
    pub os: Option<String>,
    pub arch: Option<String>,
    pub error: Option<crate::error::AppError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub sidebar_width: u32,
    pub selected_view: String,
    /// Optional explicit unix socket path; None = auto-resolve like the CLI.
    pub socket_path: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            sidebar_width: 200,
            selected_view: "containers".into(),
            socket_path: None,
        }
    }
}

// ---------- containers ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainerState {
    Created,
    Running,
    Paused,
    Restarting,
    Removing,
    Exited,
    Dead,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortMapping {
    pub ip: Option<String>,
    pub private_port: u16,
    pub public_port: Option<u16>,
    /// "tcp" | "udp" | "sctp"
    pub protocol: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerSummary {
    pub id: String,
    /// Without leading slash.
    pub name: String,
    pub image: String,
    pub image_id: String,
    pub command: String,
    pub state: ContainerState,
    /// Human status from daemon, e.g. "Up 3 minutes (healthy)".
    pub status: String,
    /// "healthy" | "unhealthy" | "starting" | None
    pub health: Option<String>,
    pub ports: Vec<PortMapping>,
    /// Unix seconds.
    pub created: i64,
    pub compose_project: Option<String>,
    pub compose_service: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainerAction {
    Start,
    Stop,
    Restart,
    Pause,
    Unpause,
    /// Never forced. Fails with `conflict` if running.
    Remove,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortBinding {
    pub host_ip: Option<String>,
    pub host_port: u16,
    pub container_port: u16,
    /// "tcp" | "udp"
    pub protocol: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MountKind {
    Bind,
    Volume,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MountSpec {
    pub kind: MountKind,
    /// Host path (bind) or volume name (volume).
    pub source: String,
    pub target: String,
    pub read_only: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateContainerRequest {
    pub image: String,
    pub name: Option<String>,
    /// "KEY=VALUE"
    pub env: Vec<String>,
    pub ports: Vec<PortBinding>,
    pub mounts: Vec<MountSpec>,
    /// argv, not a shell string. None = image default.
    pub command: Option<Vec<String>>,
    /// Start after creating.
    pub start: bool,
}

// ---------- inspect ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    Container,
    Image,
    Volume,
    Network,
}

// ---------- images ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSummary {
    pub id: String,
    /// Empty for dangling images.
    pub repo_tags: Vec<String>,
    pub size: i64,
    pub created: i64,
    /// Number of containers using the image (-1 if unknown).
    pub containers: i64,
    pub dangling: bool,
    /// "linux/arm64" if known.
    pub platform: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullProgress {
    pub layer: Option<String>,
    pub status: String,
    pub current: Option<i64>,
    pub total: Option<i64>,
}

// ---------- volumes ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeSummary {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
    pub created_at: Option<String>,
    pub scope: String,
    /// True when name looks like an anonymous volume (64 hex chars, no compose label).
    pub anonymous: bool,
    /// Names of containers mounting this volume.
    pub used_by: Vec<String>,
    /// Bytes from system df; None if unavailable.
    pub size: Option<i64>,
}

// ---------- networks ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkContainer {
    pub id: String,
    pub name: String,
    pub ipv4: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSummary {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub scope: String,
    pub internal: bool,
    pub subnets: Vec<String>,
    pub containers: Vec<NetworkContainer>,
    /// bridge/host/none — cannot be removed.
    pub builtin: bool,
    pub created: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateNetworkRequest {
    pub name: String,
    pub internal: bool,
    /// CIDR, optional.
    pub subnet: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkAction {
    Connect,
    Disconnect,
}

// ---------- compose ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeService {
    pub name: String,
    pub container_ids: Vec<String>,
    pub running: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeProject {
    pub name: String,
    pub working_dir: Option<String>,
    pub config_files: Vec<String>,
    /// working_dir exists and is readable by this user.
    pub dir_accessible: bool,
    pub services: Vec<ComposeService>,
    pub running: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComposeAction {
    Start,
    Stop,
    Restart,
    /// Uses the project's config files from labels.
    Up,
    Down,
}

// ---------- disk usage / cleanup ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageCategory {
    pub count: u64,
    pub active: u64,
    /// Total bytes as reported by daemon (images: unique layers size).
    pub size: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsage {
    pub images: UsageCategory,
    pub containers: UsageCategory,
    pub volumes: UsageCategory,
    pub build_cache: UsageCategory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanupCategory {
    StoppedContainers,
    DanglingImages,
    UnusedNetworks,
    /// Anonymous volumes only. Named volumes are never pruned.
    AnonymousVolumes,
    BuildCache,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItem {
    pub id: String,
    pub label: String,
    /// Bytes if known for this single item (not summed across shared layers).
    pub size: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupPreviewGroup {
    pub category: CleanupCategory,
    pub items: Vec<CleanupItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupPreview {
    pub groups: Vec<CleanupPreviewGroup>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupCategoryResult {
    pub category: CleanupCategory,
    pub deleted: Vec<String>,
    /// As returned by the daemon prune call.
    pub space_reclaimed: i64,
    pub error: Option<String>,
}

// ---------- builds ----------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRequest {
    /// Absolute directory chosen by the user via the native dialog.
    pub context_dir: String,
    /// Path to Dockerfile (absolute, or relative to context). None = default.
    pub dockerfile: Option<String>,
    pub tag: Option<String>,
    pub no_cache: bool,
}

// ---------- streams ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogOptions {
    /// 0 = all history (backend caps to 10_000).
    pub tail: u32,
    pub timestamps: bool,
    pub follow: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogStreamKind {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub stream: LogStreamKind,
    /// One line without trailing newline; ANSI preserved.
    pub text: String,
}

/// Generic event sent over every streaming channel.
/// `T` is the payload type: Vec<LogLine>, StatsSample, PullProgress, String (build line), ...
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent<T: Serialize> {
    Data {
        data: T,
    },
    /// Stream finished normally (or was cancelled).
    End {
        cancelled: bool,
    },
    Error {
        error: crate::error::AppError,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsSample {
    pub cpu_percent: f64,
    pub mem_usage: u64,
    pub mem_limit: u64,
    pub net_rx: u64,
    pub net_tx: u64,
    pub blk_read: u64,
    pub blk_write: u64,
    pub pids: u64,
}

/// Exec terminal events.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExecEvent {
    /// Base64-encoded raw bytes (ANSI preserved).
    Output {
        data: String,
    },
    Exit {
        code: Option<i64>,
    },
    Error {
        error: crate::error::AppError,
    },
}

/// Coalesced daemon events (sent at most every 250 ms).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceChanges {
    pub containers: bool,
    pub images: bool,
    pub volumes: bool,
    pub networks: bool,
    /// True after (re)connect: refresh everything and status.
    pub reconnected: bool,
    pub connected: bool,
}
