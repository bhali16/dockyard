//! Disk usage and cleanup (plan section 10).

use super::all_containers;
use crate::docker::map;
use crate::dto::*;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use bollard::Docker;
use bollard::models::{ContainerSummary as ApiContainer, ImageSummary as ApiImage};
use bollard::query_parameters::{
    DataUsageOptionsBuilder, ListImagesOptionsBuilder, PruneBuildOptionsBuilder,
    PruneContainersOptions, PruneImagesOptionsBuilder, PruneNetworksOptions, PruneVolumesOptions,
};
use std::collections::HashMap;
use tauri::State;

#[tauri::command]
pub async fn disk_usage(state: State<'_, AppState>) -> AppResult<DiskUsage> {
    let docker = state.client().await?;
    let df = docker
        .df(Some(DataUsageOptionsBuilder::new().build()))
        .await?;
    // The four daemon usage structs are identical but distinct types.
    let cat = |count: Option<i64>, active: Option<i64>, size: Option<i64>| UsageCategory {
        count: count.unwrap_or(0).max(0) as u64,
        active: active.unwrap_or(0).max(0) as u64,
        size: size.unwrap_or(0),
    };
    let i = df.image_usage.unwrap_or_default();
    let c = df.container_usage.unwrap_or_default();
    let v = df.volume_usage.unwrap_or_default();
    let b = df.build_cache_usage.unwrap_or_default();
    Ok(DiskUsage {
        images: cat(i.total_count, i.active_count, i.total_size),
        containers: cat(c.total_count, c.active_count, c.total_size),
        volumes: cat(v.total_count, v.active_count, v.total_size),
        build_cache: cat(b.total_count, b.active_count, b.total_size),
    })
}

/// Pure selection of cleanup candidates from already-mapped DTOs.
pub fn select_cleanup(
    containers: &[ContainerSummary],
    images: &[ImageSummary],
    networks: &[NetworkSummary],
    volumes: &[VolumeSummary],
    build_cache: Option<(u64, i64)>,
) -> CleanupPreview {
    let stopped = containers
        .iter()
        .filter(|c| {
            matches!(
                c.state,
                ContainerState::Exited | ContainerState::Created | ContainerState::Dead
            )
        })
        .map(|c| CleanupItem {
            id: c.id.clone(),
            label: c.name.clone(),
            size: None,
        })
        .collect();
    let dangling = images
        .iter()
        .filter(|i| i.dangling)
        .map(|i| CleanupItem {
            id: i.id.clone(),
            label: i
                .id
                .trim_start_matches("sha256:")
                .chars()
                .take(12)
                .collect(),
            size: Some(i.size),
        })
        .collect();
    let unused_networks = networks
        .iter()
        .filter(|n| !n.builtin && n.containers.is_empty())
        .map(|n| CleanupItem {
            id: n.id.clone(),
            label: n.name.clone(),
            size: None,
        })
        .collect();
    let anonymous = volumes
        .iter()
        .filter(|v| v.anonymous && v.used_by.is_empty())
        .map(|v| CleanupItem {
            id: v.name.clone(),
            label: v.name.chars().take(12).collect(),
            size: v.size,
        })
        .collect();
    let cache = match build_cache {
        Some((count, reclaimable)) if count > 0 => vec![CleanupItem {
            id: "build-cache".into(),
            label: format!("Build cache ({count} entries)"),
            size: Some(reclaimable),
        }],
        _ => Vec::new(),
    };
    let group = |category, items| CleanupPreviewGroup { category, items };
    CleanupPreview {
        groups: vec![
            group(CleanupCategory::StoppedContainers, stopped),
            group(CleanupCategory::DanglingImages, dangling),
            group(CleanupCategory::UnusedNetworks, unused_networks),
            group(CleanupCategory::AnonymousVolumes, anonymous),
            group(CleanupCategory::BuildCache, cache),
        ],
    }
}

async fn images_for_preview(docker: &Docker) -> AppResult<Vec<ApiImage>> {
    Ok(docker
        .list_images(Some(ListImagesOptionsBuilder::new().all(false).build()))
        .await?)
}

#[tauri::command]
pub async fn cleanup_preview(state: State<'_, AppState>) -> AppResult<CleanupPreview> {
    let docker = state.client().await?;
    let containers: Vec<ApiContainer> = all_containers(&docker).await?;
    let containers: Vec<ContainerSummary> = containers
        .iter()
        .filter_map(map::container_summary)
        .collect();
    let images: Vec<ImageSummary> = images_for_preview(&docker)
        .await?
        .iter()
        .map(|i| map::image_summary(i, None))
        .collect();
    let networks = super::networks::load_networks(&docker).await?;
    let volumes = super::volumes::load_volumes(&docker).await?;
    let cache = docker
        .df(Some(DataUsageOptionsBuilder::new().build()))
        .await
        .ok()
        .and_then(|d| d.build_cache_usage)
        .map(|b| {
            (
                b.total_count.unwrap_or(0).max(0) as u64,
                b.reclaimable.unwrap_or(0),
            )
        });
    Ok(select_cleanup(
        &containers,
        &images,
        &networks,
        &volumes,
        cache,
    ))
}

fn failed(category: CleanupCategory, e: impl Into<AppError>) -> CleanupCategoryResult {
    CleanupCategoryResult {
        category,
        deleted: Vec::new(),
        space_reclaimed: 0,
        error: Some(e.into().message),
    }
}

