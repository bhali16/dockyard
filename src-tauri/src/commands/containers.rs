use super::{all_containers, find_container};
use crate::cli;
use crate::docker::map;
use crate::dto::{
    ContainerAction, ContainerSummary, CreateContainerRequest, MountKind, ResourceKind,
};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::validate;
use bollard::models::{
    ContainerCreateBody, HostConfig, Mount, MountType, PortBinding as ApiPortBinding,
};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, InspectContainerOptions, InspectImageOptions,
    RemoveContainerOptionsBuilder, RestartContainerOptions, StartContainerOptions,
    StopContainerOptions,
};
use serde_json::Value;
use std::collections::HashMap;
use tauri::State;

#[tauri::command]
pub async fn list_containers(state: State<'_, AppState>) -> AppResult<Vec<ContainerSummary>> {
    let docker = state.client().await?;
    let mut v: Vec<ContainerSummary> = all_containers(&docker)
        .await?
        .iter()
        .filter_map(map::container_summary)
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(v)
}

fn to_json<T: serde::Serialize>(v: &T) -> AppResult<Value> {
    serde_json::to_value(v)
        .map_err(|e| AppError::internal(format!("Cannot encode inspect data: {e}")))
}

#[tauri::command]
pub async fn inspect_resource(
    state: State<'_, AppState>,
    kind: ResourceKind,
    id: String,
    reveal_env: bool,
) -> AppResult<Value> {
    let docker = state.client().await?;
    let mut value = match kind {
        ResourceKind::Container => {
            validate::resource_id(&id)?;
            to_json(
                &docker
                    .inspect_container(&id, None::<InspectContainerOptions>)
                    .await?,
            )?
        }
        ResourceKind::Image => {
            validate::image_ref(&id)?;
            to_json(
                &docker
                    .inspect_image(&id, None::<InspectImageOptions>)
                    .await?,
            )?
        }
        ResourceKind::Volume => {
            validate::resource_id(&id)?;
            to_json(&docker.inspect_volume(&id).await?)?
        }
        ResourceKind::Network => {
            validate::resource_id(&id)?;
            to_json(&docker.inspect_network(&id, None).await?)?
        }
    };
    if !reveal_env && matches!(kind, ResourceKind::Container | ResourceKind::Image) {
        map::redact_env(&mut value);
    }
    Ok(value)
}

#[tauri::command]
pub async fn container_action(
    state: State<'_, AppState>,
    id: String,
    action: ContainerAction,
) -> AppResult<()> {
    validate::resource_id(&id)?;
    let docker = state.client().await?;
    match action {
        ContainerAction::Start => {
            docker
                .start_container(&id, None::<StartContainerOptions>)
                .await?;
        }
        ContainerAction::Stop => {
            docker
                .stop_container(&id, None::<StopContainerOptions>)
                .await?;
        }
        ContainerAction::Restart => {
            docker
                .restart_container(&id, None::<RestartContainerOptions>)
                .await?;
        }
        ContainerAction::Pause => docker.pause_container(&id).await?,
        ContainerAction::Unpause => docker.unpause_container(&id).await?,
        ContainerAction::Remove => {
            // Never forced; running containers fail with `conflict`.
            let opts = RemoveContainerOptionsBuilder::new().force(false).build();
            docker.remove_container(&id, Some(opts)).await?;
        }
    }
    Ok(())
}

