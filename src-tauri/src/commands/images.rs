use crate::docker::map;
use crate::dto::{ImageSummary, PullProgress, StreamEvent};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::streams::spawn_stream;
use crate::validate;
use bollard::auth::DockerCredentials;
use bollard::query_parameters::{
    CreateImageOptionsBuilder, InspectImageOptions, ListImagesOptionsBuilder,
    RemoveImageOptionsBuilder, TagImageOptionsBuilder,
};
use futures_util::StreamExt;
use tauri::State;
use tauri::ipc::Channel;

#[tauri::command]
pub async fn list_images(state: State<'_, AppState>) -> AppResult<Vec<ImageSummary>> {
    let docker = state.client().await?;
    let images = docker
        .list_images(Some(ListImagesOptionsBuilder::new().all(false).build()))
        .await?;
    // Platform needs a per-image inspect; keep concurrency bounded.
    let mut out: Vec<ImageSummary> = futures_util::stream::iter(images)
        .map(|img| {
            let docker = docker.clone();
            async move {
                let platform = docker
                    .inspect_image(&img.id, None::<InspectImageOptions>)
                    .await
                    .ok()
                    .and_then(|i| {
                        map::platform_string(
                            i.os.as_deref(),
                            i.architecture.as_deref(),
                            i.variant.as_deref(),
                        )
                    });
                map::image_summary(&img, platform)
            }
        })
        .buffer_unordered(8)
        .collect()
        .await;
    out.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
    Ok(out)
}

/// Splits `repo[:tag]` / `repo@digest` into (from_image, tag). Defaults the tag to `latest`.
pub fn split_reference(reference: &str) -> (String, Option<String>) {
    if reference.contains('@') {
        return (reference.to_string(), None);
    }
    let last = reference.rfind('/').map_or(0, |i| i + 1);
    match reference[last..].rfind(':') {
        Some(i) => (
            reference[..last + i].to_string(),
            Some(reference[last + i + 1..].to_string()),
        ),
        None => (reference.to_string(), Some("latest".to_string())),
    }
}

#[tauri::command]
pub async fn pull_image(
    state: State<'_, AppState>,
    reference: String,
    on_event: Channel<StreamEvent<PullProgress>>,
) -> AppResult<String> {
    validate::image_ref(&reference)?;
    let docker = state.client().await?;
    let (image, tag) = split_reference(&reference);
    Ok(spawn_stream(
        &state,
        "pull",
        on_event,
        move |token, ch| async move {
            let mut opts = CreateImageOptionsBuilder::new().from_image(&image);
            if let Some(t) = &tag {
                opts = opts.tag(t);
            }
            let mut stream =
                docker.create_image(Some(opts.build()), None, None::<DockerCredentials>);
            loop {
                tokio::select! {
                    _ = token.cancelled() => return Ok(true),
                    item = stream.next() => match item {
                        None => return Ok(false),
                        Some(Err(e)) => return Err(e.into()),
                        Some(Ok(info)) => {
                            if let Some(msg) = info.error_detail.as_ref().and_then(|e| e.message.clone()) {
                                return Err(AppError::new(ErrorCode::Internal, msg));
                            }
                            let progress = PullProgress {
                                layer: info.id,
                                status: info.status.unwrap_or_default(),
                                current: info.progress_detail.as_ref().and_then(|p| p.current),
                                total: info.progress_detail.as_ref().and_then(|p| p.total),
                            };
                            if ch.send(StreamEvent::Data { data: progress }).is_err() {
                                return Ok(true);
                            }
                        }
                    },
                }
            }
        },
    ))
}

#[tauri::command]
pub async fn tag_image(
    state: State<'_, AppState>,
    source: String,
    repo: String,
    tag: String,
) -> AppResult<()> {
    validate::image_ref(&source)?;
    validate::repo(&repo)?;
    validate::tag(&tag)?;
    let docker = state.client().await?;
    let opts = TagImageOptionsBuilder::new().repo(&repo).tag(&tag).build();
    docker.tag_image(&source, Some(opts)).await?;
    Ok(())
}

#[tauri::command]
pub async fn remove_image(state: State<'_, AppState>, id: String) -> AppResult<Vec<String>> {
    validate::image_ref(&id)?;
    let docker = state.client().await?;
    // Never forced: images in use by containers fail with `conflict`.
    let opts = RemoveImageOptionsBuilder::new().force(false).build();
    let items = docker
        .remove_image(&id, Some(opts), None::<DockerCredentials>)
        .await?;
    Ok(items
        .into_iter()
        .filter_map(|i| {
            i.untagged
                .map(|u| format!("Untagged: {u}"))
                .or(i.deleted.map(|d| format!("Deleted: {d}")))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_references() {
        assert_eq!(
            split_reference("nginx"),
            ("nginx".into(), Some("latest".into()))
        );
        assert_eq!(
            split_reference("nginx:1.25"),
            ("nginx".into(), Some("1.25".into()))
        );
        assert_eq!(
            split_reference("localhost:5000/app"),
            ("localhost:5000/app".into(), Some("latest".into()))
        );
        assert_eq!(
            split_reference("localhost:5000/app:v2"),
            ("localhost:5000/app".into(), Some("v2".into()))
        );
        assert_eq!(
            split_reference("a/b@sha256:abc"),
            ("a/b@sha256:abc".into(), None)
        );
    }
}
