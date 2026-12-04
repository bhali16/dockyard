//! Streaming services. Every stream registers a cancellation token and always terminates
//! with `End { cancelled }` or `Error`.

pub mod events;
pub mod exec;
pub mod logs;
pub mod stats;

use crate::dto::StreamEvent;
use crate::error::AppResult;
use crate::state::AppState;
use serde::Serialize;
use std::future::Future;
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

/// Registers a stream, runs `f` on a background task and sends the terminal event.
/// `f` returns `Ok(cancelled)`. Returns the stream id.
pub fn spawn_stream<T, F, Fut>(
    state: &AppState,
    prefix: &str,
    ch: Channel<StreamEvent<T>>,
    f: F,
) -> String
where
    T: Serialize + Send + Sync + 'static,
    F: FnOnce(CancellationToken, Channel<StreamEvent<T>>) -> Fut + Send + 'static,
    Fut: Future<Output = AppResult<bool>> + Send + 'static,
{
    let (id, token) = state.registry.register(prefix);
    let state = state.clone();
    let task_id = id.clone();
    tauri::async_runtime::spawn(async move {
        let result = f(token.clone(), ch.clone()).await;
        state.registry.remove(&task_id);
        let last = match result {
            Ok(cancelled) => StreamEvent::End {
                cancelled: cancelled || token.is_cancelled(),
            },
            Err(error) => StreamEvent::Error { error },
        };
        let _ = ch.send(last);
    });
    id
}
