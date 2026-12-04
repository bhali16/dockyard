//! Docker events -> coalesced `ResourceChanges` (250 ms), with reconnect + backoff.

use crate::dto::{ResourceChanges, StreamEvent};
use crate::error::AppResult;
use crate::state::AppState;
use bollard::Docker;
use bollard::models::{EventMessage, EventMessageTypeEnum};
use bollard::query_parameters::EventsOptionsBuilder;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::time::Duration;
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

const MIN_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(30);

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Flags {
    pub containers: bool,
    pub images: bool,
    pub volumes: bool,
    pub networks: bool,
}

impl Flags {
    pub fn any(&self) -> bool {
        self.containers || self.images || self.volumes || self.networks
    }

    pub fn apply(&mut self, e: &EventMessage) {
        match e.typ {
            Some(EventMessageTypeEnum::CONTAINER) => self.containers = true,
            Some(EventMessageTypeEnum::IMAGE) => self.images = true,
            Some(EventMessageTypeEnum::VOLUME) => self.volumes = true,
            Some(EventMessageTypeEnum::NETWORK) => self.networks = true,
            _ => {}
        }
    }

    fn to_changes(self) -> ResourceChanges {
        ResourceChanges {
            containers: self.containers,
            images: self.images,
            volumes: self.volumes,
            networks: self.networks,
            reconnected: false,
            connected: true,
        }
    }
}

fn status_change(connected: bool, reconnected: bool) -> ResourceChanges {
    ResourceChanges {
        containers: reconnected,
        images: reconnected,
        volumes: reconnected,
        networks: reconnected,
        reconnected,
        connected,
    }
}

type Out = Channel<StreamEvent<ResourceChanges>>;

fn send(ch: &Out, data: ResourceChanges) -> bool {
    ch.send(StreamEvent::Data { data }).is_ok()
}

enum Watch {
    Cancelled,
    Disconnected,
}

async fn watch(docker: &Docker, token: &CancellationToken, ch: &Out) -> Watch {
    let filters: HashMap<&str, Vec<&str>> =
        HashMap::from([("type", vec!["container", "image", "volume", "network"])]);
    let options = EventsOptionsBuilder::new().filters(&filters).build();
    let mut stream = docker.events(Some(options));
    let mut pending = Flags::default();
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = token.cancelled() => return Watch::Cancelled,
            _ = tick.tick() => {
                if pending.any() {
                    if !send(ch, pending.to_changes()) { return Watch::Cancelled; }
                    pending = Flags::default();
                }
            }
            item = stream.next() => match item {
                Some(Ok(e)) => pending.apply(&e),
                Some(Err(_)) | None => {
                    if pending.any() { send(ch, pending.to_changes()); }
                    return Watch::Disconnected;
                }
            },
        }
    }
}

async fn sleep_or_cancel(d: Duration, token: &CancellationToken) -> bool {
    tokio::select! {
        _ = token.cancelled() => true,
        _ = tokio::time::sleep(d) => false,
    }
}

pub async fn run(state: AppState, token: CancellationToken, ch: Out) -> AppResult<bool> {
    let mut down = false;
    let mut backoff = MIN_BACKOFF;
    loop {
        if token.is_cancelled() {
            return Ok(true);
        }
        let attempt = if down {
            let st = state.connect().await;
            if st.connected {
                state.client().await
            } else {
                Err(st.error.unwrap_or_else(|| {
                    crate::error::AppError::new(
                        crate::error::ErrorCode::DockerUnavailable,
                        "Docker is not connected",
                    )
                }))
            }
        } else {
            state.client().await
        };
        match attempt {
            Ok(docker) => {
                if down && !send(&ch, status_change(true, true)) {
                    return Ok(true);
                }
                backoff = MIN_BACKOFF;
                match watch(&docker, &token, &ch).await {
                    Watch::Cancelled => return Ok(true),
                    Watch::Disconnected => {
                        down = true;
                        if !send(&ch, status_change(false, false)) {
                            return Ok(true);
                        }
                    }
                }
            }
            Err(_) => {
                if !down {
                    down = true;
                    if !send(&ch, status_change(false, false)) {
                        return Ok(true);
                    }
                }
            }
        }
        if sleep_or_cancel(backoff, &token).await {
            return Ok(true);
        }
        backoff = (backoff * 2).min(MAX_BACKOFF);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(t: EventMessageTypeEnum) -> EventMessage {
        EventMessage {
            typ: Some(t),
            ..Default::default()
        }
    }

    #[test]
    fn coalesces_flags() {
        let mut f = Flags::default();
        assert!(!f.any());
        f.apply(&ev(EventMessageTypeEnum::CONTAINER));
        f.apply(&ev(EventMessageTypeEnum::CONTAINER));
        f.apply(&ev(EventMessageTypeEnum::DAEMON));
        assert_eq!(
            f,
            Flags {
                containers: true,
                ..Flags::default()
            }
        );
        f.apply(&ev(EventMessageTypeEnum::NETWORK));
        let c = f.to_changes();
        assert!(c.containers && c.networks && !c.images && !c.reconnected && c.connected);
    }

    #[test]
    fn status_changes() {
        let down = status_change(false, false);
        assert!(!down.connected && !down.reconnected && !down.containers);
        let up = status_change(true, true);
        assert!(up.connected && up.reconnected && up.images && up.volumes);
    }
}
