//! Docker endpoint resolution and connection (plan section 7).
//! Order: settings -> DOCKER_HOST -> docker CLI context -> /var/run/docker.sock -> $XDG_RUNTIME_DIR/docker.sock

use crate::dto::DockerStatus;
use crate::error::{AppError, ErrorCode};
use bollard::{API_DEFAULT_VERSION, Docker};
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// Unix socket path.
    pub path: String,
    pub source: &'static str,
}

#[derive(Debug, Default, Clone)]
pub struct Candidates {
    pub settings_socket: Option<String>,
    pub docker_host: Option<String>,
    /// Host of the current docker CLI context (non-default), if any.
    pub context_host: Option<String>,
    pub xdg_runtime_dir: Option<String>,
}

pub const DEFAULT_SOCKET: &str = "/var/run/docker.sock";

/// `unix:///path` -> `/path`. Everything else is unsupported in the MVP.
pub fn parse_unix_host(host: &str) -> Result<String, AppError> {
    match host.strip_prefix("unix://") {
        Some(p) if p.starts_with('/') => Ok(p.to_string()),
        _ => Err(AppError::new(
            ErrorCode::Unsupported,
            format!("Unsupported Docker endpoint: {host}"),
        )
        .with_details(
            "Dockyard only supports local unix:// sockets. Remote transports (tcp://, ssh://) \
             are not supported. Switch the docker context or unset DOCKER_HOST, or set a socket \
             path in Settings.",
        )),
    }
}

/// Pure resolution; `exists` reports whether a socket path exists.
pub fn resolve(
    c: &Candidates,
    exists: impl Fn(&str) -> bool,
) -> Result<Resolved, (String, AppError)> {
    if let Some(p) = c.settings_socket.as_deref().filter(|p| !p.is_empty()) {
        return Ok(Resolved {
            path: p.to_string(),
            source: "settings",
        });
    }
    if let Some(h) = c.docker_host.as_deref().filter(|h| !h.is_empty()) {
        return parse_unix_host(h)
            .map(|path| Resolved {
                path,
                source: "docker_host",
            })
            .map_err(|e| (h.to_string(), e));
    }
    if let Some(h) = c.context_host.as_deref().filter(|h| !h.is_empty()) {
        return parse_unix_host(h)
            .map(|path| Resolved {
                path,
                source: "context",
            })
            .map_err(|e| (h.to_string(), e));
    }
    if exists(DEFAULT_SOCKET) {
        return Ok(Resolved {
            path: DEFAULT_SOCKET.into(),
            source: "default",
        });
    }
    if let Some(dir) = c.xdg_runtime_dir.as_deref().filter(|d| d.starts_with('/')) {
        let p = format!("{}/docker.sock", dir.trim_end_matches('/'));
        if exists(&p) {
            return Ok(Resolved {
                path: p,
                source: "default",
            });
        }
    }
    Err((
        format!("unix://{DEFAULT_SOCKET}"),
        AppError::new(
            ErrorCode::DockerUnavailable,
            "No Docker socket found. Is the Docker daemon running?",
        )
        .with_details(format!(
            "Looked for {DEFAULT_SOCKET} and $XDG_RUNTIME_DIR/docker.sock. \
             Start Docker (e.g. `systemctl start docker`) or set a socket path in Settings."
        )),
    ))
}

/// Name of the current docker CLI context, if not `default`.
fn current_context_name() -> Option<String> {
    if let Ok(n) = std::env::var("DOCKER_CONTEXT")
        && !n.is_empty()
    {
        return (n != "default").then_some(n);
    }
    let dir = std::env::var("DOCKER_CONFIG")
        .ok()
        .filter(|d| !d.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".docker")))?;
    let raw = std::fs::read(dir.join("config.json")).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    let n = v.get("currentContext")?.as_str()?.to_string();
    (!n.is_empty() && n != "default").then_some(n)
}

async fn context_host() -> Result<Option<String>, AppError> {
    let Some(name) = current_context_name() else {
        return Ok(None);
    };
    let out = Command::new("docker")
        .args([
            "context",
            "inspect",
            "--format",
            "{{.Endpoints.docker.Host}}",
        ])
        .arg(&name)
        .kill_on_drop(true)
        .output();
    match tokio::time::timeout(Duration::from_secs(5), out).await {
        // No docker CLI: nothing to mismatch with.
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(Ok(o)) if o.status.success() => {
            Ok(Some(String::from_utf8_lossy(&o.stdout).trim().to_string()))
        }
        _ => Err(AppError::new(
            ErrorCode::Internal,
            format!("Cannot resolve the docker CLI context {name:?}"),
        )
        .with_details(
            "`docker context inspect` failed; fix the context or set a socket path in Settings.",
        )),
    }
}

