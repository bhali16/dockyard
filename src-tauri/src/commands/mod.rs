pub mod builds;
pub mod compose;
pub mod containers;
pub mod disk;
pub mod images;
pub mod networks;
pub mod streams;
pub mod system;
pub mod volumes;

use crate::error::{AppError, AppResult, ErrorCode};
use bollard::Docker;
use bollard::models::ContainerSummary;
use bollard::query_parameters::ListContainersOptionsBuilder;

/// All containers (running and stopped).
pub async fn all_containers(docker: &Docker) -> AppResult<Vec<ContainerSummary>> {
    Ok(docker
        .list_containers(Some(ListContainersOptionsBuilder::new().all(true).build()))
        .await?)
}

/// Resolves an id, id prefix or name to a listed container.
pub async fn find_container(docker: &Docker, reference: &str) -> AppResult<ContainerSummary> {
    crate::validate::resource_id(reference)?;
    let list = all_containers(docker).await?;
    list.into_iter()
        .find(|c| {
            c.id.as_deref().is_some_and(|id| id.starts_with(reference))
                || c.names
                    .iter()
                    .flatten()
                    .any(|n| n.trim_start_matches('/') == reference)
        })
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::NotFound,
                format!("No such container: {reference}"),
            )
        })
}
