use crate::docker::map;
use crate::dto::{CreateNetworkRequest, NetworkAction, NetworkSummary};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::validate;
use bollard::Docker;
use bollard::models::{
    Ipam, IpamConfig, NetworkConnectRequest, NetworkCreateRequest, NetworkDisconnectRequest,
};
use bollard::query_parameters::ListNetworksOptions;
use futures_util::StreamExt;
use tauri::State;

/// Networks with live endpoints (inspect per network, bounded concurrency).
pub async fn load_networks(docker: &Docker) -> AppResult<Vec<NetworkSummary>> {
    let list = docker.list_networks(None::<ListNetworksOptions>).await?;
    let mut out: Vec<NetworkSummary> = futures_util::stream::iter(list)
        .map(|n| async move {
            let containers = match n.id.as_deref() {
                Some(id) => docker
                    .inspect_network(id, None)
                    .await
                    .map(|i| map::network_containers(&i))
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            map::network_summary(&n, containers)
        })
        .buffer_unordered(8)
        .collect()
        .await;
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

#[tauri::command]
pub async fn list_networks(state: State<'_, AppState>) -> AppResult<Vec<NetworkSummary>> {
    let docker = state.client().await?;
    load_networks(&docker).await
}

#[tauri::command]
pub async fn create_network(
    state: State<'_, AppState>,
    request: CreateNetworkRequest,
) -> AppResult<String> {
    validate::name("network name", &request.name)?;
    let subnet = request.subnet.filter(|s| !s.is_empty());
    if let Some(s) = &subnet {
        validate::cidr(s)?;
    }
    let docker = state.client().await?;
    let body = NetworkCreateRequest {
        name: request.name,
        driver: Some("bridge".into()),
        internal: Some(request.internal),
        ipam: subnet.map(|s| Ipam {
            config: Some(vec![IpamConfig {
                subnet: Some(s),
                ..Default::default()
            }]),
            ..Default::default()
        }),
        ..Default::default()
    };
    Ok(docker.create_network(body).await?.id)
}

#[tauri::command]
pub async fn remove_network(state: State<'_, AppState>, id: String) -> AppResult<()> {
    validate::resource_id(&id)?;
    let docker = state.client().await?;
    let info = docker.inspect_network(&id, None).await?;
    let name = info.name.unwrap_or_default();
    if map::BUILTIN_NETWORKS.contains(&name.as_str()) {
        return Err(AppError::new(
            ErrorCode::InvalidArgument,
            format!("The built-in network {name:?} cannot be removed"),
        ));
    }
    docker.remove_network(&id).await?;
    Ok(())
}

#[tauri::command]
pub async fn network_action(
    state: State<'_, AppState>,
    network: String,
    container: String,
    action: NetworkAction,
) -> AppResult<()> {
    validate::resource_id(&network)?;
    validate::resource_id(&container)?;
    let docker = state.client().await?;
    match action {
        NetworkAction::Connect => {
            docker
                .connect_network(
                    &network,
                    NetworkConnectRequest {
                        container,
                        endpoint_config: None,
                    },
                )
                .await?
        }
        NetworkAction::Disconnect => {
            docker
                .disconnect_network(
                    &network,
                    NetworkDisconnectRequest {
                        container,
                        force: Some(false),
                    },
                )
                .await?
        }
    }
    Ok(())
}
