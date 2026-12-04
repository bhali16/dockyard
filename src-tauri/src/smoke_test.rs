//! Integration smoke test against a real daemon. Run with:
//! `cargo test -- --ignored smoke`. Only creates and removes uniquely named, labelled
//! resources; never prunes and never touches pre-existing resources.

use crate::commands::{all_containers, compose, networks, volumes};
use crate::docker::map;
use crate::dto::Settings;
use crate::state::AppState;
use bollard::models::{ContainerCreateBody, NetworkCreateRequest, VolumeCreateRequest};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, ListImagesOptionsBuilder, RemoveContainerOptionsBuilder,
};
use std::collections::HashMap;

#[tokio::test]
#[ignore = "needs a running Docker daemon"]
async fn smoke_against_real_daemon() {
    let dir = std::env::temp_dir().join(format!("dockyard-smoke-{}", std::process::id()));
    let state = AppState::new(dir.join("settings.json"), Settings::default());
    let status = state.connect().await;
    assert!(status.connected, "not connected: {:?}", status.error);
    assert!(status.endpoint.starts_with("unix://"));
    let docker = state.client().await.unwrap();

    // Read-only listings.
    let containers = all_containers(&docker).await.unwrap();
    let _ = compose::load_projects(&docker).await.unwrap();
    let nets = networks::load_networks(&docker).await.unwrap();
    assert!(nets.iter().any(|n| n.builtin));
    let _ = volumes::load_volumes(&docker).await.unwrap();
    let _ = containers.iter().filter_map(map::container_summary).count();

    let id = format!("dockyard-test-{}", std::process::id());
    let labels: HashMap<String, String> =
        HashMap::from([("dockyard.test".to_string(), id.clone())]);

    // Volume lifecycle.
    docker
        .create_volume(VolumeCreateRequest {
            name: Some(id.clone()),
            labels: Some(labels.clone()),
            ..Default::default()
        })
        .await
        .unwrap();
    let vols = volumes::load_volumes(&docker).await.unwrap();
    let v = vols.iter().find(|v| v.name == id).expect("volume listed");
    assert!(!v.anonymous && v.used_by.is_empty());
    docker
        .remove_volume(&id, None::<bollard::query_parameters::RemoveVolumeOptions>)
        .await
        .unwrap();

    // Network lifecycle.
    let net = docker
        .create_network(NetworkCreateRequest {
            name: id.clone(),
            labels: Some(labels.clone()),
            ..Default::default()
        })
        .await
        .unwrap();
    let nets = networks::load_networks(&docker).await.unwrap();
    let n = nets.iter().find(|n| n.name == id).expect("network listed");
    assert!(!n.builtin && n.containers.is_empty());
    docker.remove_network(&net.id).await.unwrap();

    // Container lifecycle, only if some image is already present.
    let images = docker
        .list_images(Some(ListImagesOptionsBuilder::new().build()))
        .await
        .unwrap();
    if let Some(image) = images.iter().find(|i| !i.repo_tags.is_empty()) {
        let created = docker
            .create_container(
                Some(CreateContainerOptionsBuilder::new().name(&id).build()),
                ContainerCreateBody {
                    image: Some(image.repo_tags[0].clone()),
                    labels: Some(labels),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let found = crate::commands::find_container(&docker, &id).await.unwrap();
        assert_eq!(found.id.as_deref(), Some(created.id.as_str()));
        docker
            .remove_container(
                &created.id,
                Some(RemoveContainerOptionsBuilder::new().force(false).build()),
            )
            .await
            .unwrap();
    }
}

#[tokio::test]
#[ignore = "needs a running Docker daemon"]
async fn smoke_events_stream() {
    use tauri::ipc::{Channel, InvokeResponseBody};
    use tokio_util::sync::CancellationToken;

    let dir = std::env::temp_dir().join(format!("dockyard-smoke-ev-{}", std::process::id()));
    let state = AppState::new(dir.join("settings.json"), Settings::default());
    assert!(state.connect().await.connected);
    let docker = state.client().await.unwrap();

    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let ch = Channel::new(move |body: InvokeResponseBody| {
        if let InvokeResponseBody::Json(j) = body {
            let _ = tx.send(j);
        }
        Ok(())
    });
    let token = CancellationToken::new();
    let task = tokio::spawn(crate::streams::events::run(
        state.clone(),
        token.clone(),
        ch,
    ));
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    let name = format!("dockyard-test-ev-{}", std::process::id());
    docker
        .create_volume(VolumeCreateRequest {
            name: Some(name.clone()),
            ..Default::default()
        })
        .await
        .unwrap();
    docker
        .remove_volume(
            &name,
            None::<bollard::query_parameters::RemoveVolumeOptions>,
        )
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    token.cancel();
    let end = task.await.unwrap().unwrap();
    assert!(end);
    let msgs: Vec<String> = rx.try_iter().collect();
    assert!(
        msgs.iter().any(|m| m.contains("\"volumes\":true")),
        "no volume change in {msgs:?}"
    );
}