async fn prune_one(
    state: &AppState,
    docker: &Docker,
    cat: CleanupCategory,
) -> CleanupCategoryResult {
    let ok = |deleted: Vec<String>, space: Option<i64>| CleanupCategoryResult {
        category: cat,
        deleted,
        space_reclaimed: space.unwrap_or(0),
        error: None,
    };
    match cat {
        CleanupCategory::StoppedContainers => {
            match docker
                .prune_containers(None::<PruneContainersOptions>)
                .await
            {
                Ok(r) => ok(r.containers_deleted.unwrap_or_default(), r.space_reclaimed),
                Err(e) => failed(cat, e),
            }
        }
        CleanupCategory::DanglingImages => {
            let filters = HashMap::from([("dangling", vec!["true"])]);
            let opts = PruneImagesOptionsBuilder::new().filters(&filters).build();
            match docker.prune_images(Some(opts)).await {
                Ok(r) => ok(
                    r.images_deleted
                        .unwrap_or_default()
                        .into_iter()
                        .filter_map(|i| i.deleted.or(i.untagged))
                        .collect(),
                    r.space_reclaimed,
                ),
                Err(e) => failed(cat, e),
            }
        }
        CleanupCategory::UnusedNetworks => {
            match docker.prune_networks(None::<PruneNetworksOptions>).await {
                Ok(r) => ok(r.networks_deleted.unwrap_or_default(), None),
                Err(e) => failed(cat, e),
            }
        }
        CleanupCategory::AnonymousVolumes => {
            // Since API 1.42 volume prune only removes anonymous volumes unless `all=true`.
            // Older daemons would remove named volumes too, so refuse there.
            if state.api_minor().await.is_none_or(|m| m < 42) {
                return failed(
                    cat,
                    AppError::new(
                        ErrorCode::Unsupported,
                        "Volume cleanup needs Docker API 1.42 or newer (older daemons would also delete named volumes)",
                    ),
                );
            }
            match docker.prune_volumes(None::<PruneVolumesOptions>).await {
                Ok(r) => ok(r.volumes_deleted.unwrap_or_default(), r.space_reclaimed),
                Err(e) => failed(cat, e),
            }
        }
        CleanupCategory::BuildCache => {
            let opts = PruneBuildOptionsBuilder::new().build();
            match docker.prune_build(Some(opts)).await {
                Ok(r) => ok(r.caches_deleted.unwrap_or_default(), r.space_reclaimed),
                Err(e) => failed(cat, e),
            }
        }
    }
}

#[tauri::command]
pub async fn cleanup_execute(
    state: State<'_, AppState>,
    categories: Vec<CleanupCategory>,
) -> AppResult<Vec<CleanupCategoryResult>> {
    let docker = state.client().await?;
    let mut seen = Vec::new();
    let mut results = Vec::new();
    for cat in categories {
        if seen.contains(&cat) {
            continue;
        }
        seen.push(cat);
        results.push(prune_one(&state, &docker, cat).await);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctr(name: &str, state: ContainerState) -> ContainerSummary {
        ContainerSummary {
            id: name.into(),
            name: name.into(),
            image: String::new(),
            image_id: String::new(),
            command: String::new(),
            state,
            status: String::new(),
            health: None,
            ports: vec![],
            created: 0,
            compose_project: None,
            compose_service: None,
        }
    }

    fn img(id: &str, dangling: bool) -> ImageSummary {
        ImageSummary {
            id: id.into(),
            repo_tags: vec![],
            size: 10,
            created: 0,
            containers: 0,
            dangling,
            platform: None,
        }
    }

    fn net(name: &str, builtin: bool, used: bool) -> NetworkSummary {
        NetworkSummary {
            id: name.into(),
            name: name.into(),
            driver: "bridge".into(),
            scope: "local".into(),
            internal: false,
            subnets: vec![],
            containers: if used {
                vec![NetworkContainer {
                    id: "c".into(),
                    name: "c".into(),
                    ipv4: None,
                }]
            } else {
                vec![]
            },
            builtin,
            created: None,
        }
    }

    fn vol(name: &str, anonymous: bool, used: bool) -> VolumeSummary {
        VolumeSummary {
            name: name.into(),
            driver: "local".into(),
            mountpoint: String::new(),
            created_at: None,
            scope: "local".into(),
            anonymous,
            used_by: if used { vec!["c".into()] } else { vec![] },
            size: Some(5),
        }
    }

    #[test]
    fn selects_only_safe_candidates() {
        let p = select_cleanup(
            &[
                ctr("a", ContainerState::Exited),
                ctr("b", ContainerState::Running),
                ctr("c", ContainerState::Created),
                ctr("d", ContainerState::Paused),
                ctr("e", ContainerState::Dead),
            ],
            &[img("sha256:abcdef0123456789", true), img("sha256:1", false)],
            &[
                net("bridge", true, false),
                net("old", false, false),
                net("live", false, true),
            ],
            &[
                vol("anon-unused", true, false),
                vol("anon-used", true, true),
                vol("named-unused", false, false),
            ],
            Some((3, 100)),
        );
        let ids =
            |i: usize| -> Vec<&str> { p.groups[i].items.iter().map(|x| x.id.as_str()).collect() };
        assert_eq!(p.groups[0].category, CleanupCategory::StoppedContainers);
        assert_eq!(ids(0), ["a", "c", "e"]);
        assert_eq!(ids(1), ["sha256:abcdef0123456789"]);
        assert_eq!(p.groups[1].items[0].label, "abcdef012345");
        assert_eq!(ids(2), ["old"]);
        assert_eq!(ids(3), ["anon-unused"]);
        assert_eq!(p.groups[4].items[0].size, Some(100));
    }

    #[test]
    fn empty_build_cache_has_no_items() {
        let p = select_cleanup(&[], &[], &[], &[], Some((0, 0)));
        assert!(p.groups.iter().all(|g| g.items.is_empty()));
        assert_eq!(p.groups.len(), 5);
        let p = select_cleanup(&[], &[], &[], &[], None);
        assert!(p.groups[4].items.is_empty());
    }
}
