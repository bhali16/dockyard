use crate::dto::{StatsSample, StreamEvent};
use crate::error::AppResult;
use bollard::Docker;
use bollard::models::ContainerStatsResponse;
use bollard::query_parameters::StatsOptionsBuilder;
use futures_util::StreamExt;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

/// docker-cli style: cpu delta / system delta * online cpus * 100.
pub fn cpu_percent(s: &ContainerStatsResponse) -> f64 {
    let (Some(cpu), Some(pre)) = (s.cpu_stats.as_ref(), s.precpu_stats.as_ref()) else {
        return 0.0;
    };
    let total = |c: &bollard::models::ContainerCpuStats| {
        c.cpu_usage
            .as_ref()
            .and_then(|u| u.total_usage)
            .unwrap_or(0)
    };
    let cpu_delta = total(cpu).saturating_sub(total(pre)) as f64;
    let sys_delta = cpu
        .system_cpu_usage
        .unwrap_or(0)
        .saturating_sub(pre.system_cpu_usage.unwrap_or(0)) as f64;
    let online = cpu
        .online_cpus
        .filter(|n| *n > 0)
        .or_else(|| {
            cpu.cpu_usage
                .as_ref()
                .and_then(|u| u.percpu_usage.as_ref())
                .map(|p| p.len() as u32)
        })
        .unwrap_or(1) as f64;
    if cpu_delta > 0.0 && sys_delta > 0.0 {
        cpu_delta / sys_delta * online * 100.0
    } else {
        0.0
    }
}

/// Usage minus page cache (`total_inactive_file` on cgroup v1, `inactive_file` on v2).
pub fn mem_usage(s: &ContainerStatsResponse) -> (u64, u64) {
    let Some(mem) = s.memory_stats.as_ref() else {
        return (0, 0);
    };
    let usage = mem.usage.unwrap_or(0);
    let cache = mem.stats.as_ref().and_then(|st| {
        st.get("total_inactive_file")
            .or_else(|| st.get("inactive_file"))
            .copied()
    });
    let used = match cache {
        Some(c) if c < usage => usage - c,
        _ => usage,
    };
    (used, mem.limit.unwrap_or(0))
}

pub fn compute_sample(s: &ContainerStatsResponse) -> StatsSample {
    let (mem_usage, mem_limit) = mem_usage(s);
    let (net_rx, net_tx) =
        s.networks
            .iter()
            .flat_map(|n| n.values())
            .fold((0u64, 0u64), |(rx, tx), n| {
                (
                    rx.saturating_add(n.rx_bytes.unwrap_or(0)),
                    tx.saturating_add(n.tx_bytes.unwrap_or(0)),
                )
            });
    let (mut blk_read, mut blk_write) = (0u64, 0u64);
    for e in s
        .blkio_stats
        .as_ref()
        .and_then(|b| b.io_service_bytes_recursive.as_ref())
        .into_iter()
        .flatten()
    {
        let v = e.value.unwrap_or(0);
        match e.op.as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("read") => blk_read = blk_read.saturating_add(v),
            Some("write") => blk_write = blk_write.saturating_add(v),
            _ => {}
        }
    }
    StatsSample {
        cpu_percent: cpu_percent(s),
        mem_usage,
        mem_limit,
        net_rx,
        net_tx,
        blk_read,
        blk_write,
        pids: s.pids_stats.as_ref().and_then(|p| p.current).unwrap_or(0),
    }
}

pub async fn run(
    docker: Docker,
    id: String,
    token: CancellationToken,
    ch: Channel<StreamEvent<StatsSample>>,
) -> AppResult<bool> {
    let options = StatsOptionsBuilder::new().stream(true).build();
    let mut stream = docker.stats(&id, Some(options));
    let mut last: Option<Instant> = None;
    loop {
        tokio::select! {
            _ = token.cancelled() => return Ok(true),
            item = stream.next() => match item {
                Some(Ok(s)) => {
                    if last.is_some_and(|t| t.elapsed() < Duration::from_millis(900)) {
                        continue;
                    }
                    last = Some(Instant::now());
                    if ch.send(StreamEvent::Data { data: compute_sample(&s) }).is_err() {
                        return Ok(true);
                    }
                }
                Some(Err(e)) => return Err(e.into()),
                None => return Ok(false),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bollard::models::*;
    use std::collections::HashMap;

    fn cpu(total: u64, sys: u64, online: Option<u32>) -> ContainerCpuStats {
        ContainerCpuStats {
            cpu_usage: Some(ContainerCpuUsage {
                total_usage: Some(total),
                ..Default::default()
            }),
            system_cpu_usage: Some(sys),
            online_cpus: online,
            ..Default::default()
        }
    }

    #[test]
    fn cpu_calc() {
        let s = ContainerStatsResponse {
            precpu_stats: Some(cpu(100, 1000, Some(4))),
            cpu_stats: Some(cpu(150, 1200, Some(4))),
            ..Default::default()
        };
        // 50/200 * 4 * 100
        assert!((cpu_percent(&s) - 100.0).abs() < 1e-9);
        let zero = ContainerStatsResponse {
            precpu_stats: Some(cpu(0, 0, Some(4))),
            cpu_stats: Some(cpu(0, 0, Some(4))),
            ..Default::default()
        };
        assert_eq!(cpu_percent(&zero), 0.0);
        assert_eq!(cpu_percent(&ContainerStatsResponse::default()), 0.0);
    }

    #[test]
    fn memory_minus_cache() {
        let mk = |key: &str| ContainerStatsResponse {
            memory_stats: Some(ContainerMemoryStats {
                usage: Some(1000),
                limit: Some(4000),
                stats: Some(HashMap::from([(key.to_string(), 300u64)])),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(mem_usage(&mk("inactive_file")), (700, 4000));
        assert_eq!(mem_usage(&mk("total_inactive_file")), (700, 4000));
        assert_eq!(mem_usage(&mk("other")), (1000, 4000));
    }

    #[test]
    fn sums_net_and_blkio() {
        let net = |rx, tx| ContainerNetworkStats {
            rx_bytes: Some(rx),
            tx_bytes: Some(tx),
            ..Default::default()
        };
        let entry = |op: &str, v| ContainerBlkioStatEntry {
            op: Some(op.into()),
            value: Some(v),
            ..Default::default()
        };
        let s = ContainerStatsResponse {
            networks: Some(HashMap::from([
                ("eth0".to_string(), net(10, 1)),
                ("eth1".to_string(), net(5, 2)),
            ])),
            blkio_stats: Some(ContainerBlkioStats {
                io_service_bytes_recursive: Some(vec![
                    entry("read", 4),
                    entry("Write", 6),
                    entry("write", 1),
                    entry("total", 99),
                ]),
                ..Default::default()
            }),
            pids_stats: Some(ContainerPidsStats {
                current: Some(3),
                limit: None,
            }),
            ..Default::default()
        };
        let c = compute_sample(&s);
        assert_eq!((c.net_rx, c.net_tx), (15, 3));
        assert_eq!((c.blk_read, c.blk_write), (4, 7));
        assert_eq!(c.pids, 3);
    }
}
