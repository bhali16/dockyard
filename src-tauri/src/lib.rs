mod cli;
mod commands;
mod docker;
pub mod dto;
pub mod error;
mod settings;
#[cfg(test)]
mod smoke_test;
mod state;
mod streams;
mod validate;

use commands::{
    builds, compose, containers, disk, images, networks, streams as stream_cmds, system, volumes,
};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let path = app.path().app_config_dir()?.join("settings.json");
            let loaded = settings::load(&path);
            let state = state::AppState::new(path, loaded);
            // Connect in the background so the window opens immediately.
            let bg = state.clone();
            tauri::async_runtime::spawn(async move {
                bg.connect().await;
            });
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            system::docker_status,
            system::docker_reconnect,
            system::get_settings,
            system::set_settings,
            stream_cmds::events_subscribe,
            containers::list_containers,
            containers::inspect_resource,
            containers::container_action,
            containers::create_container,
            containers::open_container_port,
            images::list_images,
            images::pull_image,
            images::tag_image,
            images::remove_image,
            volumes::list_volumes,
            volumes::create_volume,
            volumes::remove_volume,
            networks::list_networks,
            networks::create_network,
            networks::remove_network,
            networks::network_action,
            compose::list_compose_projects,
            compose::compose_action,
            compose::open_compose_dir,
            disk::disk_usage,
            disk::cleanup_preview,
            disk::cleanup_execute,
            builds::build_start,
            builds::build_cancel,
            stream_cmds::logs_subscribe,
            stream_cmds::stats_subscribe,
            stream_cmds::exec_start,
            stream_cmds::exec_write,
            stream_cmds::exec_resize,
            stream_cmds::stream_cancel,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        tracing::error!("error while running Dockyard: {e}");
        std::process::exit(1);
    }
}
