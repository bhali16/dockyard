use super::all_containers;
use crate::docker::map;
use crate::dto::VolumeSummary;
use crate::error::AppResult;
use crate::state::AppState;
use crate::validate;
use bollard::Docker;
use bollard::models::VolumeCreateRequest;
use bollard::query_parameters::{
    DataUsageOptionsBuilder, ListVolumesOptions, RemoveVolumeOptionsBuilder,
};
use std::collections::HashMap;
use tauri::State;

/// Volume sizes from verbose system df; empty if unavailable.
pub async fn volume_sizes(docker: &Docker) -> HashMap<String, i64> {
    let opts = DataUsageOptionsBuilder::new().verbose(true).build();
    match docker.df(Some(opts)).await {
        Ok(df) => df
            .volume_usage
            .and_then(|v| v.items)
            .map(|items| map::volume_sizes_from_df(&items))
            .unwrap_or_default(),
        Err(_) => HashMap::new(),
    }
}

pub async fn load_volumes(docker: &Docker) -> AppResult<Vec<VolumeSummary>> {
    let (volumes, containers, sizes) = tokio::join!(
        docker.list_volumes(None::<ListVolumesOptions>),
        all_containers(docker),
        volume_sizes(docker)
    );
    let volumes = volumes?.volumes.unwrap_or_default();
    Ok(map::volume_summaries(&volumes, &containers?, &sizes))
}

#[tauri::command]
pub async fn list_volumes(state: State<'_, AppState>) -> AppResult<Vec<VolumeSummary>> {
    let docker = state.client().await?;
    load_volumes(&docker).await
}

#[tauri::command]
pub async fn create_volume(state: State<'_, AppState>, name: String) -> AppResult<()> {
    validate::name("volume name", &name)?;
    let docker = state.client().await?;
    docker
        .create_volume(VolumeCreateRequest {
            name: Some(name),
            ..Default::default()
        })
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn remove_volume(state: State<'_, AppState>, name: String) -> AppResult<()> {
    validate::name("volume name", &name)?;
    let docker = state.client().await?;
    // Never forced.
    let opts = RemoveVolumeOptionsBuilder::new().force(false).build();
    docker.remove_volume(&name, Some(opts)).await?;
    Ok(())
}
