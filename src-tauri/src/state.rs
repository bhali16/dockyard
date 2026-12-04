//! Shared application state: Docker client, settings, and the stream/session registry.

use crate::docker::connect;
use crate::dto::{DockerStatus, Settings};
use crate::error::{AppError, AppResult, ErrorCode};
use bollard::Docker;
use std::collections::HashMap;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::{RwLock, mpsc};
use tokio_util::sync::CancellationToken;

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Entry {
    token: CancellationToken,
    stdin: Option<mpsc::Sender<Vec<u8>>>,
    exec_id: Option<String>,
}

/// Registry of cancellable streams, exec sessions and long-running operations.
#[derive(Default)]
pub struct Registry {
    map: Mutex<HashMap<String, Entry>>,
    counter: AtomicU64,
}

impl Registry {
    fn insert(
        &self,
        prefix: &str,
        stdin: Option<mpsc::Sender<Vec<u8>>>,
    ) -> (String, CancellationToken) {
        let id = format!(
            "{prefix}-{}",
            self.counter.fetch_add(1, Ordering::Relaxed) + 1
        );
        let token = CancellationToken::new();
        lock(&self.map).insert(
            id.clone(),
            Entry {
                token: token.clone(),
                stdin,
                exec_id: None,
            },
        );
        (id, token)
    }

    pub fn register(&self, prefix: &str) -> (String, CancellationToken) {
        self.insert(prefix, None)
    }

    /// Registers an exec session; returns the stdin receiver for the session task.
    pub fn register_exec(&self) -> (String, CancellationToken, mpsc::Receiver<Vec<u8>>) {
        let (tx, rx) = mpsc::channel(256);
        let (id, token) = self.insert("exec", Some(tx));
        (id, token, rx)
    }

    pub fn set_exec_id(&self, id: &str, exec_id: String) {
        if let Some(e) = lock(&self.map).get_mut(id) {
            e.exec_id = Some(exec_id);
        }
    }

    pub fn exec_stdin(&self, id: &str) -> Option<mpsc::Sender<Vec<u8>>> {
        lock(&self.map).get(id).and_then(|e| e.stdin.clone())
    }

    pub fn exec_id(&self, id: &str) -> Option<String> {
        lock(&self.map).get(id).and_then(|e| e.exec_id.clone())
    }

    /// Cancels and forgets the entry. Unknown ids are fine.
    pub fn cancel(&self, id: &str) {
        if let Some(e) = lock(&self.map).remove(id) {
            e.token.cancel();
        }
    }

    pub fn remove(&self, id: &str) {
        lock(&self.map).remove(id);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        lock(&self.map).len()
    }
}

pub struct Inner {
    conn: RwLock<Option<Docker>>,
    status: RwLock<Option<DockerStatus>>,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    pub registry: Registry,
    /// Id of the single active events stream.
    pub events_stream: Mutex<Option<String>>,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl Deref for AppState {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl AppState {
    pub fn new(settings_path: PathBuf, settings: Settings) -> Self {
        Self(Arc::new(Inner {
            conn: RwLock::new(None),
            status: RwLock::new(None),
            settings: Mutex::new(settings),
            settings_path,
            registry: Registry::default(),
            events_stream: Mutex::new(None),
        }))
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn settings_path(&self) -> &PathBuf {
        &self.settings_path
    }

    pub fn replace_settings(&self, s: Settings) {
        *lock(&self.settings) = s;
    }

    /// (Re)resolves the endpoint and connects. Always returns the resulting status.
    pub async fn connect(&self) -> DockerStatus {
        let (docker, status) = connect::establish(self.settings().socket_path).await;
        match &status.error {
            None => tracing::info!(
                endpoint = %status.endpoint,
                source = %status.endpoint_source,
                version = status.server_version.as_deref().unwrap_or("?"),
                api = status.api_version.as_deref().unwrap_or("?"),
                "connected to docker"
            ),
            Some(e) => {
                tracing::warn!(endpoint = %status.endpoint, code = ?e.code, "docker connection failed: {}", e.message)
            }
        }
        *self.conn.write().await = docker;
        *self.status.write().await = Some(status.clone());
        status
    }

    /// Shared Docker client; connects lazily if not connected yet.
    pub async fn client(&self) -> AppResult<Docker> {
        if let Some(d) = self.conn.read().await.clone() {
            return Ok(d);
        }
        let status = self.connect().await;
        match self.conn.read().await.clone() {
            Some(d) => Ok(d),
            None => Err(status.error.unwrap_or_else(|| {
                AppError::new(ErrorCode::DockerUnavailable, "Docker is not connected")
            })),
        }
    }

    /// Endpoint (`unix:///...`) used by the app; handed to CLI subprocesses as DOCKER_HOST.
    pub async fn endpoint(&self) -> AppResult<String> {
        self.client().await?;
        match self.status.read().await.as_ref() {
            Some(s) if s.connected => Ok(s.endpoint.clone()),
            _ => Err(AppError::new(
                ErrorCode::DockerUnavailable,
                "Docker is not connected",
            )),
        }
    }

    /// Negotiated Docker API minor version (1.x), if known.
    pub async fn api_minor(&self) -> Option<u32> {
        let s = self.status.read().await;
        let v = s.as_ref()?.api_version.as_deref()?;
        parse_api_minor(v)
    }
}

pub fn parse_api_minor(v: &str) -> Option<u32> {
    let (major, minor) = v.split_once('.')?;
    (major == "1").then(|| minor.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_lifecycle() {
        let r = Registry::default();
        let (id, tok) = r.register("s");
        assert_eq!(r.len(), 1);
        r.cancel(&id);
        assert!(tok.is_cancelled());
        assert_eq!(r.len(), 0);
        r.cancel(&id); // idempotent
        r.cancel("nope");
    }

    #[test]
    fn exec_entries() {
        let r = Registry::default();
        let (id, _tok, _rx) = r.register_exec();
        assert!(r.exec_stdin(&id).is_some());
        assert!(r.exec_id(&id).is_none());
        r.set_exec_id(&id, "abc".into());
        assert_eq!(r.exec_id(&id).as_deref(), Some("abc"));
    }

    #[test]
    fn api_versions() {
        assert_eq!(parse_api_minor("1.56"), Some(56));
        assert_eq!(parse_api_minor("2.0"), None);
        assert_eq!(parse_api_minor("x"), None);
    }
}
