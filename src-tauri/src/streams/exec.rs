//! Interactive TTY exec sessions. Cancelling closes the attachment only; the container
//! keeps running.

use crate::dto::ExecEvent;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bollard::Docker;
use bollard::exec::{CreateExecOptions, ResizeExecOptions, StartExecOptions, StartExecResults};
use futures_util::StreamExt;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub const SHELL_SCRIPT: &str =
    "if command -v bash >/dev/null 2>&1; then exec bash; else exec sh; fi";

pub fn is_missing_shell(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("no such file or directory")
        || m.contains("executable file not found")
        || m.contains("not found in $path")
}

fn no_shell_error(details: Option<String>) -> AppError {
    let e = AppError::new(
        ErrorCode::Unsupported,
        "This container has no /bin/sh, so a terminal cannot be opened (shell-less image).",
    );
    match details {
        Some(d) => e.with_details(d),
        None => e,
    }
}

pub struct ExecSession {
    pub docker: Docker,
    pub state: AppState,
    pub id: String,
    pub container: String,
    /// (cols, rows)
    pub size: (u16, u16),
    pub token: CancellationToken,
    pub ch: Channel<ExecEvent>,
}

pub async fn run(s: ExecSession, stdin_rx: mpsc::Receiver<Vec<u8>>) {
    let result = session_inner(&s, stdin_rx).await;
    s.state.registry.remove(&s.id);
    let _ = s.ch.send(match result {
        Ok(ev) => ev,
        Err(error) => ExecEvent::Error { error },
    });
}

async fn session_inner(
    s: &ExecSession,
    mut stdin_rx: mpsc::Receiver<Vec<u8>>,
) -> AppResult<ExecEvent> {
    let ExecSession {
        docker,
        state,
        id: session,
        container,
        size: (cols, rows),
        token,
        ch,
    } = s;
    let exec = docker
        .create_exec(
            container,
            CreateExecOptions {
                attach_stdin: Some(true),
                attach_stdout: Some(true),
                attach_stderr: Some(true),
                tty: Some(true),
                env: Some(vec!["TERM=xterm-256color".to_string()]),
                cmd: Some(vec!["/bin/sh".into(), "-c".into(), SHELL_SCRIPT.into()]),
                ..Default::default()
            },
        )
        .await?;
    state.registry.set_exec_id(session, exec.id.clone());

    let started = docker
        .start_exec(
            &exec.id,
            Some(StartExecOptions {
                detach: false,
                tty: true,
                output_capacity: None,
            }),
        )
        .await;
    let started_at = Instant::now();
    let (mut output, mut input) = match started {
        Ok(StartExecResults::Attached { output, input }) => (output, input),
        Ok(StartExecResults::Detached) => {
            return Err(AppError::internal("Exec session started detached"));
        }
        Err(e) => {
            let app: AppError = e.into();
            return Err(if is_missing_shell(&app.message) {
                no_shell_error(Some(app.message))
            } else {
                app
            });
        }
    };
    // Best effort: the exec may not be fully started yet.
    let _ = docker
        .resize_exec(
            &exec.id,
            ResizeExecOptions {
                height: *rows,
                width: *cols,
            },
        )
        .await;

    let writer = tokio::spawn(async move {
        while let Some(bytes) = stdin_rx.recv().await {
            if input.write_all(&bytes).await.is_err() || input.flush().await.is_err() {
                break;
            }
        }
    });

    let mut produced = 0usize;
    let mut stream_err = None;
    loop {
        tokio::select! {
            _ = token.cancelled() => {
                writer.abort();
                return Ok(ExecEvent::Exit { code: None });
            }
            item = output.next() => match item {
                Some(Ok(frame)) => {
                    let bytes: &[u8] = frame.as_ref();
                    produced += bytes.len();
                    let data = STANDARD.encode(bytes);
                    if ch.send(ExecEvent::Output { data }).is_err() {
                        writer.abort();
                        return Ok(ExecEvent::Exit { code: None });
                    }
                }
                Some(Err(e)) => { stream_err = Some(e); break; }
                None => break,
            },
        }
    }
    writer.abort();
    if let Some(e) = stream_err {
        return Err(e.into());
    }

    let mut code = None;
    for _ in 0..10 {
        match docker.inspect_exec(&exec.id).await {
            Ok(i) => {
                code = i.exit_code;
                if i.running != Some(true) {
                    break;
                }
            }
            Err(_) => break,
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Exec failed to launch the shell (e.g. no /bin/sh): runtime exits 126/127 right away.
    if matches!(code, Some(126 | 127))
        && started_at.elapsed() < Duration::from_secs(2)
        && produced < 1024
    {
        return Err(no_shell_error(None));
    }
    Ok(ExecEvent::Exit { code })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_missing_shell() {
        assert!(is_missing_shell(
            "OCI runtime exec failed: exec: \"/bin/sh\": stat /bin/sh: no such file or directory"
        ));
        assert!(is_missing_shell("executable file not found in $PATH"));
        assert!(!is_missing_shell("container is not running"));
    }

    #[test]
    fn shell_script_prefers_bash() {
        assert!(SHELL_SCRIPT.contains("exec bash"));
        assert!(SHELL_SCRIPT.contains("exec sh"));
    }
}