/// Builds the API request body from a validated request.
pub fn build_create_body(r: &CreateContainerRequest) -> ContainerCreateBody {
    let mut exposed: Vec<String> = Vec::new();
    let mut bindings: HashMap<String, Option<Vec<ApiPortBinding>>> = HashMap::new();
    for p in &r.ports {
        let key = format!("{}/{}", p.container_port, p.protocol);
        if !exposed.contains(&key) {
            exposed.push(key.clone());
        }
        bindings
            .entry(key)
            .or_insert_with(|| Some(Vec::new()))
            .get_or_insert_with(Vec::new)
            .push(ApiPortBinding {
                host_ip: p.host_ip.clone().filter(|s| !s.is_empty()),
                host_port: Some(p.host_port.to_string()),
            });
    }
    let mounts: Vec<Mount> = r
        .mounts
        .iter()
        .map(|m| Mount {
            typ: Some(match m.kind {
                MountKind::Bind => MountType::BIND,
                MountKind::Volume => MountType::VOLUME,
            }),
            source: Some(m.source.clone()),
            target: Some(m.target.clone()),
            read_only: Some(m.read_only),
            ..Default::default()
        })
        .collect();
    ContainerCreateBody {
        image: Some(r.image.clone()),
        env: (!r.env.is_empty()).then(|| r.env.clone()),
        cmd: r.command.clone().filter(|c| !c.is_empty()),
        exposed_ports: (!exposed.is_empty()).then_some(exposed),
        host_config: Some(HostConfig {
            port_bindings: (!bindings.is_empty()).then_some(bindings),
            mounts: (!mounts.is_empty()).then_some(mounts),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[tauri::command]
pub async fn create_container(
    state: State<'_, AppState>,
    request: CreateContainerRequest,
) -> AppResult<String> {
    validate::create_container(&request)?;
    let docker = state.client().await?;
    let mut opts = CreateContainerOptionsBuilder::new();
    if let Some(n) = request.name.as_deref().filter(|n| !n.is_empty()) {
        opts = opts.name(n);
    }
    let created = docker
        .create_container(Some(opts.build()), build_create_body(&request))
        .await?;
    if request.start
        && let Err(e) = docker
            .start_container(&created.id, None::<StartContainerOptions>)
            .await
    {
        let mut err = AppError::from(e);
        err.message = format!(
            "Container was created but could not be started: {}",
            err.message
        );
        return Err(err);
    }
    Ok(created.id)
}

#[tauri::command]
pub async fn open_container_port(
    state: State<'_, AppState>,
    id: String,
    public_port: u16,
) -> AppResult<()> {
    validate::port(public_port)?;
    let docker = state.client().await?;
    let c = find_container(&docker, &id).await?;
    let summary = map::container_summary(&c)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Container not found"))?;
    let url = port_url(&summary, public_port).ok_or_else(|| {
        AppError::invalid(format!(
            "Port {public_port} is not published by this container"
        ))
    })?;
    cli::xdg_open(&url).await
}

/// URL for a port that is actually published (tcp) by the container.
pub fn port_url(c: &ContainerSummary, public_port: u16) -> Option<String> {
    c.ports
        .iter()
        .any(|p| p.protocol == "tcp" && p.public_port == Some(public_port))
        .then(|| format!("http://localhost:{public_port}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::{ContainerState, MountSpec, PortBinding, PortMapping};

    fn req() -> CreateContainerRequest {
        CreateContainerRequest {
            image: "nginx".into(),
            name: None,
            env: vec!["A=1".into()],
            ports: vec![
                PortBinding {
                    host_ip: None,
                    host_port: 8080,
                    container_port: 80,
                    protocol: "tcp".into(),
                },
                PortBinding {
                    host_ip: Some("127.0.0.1".into()),
                    host_port: 8081,
                    container_port: 80,
                    protocol: "tcp".into(),
                },
            ],
            mounts: vec![MountSpec {
                kind: MountKind::Bind,
                source: "/srv".into(),
                target: "/data".into(),
                read_only: true,
            }],
            command: Some(vec![]),
            start: false,
        }
    }

    #[test]
    fn create_body() {
        let b = build_create_body(&req());
        assert_eq!(b.exposed_ports, Some(vec!["80/tcp".to_string()]));
        assert!(b.cmd.is_none());
        let hc = b.host_config.unwrap();
        assert_eq!(
            hc.port_bindings.unwrap()["80/tcp"].as_ref().unwrap().len(),
            2
        );
        let m = &hc.mounts.unwrap()[0];
        assert_eq!(m.read_only, Some(true));
        assert!(matches!(m.typ, Some(MountType::BIND)));
    }

    #[test]
    fn port_url_requires_published_tcp_port() {
        let c = ContainerSummary {
            id: "1".into(),
            name: "a".into(),
            image: String::new(),
            image_id: String::new(),
            command: String::new(),
            state: ContainerState::Running,
            status: String::new(),
            health: None,
            ports: vec![
                PortMapping {
                    ip: None,
                    private_port: 80,
                    public_port: Some(8080),
                    protocol: "tcp".into(),
                },
                PortMapping {
                    ip: None,
                    private_port: 53,
                    public_port: Some(5353),
                    protocol: "udp".into(),
                },
            ],
            created: 0,
            compose_project: None,
            compose_service: None,
        };
        assert_eq!(port_url(&c, 8080).as_deref(), Some("http://localhost:8080"));
        assert_eq!(port_url(&c, 5353), None);
        assert_eq!(port_url(&c, 80), None);
    }
}
