use crate::dto::{DockerStatus, Settings};
use crate::error::AppResult;
use crate::settings;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn docker_status(state: State<'_, AppState>) -> AppResult<DockerStatus> {
    Ok(state.connect().await)
}

#[tauri::command]
pub async fn docker_reconnect(state: State<'_, AppState>) -> AppResult<DockerStatus> {
    Ok(state.connect().await)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<Settings> {
    Ok(state.settings())
}

#[tauri::command]
pub async fn set_settings(state: State<'_, AppState>, settings: Settings) -> AppResult<Settings> {
    let new = settings::validate(settings)?;
    let socket_changed = state.settings().socket_path != new.socket_path;
    settings::save(state.settings_path(), &new)?;
    state.replace_settings(new.clone());
    if socket_changed {
        state.connect().await;
    }
    Ok(new)
}
