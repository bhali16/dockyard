use crate::cli::{self, CliOutcome};
use crate::dto::{BuildRequest, StreamEvent};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::streams::spawn_stream;
use crate::validate;
use std::ffi::OsString;
use std::path::Path;
use tauri::State;
use tauri::ipc::Channel;

/// argv (after `docker`) for the build. `buildx` selects `buildx build ... --load`.
pub fn build_argv(r: &BuildRequest, buildx: bool) -> Vec<OsString> {
    let mut a: Vec<OsString> = if buildx {
        vec!["buildx".into(), "build".into(), "--progress=plain".into()]
    } else {
        vec!["build".into()]
    };
    if let Some(df) = r.dockerfile.as_deref().filter(|d| !d.is_empty()) {
        let path = Path::new(&r.context_dir).join(df);
        a.push("-f".into());
        a.push(path.into_os_string());
    }
    if let Some(t) = r.tag.as_deref().filter(|t| !t.is_empty()) {
        a.push("-t".into());
        a.push(t.into());
    }
    if r.no_cache {
        a.push("--no-cache".into());
    }
    if buildx {
        a.push("--load".into());
    }
    a.push(r.context_dir.clone().into());
    a
}

pub fn validate_request(r: &BuildRequest) -> AppResult<()> {
    validate::directory("Build context", &r.context_dir)?;
    if let Some(t) = r.tag.as_deref().filter(|t| !t.is_empty()) {
        validate::image_ref(t)?;
    }
    if let Some(df) = r.dockerfile.as_deref().filter(|d| !d.is_empty())
        && (df.contains('\0') || !Path::new(&r.context_dir).join(df).is_file())
    {
        return Err(AppError::invalid("Dockerfile does not exist"));
    }
    Ok(())
}

#[tauri::command]
pub async fn build_start(
    state: State<'_, AppState>,
    request: BuildRequest,
    on_event: Channel<StreamEvent<String>>,
) -> AppResult<String> {
    validate_request(&request)?;
    let endpoint = state.endpoint().await?;
    Ok(spawn_stream(
        &state,
        "build",
        on_event,
        move |token, ch| async move {
            let send = |line: String| {
                let _ = ch.send(StreamEvent::Data { data: line });
            };
            let mut out: CliOutcome =
                cli::run_docker(&endpoint, &build_argv(&request, true), &token, &send).await?;
            if out.missing_plugin {
                send("buildx is not installed; falling back to `docker build`".into());
                out =
                    cli::run_docker(&endpoint, &build_argv(&request, false), &token, &send).await?;
            }
            if out.cancelled {
                return Ok(true);
            }
            match out.code {
                Some(0) => Ok(false),
                code => Err(AppError::new(
                    ErrorCode::Internal,
                    format!(
                        "Build failed ({})",
                        code.map_or("terminated by signal".to_string(), |c| format!(
                            "exit code {c}"
                        ))
                    ),
                )
                .with_details(out.tail.join("\n"))),
            }
        },
    ))
}

#[tauri::command]
pub async fn build_cancel(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.registry.cancel(&id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req() -> BuildRequest {
        BuildRequest {
            context_dir: "/tmp".into(),
            dockerfile: Some("Dockerfile.dev".into()),
            tag: Some("app:dev".into()),
            no_cache: true,
        }
    }

    fn strs(v: Vec<OsString>) -> Vec<String> {
        v.into_iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn buildx_argv() {
        assert_eq!(
            strs(build_argv(&req(), true)),
            [
                "buildx",
                "build",
                "--progress=plain",
                "-f",
                "/tmp/Dockerfile.dev",
                "-t",
                "app:dev",
                "--no-cache",
                "--load",
                "/tmp"
            ]
        );
    }

    #[test]
    fn classic_argv() {
        let mut r = req();
        r.dockerfile = None;
        r.no_cache = false;
        assert_eq!(
            strs(build_argv(&r, false)),
            ["build", "-t", "app:dev", "/tmp"]
        );
    }

    #[test]
    fn validation() {
        let mut r = req();
        assert!(validate_request(&r).is_err()); // Dockerfile.dev missing in /tmp
        r.dockerfile = None;
        assert!(validate_request(&r).is_ok());
        r.context_dir = "/no/such/dir".into();
        assert!(validate_request(&r).is_err());
        r.context_dir = "/tmp".into();
        r.tag = Some("--evil".into());
        assert!(validate_request(&r).is_err());
    }
}
