use super::all_containers;
use crate::cli;
use crate::docker::compose as grouping;
use crate::dto::{ComposeAction, ComposeProject, StreamEvent};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::streams::spawn_stream;
use crate::validate;
use bollard::Docker;
use std::ffi::OsString;
use tauri::State;
use tauri::ipc::Channel;

pub async fn load_projects(docker: &Docker) -> AppResult<Vec<ComposeProject>> {
    let inputs: Vec<_> = all_containers(docker)
        .await?
        .iter()
        .filter_map(grouping::input_from_summary)
        .collect();
    Ok(grouping::group(&inputs, |d| {
        std::fs::metadata(d).is_ok_and(|m| m.is_dir())
    }))
}

async fn find_project(docker: &Docker, name: &str) -> AppResult<ComposeProject> {
    validate::name("project name", name)?;
    load_projects(docker)
        .await?
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::NotFound,
                format!("No such Compose project: {name}"),
            )
        })
}

#[tauri::command]
pub async fn list_compose_projects(state: State<'_, AppState>) -> AppResult<Vec<ComposeProject>> {
    let docker = state.client().await?;
    load_projects(&docker).await
}

/// argv (after `docker`) for a compose action. Paths come from container labels, so they
/// must be absolute.
pub fn compose_argv(p: &ComposeProject, action: ComposeAction) -> AppResult<Vec<OsString>> {
    let simple = |verb: &str| Ok(cli::compose_args(&p.name, &[verb]));
    match action {
        ComposeAction::Start => simple("start"),
        ComposeAction::Stop => simple("stop"),
        ComposeAction::Restart => simple("restart"),
        ComposeAction::Up | ComposeAction::Down => {
            let dir = p.working_dir.as_deref().ok_or_else(|| {
                AppError::invalid("This project has no working directory label; cannot run up/down")
            })?;
            if p.config_files.is_empty() {
                return Err(AppError::invalid(
                    "This project has no config file label; cannot run up/down",
                ));
            }
            validate::absolute_path("Project directory", dir)?;
            let mut args = cli::compose_args(&p.name, &["--project-directory", dir]);
            for f in &p.config_files {
                validate::absolute_path("Compose file", f)?;
                args.push("-f".into());
                args.push(f.into());
            }
            if action == ComposeAction::Up {
                args.extend(["up".into(), "-d".into()]);
            } else {
                args.push("down".into());
            }
            Ok(args)
        }
    }
}

#[tauri::command]
pub async fn compose_action(
    state: State<'_, AppState>,
    project: String,
    action: ComposeAction,
    on_event: Channel<StreamEvent<String>>,
) -> AppResult<String> {
    let docker = state.client().await?;
    let p = find_project(&docker, &project).await?;
    let args = compose_argv(&p, action)?;
    let endpoint = state.endpoint().await?;
    Ok(spawn_stream(
        &state,
        "compose",
        on_event,
        move |token, ch| async move {
            let out = cli::run_docker(&endpoint, &args, &token, |line| {
                let _ = ch.send(StreamEvent::Data { data: line });
            })
            .await?;
            if out.cancelled {
                return Ok(true);
            }
            if out.missing_plugin {
                return Err(AppError::new(
                    ErrorCode::CliMissing,
                    "The Docker Compose plugin is not installed (`docker compose`)",
                )
                .with_details("Install the docker-compose package."));
            }
            match out.code {
                Some(0) => Ok(false),
                code => Err(AppError::internal(format!(
                    "docker compose exited with {}",
                    code.map_or("a signal".to_string(), |c| format!("code {c}"))
                ))
                .with_details(out.tail.join("\n"))),
            }
        },
    ))
}

#[tauri::command]
pub async fn open_compose_dir(state: State<'_, AppState>, project: String) -> AppResult<()> {
    let docker = state.client().await?;
    let p = find_project(&docker, &project).await?;
    match p.working_dir {
        Some(dir) if p.dir_accessible => cli::xdg_open(&dir).await,
        _ => Err(AppError::new(
            ErrorCode::NotFound,
            "The project directory does not exist or is not accessible",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> ComposeProject {
        ComposeProject {
            name: "demo".into(),
            working_dir: Some("/srv/demo".into()),
            config_files: vec!["/srv/demo/a.yml".into(), "/srv/demo/b.yml".into()],
            dir_accessible: true,
            services: vec![],
            running: 0,
            total: 0,
        }
    }

    fn strs(v: Vec<OsString>) -> Vec<String> {
        v.into_iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn simple_actions() {
        let a = strs(compose_argv(&project(), ComposeAction::Stop).unwrap());
        assert_eq!(a, ["compose", "-p", "demo", "stop"]);
    }

    #[test]
    fn up_and_down() {
        let up = strs(compose_argv(&project(), ComposeAction::Up).unwrap());
        assert_eq!(
            up,
            [
                "compose",
                "-p",
                "demo",
                "--project-directory",
                "/srv/demo",
                "-f",
                "/srv/demo/a.yml",
                "-f",
                "/srv/demo/b.yml",
                "up",
                "-d"
            ]
        );
        let down = strs(compose_argv(&project(), ComposeAction::Down).unwrap());
        assert_eq!(down.last().map(String::as_str), Some("down"));
    }

    #[test]
    fn up_requires_labels_and_absolute_paths() {
        let mut p = project();
        p.config_files.clear();
        assert!(compose_argv(&p, ComposeAction::Up).is_err());
        let mut p = project();
        p.config_files = vec!["rel.yml".into()];
        assert!(compose_argv(&p, ComposeAction::Down).is_err());
        let mut p = project();
        p.working_dir = None;
        assert!(compose_argv(&p, ComposeAction::Up).is_err());
    }
}
