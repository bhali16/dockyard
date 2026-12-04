use crate::dto::{ExecEvent, LogLine, LogOptions, ResourceChanges, StatsSample, StreamEvent};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::{AppState, lock};
use crate::streams::{self, spawn_stream};
use crate::validate;
use bollard::exec::ResizeExecOptions;
use tauri::State;
use tauri::ipc::Channel;

const MAX_WRITE: usize = 1024 * 1024;

#[tauri::command]
pub async fn events_subscribe(
    state: State<'_, AppState>,
    on_event: Channel<StreamEvent<ResourceChanges>>,
) -> AppResult<String> {
    // Only one events stream at a time.
    let previous = lock(&state.events_stream).take();
    if let Some(old) = previous {
        state.registry.cancel(&old);
    }
    let app = state.inner().clone();
    let id = spawn_stream(&state, "events", on_event, move |token, ch| {
        streams::events::run(app, token, ch)
    });
    *lock(&state.events_stream) = Some(id.clone());
    Ok(id)
}

#[tauri::command]
pub async fn logs_subscribe(
    state: State<'_, AppState>,
    id: String,
    options: LogOptions,
    on_event: Channel<StreamEvent<Vec<LogLine>>>,
) -> AppResult<String> {
    validate::resource_id(&id)?;
    let docker = state.client().await?;
    Ok(spawn_stream(&state, "logs", on_event, move |token, ch| {
        streams::logs::run(docker, id, options, token, ch)
    }))
}

#[tauri::command]
pub async fn stats_subscribe(
    state: State<'_, AppState>,
    id: String,
    on_event: Channel<StreamEvent<StatsSample>>,
) -> AppResult<String> {
    validate::resource_id(&id)?;
    let docker = state.client().await?;
    Ok(spawn_stream(&state, "stats", on_event, move |token, ch| {
        streams::stats::run(docker, id, token, ch)
    }))
}

#[tauri::command]
pub async fn exec_start(
    state: State<'_, AppState>,
    container_id: String,
    cols: u16,
    rows: u16,
    on_event: Channel<ExecEvent>,
) -> AppResult<String> {
    validate::resource_id(&container_id)?;
    validate::port(cols)?;
    validate::port(rows)?;
    let docker = state.client().await?;
    let (session, token, stdin_rx) = state.registry.register_exec();
    let app = state.inner().clone();
    let id = session.clone();
    tauri::async_runtime::spawn(streams::exec::run(
        streams::exec::ExecSession {
            docker,
            state: app,
            id: session,
            container: container_id,
            size: (cols, rows),
            token,
            ch: on_event,
        },
        stdin_rx,
    ));
    Ok(id)
}

/// `data` is plain UTF-8 text as produced by the terminal's input handler.
#[tauri::command]
pub async fn exec_write(
    state: State<'_, AppState>,
    session_id: String,
    data: String,
) -> AppResult<()> {
    if data.len() > MAX_WRITE {
        return Err(AppError::invalid("Input too large"));
    }
    // Writes to a finished session are dropped.
    if let Some(tx) = state.registry.exec_stdin(&session_id) {
        let _ = tx.send(data.into_bytes()).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn exec_resize(
    state: State<'_, AppState>,
    session_id: String,
    cols: u16,
    rows: u16,
) -> AppResult<()> {
    validate::port(cols)?;
    validate::port(rows)?;
    let Some(exec_id) = state.registry.exec_id(&session_id) else {
        return Ok(());
    };
    let docker = state.client().await?;
    match docker
        .resize_exec(
            &exec_id,
            ResizeExecOptions {
                height: rows,
                width: cols,
            },
        )
        .await
    {
        Ok(()) => Ok(()),
        Err(e) => {
            let e = AppError::from(e);
            // The exec may have just ended.
            if e.code == ErrorCode::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        }
    }
}

/// Cancels any stream, exec session or long-running operation. Unknown ids are fine.
#[tauri::command]
pub async fn stream_cancel(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.registry.cancel(&id);
    Ok(())
}
