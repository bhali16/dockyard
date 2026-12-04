//! Restricted CLI runner: `docker compose ...` and `docker buildx build` / `docker build`,
//! plus `xdg-open`. Explicit argv only (never a shell); DOCKER_HOST always points at the
//! endpoint the app itself uses.

use crate::error::{AppError, AppResult, ErrorCode};
use std::ffi::OsString;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub const MAX_LINE: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOutcome {
    pub cancelled: bool,
    pub code: Option<i32>,
    /// The docker CLI reported that the plugin (`compose`/`buildx`) is not installed.
    pub missing_plugin: bool,
    /// Last few output lines (for error details).
    pub tail: Vec<String>,
}

pub fn is_missing_plugin(lines: &[String]) -> bool {
    lines
        .iter()
        .any(|l| l.contains("is not a docker command") || l.contains("unknown docker command"))
}

async fn pump<R: AsyncRead + Unpin>(r: R, tx: mpsc::Sender<String>) {
    let mut r = BufReader::new(r);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        // Bounded read: lines longer than MAX_LINE are split.
        let mut limited = tokio::io::AsyncReadExt::take(&mut r, MAX_LINE as u64);
        match limited.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        while matches!(buf.last(), Some(b'\n' | b'\r')) {
            buf.pop();
        }
        if tx
            .send(String::from_utf8_lossy(&buf).into_owned())
            .await
            .is_err()
        {
            break;
        }
    }
}

/// Runs `docker <args>` with DOCKER_HOST=`endpoint`, forwarding stdout+stderr lines to `on_line`.
/// On cancel the child is killed and reaped.
pub async fn run_docker(
    endpoint: &str,
    args: &[OsString],
    token: &CancellationToken,
    on_line: impl Fn(String),
) -> AppResult<CliOutcome> {
    let mut cmd = Command::new("docker");
    cmd.args(args)
        .env("DOCKER_HOST", endpoint)
        .env_remove("DOCKER_CONTEXT")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::new(
                ErrorCode::CliMissing,
                "The `docker` command-line tool was not found in PATH",
            )
            .with_details(
                "Install the Docker CLI (docker, docker-compose, docker-buildx packages).",
            )
        } else {
            AppError::internal(format!("Failed to start docker: {e}"))
        }
    })?;
    let (tx, mut rx) = mpsc::channel::<String>(256);
    let mut readers = Vec::new();
    if let Some(o) = child.stdout.take() {
        readers.push(tokio::spawn(pump(o, tx.clone())));
    }
    if let Some(e) = child.stderr.take() {
        readers.push(tokio::spawn(pump(e, tx.clone())));
    }
    drop(tx);

    let mut tail: Vec<String> = Vec::new();
    let mut cancelled = false;
    loop {
        tokio::select! {
            _ = token.cancelled() => { cancelled = true; break; }
            line = rx.recv() => match line {
                Some(l) => {
                    if tail.len() == 20 { tail.remove(0); }
                    tail.push(l.clone());
                    on_line(l);
                }
                None => break,
            },
        }
    }
    let code = if cancelled {
        let _ = child.kill().await;
        let _ = child.wait().await;
        None
    } else {
        tokio::select! {
            _ = token.cancelled() => {
                cancelled = true;
                let _ = child.kill().await;
                let _ = child.wait().await;
                None
            }
            st = child.wait() => st.ok().and_then(|s| s.code()),
        }
    };
    for r in readers {
        r.abort();
    }
    Ok(CliOutcome {
        cancelled,
        code,
        missing_plugin: !cancelled && code != Some(0) && is_missing_plugin(&tail),
        tail,
    })
}

/// Opens a URL or directory with `xdg-open`. Callers must pass server-resolved values only.
pub async fn xdg_open(target: &str) -> AppResult<()> {
    let mut child = Command::new("xdg-open")
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::new(ErrorCode::CliMissing, "`xdg-open` was not found in PATH")
            } else {
                AppError::internal(format!("Failed to start xdg-open: {e}"))
            }
        })?;
    // Reap the child in the background.
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(())
}

pub fn compose_args(project: &str, extra: &[&str]) -> Vec<OsString> {
    let mut a: Vec<OsString> = vec!["compose".into(), "-p".into(), project.into()];
    a.extend(extra.iter().map(OsString::from));
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_missing_plugin() {
        assert!(is_missing_plugin(&[
            "docker: 'buildx' is not a docker command.".into()
        ]));
        assert!(!is_missing_plugin(&["failed to solve".into()]));
    }

    #[tokio::test]
    async fn runs_or_reports_missing_cli() {
        // Use the runner against a harmless binary via PATH-less absolute check: `docker` may be
        // absent in CI, so only assert on error shape.
        let token = CancellationToken::new();
        let r = run_docker(
            "unix:///nonexistent.sock",
            &["--version".into()],
            &token,
            |_| {},
        )
        .await;
        match r {
            Ok(o) => assert_eq!(o.code, Some(0)),
            Err(e) => assert_eq!(e.code, ErrorCode::CliMissing),
        }
    }
}