async fn gather(settings_socket: Option<String>) -> Result<Candidates, (String, AppError)> {
    let docker_host = std::env::var("DOCKER_HOST").ok();
    let mut c = Candidates {
        settings_socket,
        docker_host,
        context_host: None,
        xdg_runtime_dir: std::env::var("XDG_RUNTIME_DIR").ok(),
    };
    let explicit = c.settings_socket.as_deref().is_some_and(|s| !s.is_empty())
        || c.docker_host.as_deref().is_some_and(|s| !s.is_empty());
    if !explicit {
        c.context_host = context_host().await.map_err(|e| (String::new(), e))?;
    }
    Ok(c)
}

fn disconnected(endpoint: String, source: &str, error: AppError) -> DockerStatus {
    DockerStatus {
        connected: false,
        endpoint,
        endpoint_source: source.to_string(),
        server_version: None,
        api_version: None,
        os: None,
        arch: None,
        error: Some(error),
    }
}

/// Resolve the endpoint and connect. Always returns a status; the client only on success.
pub async fn establish(settings_socket: Option<String>) -> (Option<Docker>, DockerStatus) {
    let cands = match gather(settings_socket).await {
        Ok(c) => c,
        Err((ep, e)) => return (None, disconnected(ep, "context", e)),
    };
    let resolved = match resolve(&cands, |p| std::path::Path::new(p).exists()) {
        Ok(r) => r,
        Err((ep, e)) => {
            let source = if cands.docker_host.is_some() {
                "docker_host"
            } else if cands.context_host.is_some() {
                "context"
            } else {
                "default"
            };
            return (None, disconnected(ep, source, e));
        }
    };
    let endpoint = format!("unix://{}", resolved.path);
    match connect(&resolved.path).await {
        Ok((docker, version)) => {
            let status = DockerStatus {
                connected: true,
                endpoint,
                endpoint_source: resolved.source.to_string(),
                server_version: version.version,
                api_version: version.api_version,
                os: version.os,
                arch: version.arch,
                error: None,
            };
            (Some(docker), status)
        }
        Err(e) => (None, disconnected(endpoint, resolved.source, e)),
    }
}

async fn connect(path: &str) -> Result<(Docker, bollard::models::SystemVersion), AppError> {
    let docker = Docker::connect_with_unix(path, 120, API_DEFAULT_VERSION)?;
    let probe = async {
        let docker = docker.negotiate_version().await?;
        let version = docker.version().await?;
        Ok::<_, bollard::errors::Error>((docker, version))
    };
    match tokio::time::timeout(Duration::from_secs(5), probe).await {
        Ok(r) => Ok(r?),
        Err(_) => Err(AppError::new(
            ErrorCode::DockerUnavailable,
            "The Docker daemon did not respond in time",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cands() -> Candidates {
        Candidates::default()
    }

    #[test]
    fn precedence() {
        let all = Candidates {
            settings_socket: Some("/s.sock".into()),
            docker_host: Some("unix:///h.sock".into()),
            context_host: Some("unix:///c.sock".into()),
            xdg_runtime_dir: Some("/run/user/1000".into()),
        };
        let r = resolve(&all, |_| true).unwrap();
        assert_eq!((r.path.as_str(), r.source), ("/s.sock", "settings"));

        let c = Candidates {
            settings_socket: None,
            ..all.clone()
        };
        let r = resolve(&c, |_| true).unwrap();
        assert_eq!((r.path.as_str(), r.source), ("/h.sock", "docker_host"));

        let c = Candidates {
            docker_host: None,
            ..c
        };
        let r = resolve(&c, |_| true).unwrap();
        assert_eq!((r.path.as_str(), r.source), ("/c.sock", "context"));
    }

    #[test]
    fn default_locations() {
        let r = resolve(&cands(), |p| p == DEFAULT_SOCKET).unwrap();
        assert_eq!(r.path, DEFAULT_SOCKET);
        let c = Candidates {
            xdg_runtime_dir: Some("/run/user/1000".into()),
            ..cands()
        };
        let r = resolve(&c, |p| p == "/run/user/1000/docker.sock").unwrap();
        assert_eq!(r.path, "/run/user/1000/docker.sock");
        let (_, e) = resolve(&c, |_| false).unwrap_err();
        assert_eq!(e.code, ErrorCode::DockerUnavailable);
    }

    #[test]
    fn rejects_remote_hosts() {
        for h in [
            "tcp://1.2.3.4:2375",
            "ssh://u@h",
            "npipe:////./pipe/docker",
            "/x",
        ] {
            let c = Candidates {
                docker_host: Some(h.into()),
                ..cands()
            };
            let (ep, e) = resolve(&c, |_| true).unwrap_err();
            assert_eq!(e.code, ErrorCode::Unsupported);
            assert_eq!(ep, h);
        }
    }
}
