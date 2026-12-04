//! Conversions from bollard models to UI DTOs (pure; unit-tested).

use crate::dto as d;
use bollard::models as m;
use serde_json::Value;
use std::collections::HashMap;

pub fn container_state(s: Option<&m::ContainerSummaryStateEnum>) -> d::ContainerState {
    use m::ContainerSummaryStateEnum as S;
    match s {
        Some(S::CREATED) => d::ContainerState::Created,
        Some(S::RUNNING | S::STOPPING) => d::ContainerState::Running,
        Some(S::PAUSED) => d::ContainerState::Paused,
        Some(S::RESTARTING) => d::ContainerState::Restarting,
        Some(S::REMOVING) => d::ContainerState::Removing,
        Some(S::EXITED | S::STOPPED) => d::ContainerState::Exited,
        Some(S::DEAD) => d::ContainerState::Dead,
        Some(S::EMPTY) | None => d::ContainerState::Unknown,
    }
}

/// Docker lists a binding once per host IP family (0.0.0.0 and ::); collapse those.
pub fn map_ports(ports: &[m::PortSummary]) -> Vec<d::PortMapping> {
    use m::PortSummaryTypeEnum as T;
    let mut out: Vec<d::PortMapping> = Vec::new();
    for p in ports {
        let protocol = match p.typ {
            Some(T::UDP) => "udp",
            Some(T::SCTP) => "sctp",
            _ => "tcp",
        };
        let dup = out.iter().any(|o| {
            o.private_port == p.private_port
                && o.public_port == p.public_port
                && o.protocol == protocol
        });
        if !dup {
            out.push(d::PortMapping {
                ip: p.ip.clone().filter(|s| !s.is_empty()),
                private_port: p.private_port,
                public_port: p.public_port,
                protocol: protocol.to_string(),
            });
        }
    }
    out.sort_by(|a, b| {
        (a.private_port, a.public_port, &a.protocol).cmp(&(
            b.private_port,
            b.public_port,
            &b.protocol,
        ))
    });
    out
}

pub fn container_summary(c: &m::ContainerSummary) -> Option<d::ContainerSummary> {
    use m::ContainerSummaryHealthStatusEnum as H;
    let id = c.id.clone()?;
    let labels = c.labels.as_ref();
    let label = |k: &str| {
        labels
            .and_then(|l| l.get(k))
            .filter(|v| !v.is_empty())
            .cloned()
    };
    let health = match c.health.as_ref().and_then(|h| h.status.as_ref()) {
        Some(H::HEALTHY) => Some("healthy"),
        Some(H::UNHEALTHY) => Some("unhealthy"),
        Some(H::STARTING) => Some("starting"),
        _ => None,
    };
    Some(d::ContainerSummary {
        name: c
            .names
            .as_ref()
            .and_then(|n| n.first())
            .map(|n| n.trim_start_matches('/').to_string())
            .unwrap_or_else(|| id.chars().take(12).collect()),
        id,
        image: c.image.clone().unwrap_or_default(),
        image_id: c.image_id.clone().unwrap_or_default(),
        command: c.command.clone().unwrap_or_default(),
        state: container_state(c.state.as_ref()),
        status: c.status.clone().unwrap_or_default(),
        health: health.map(str::to_string),
        ports: map_ports(c.ports.as_deref().unwrap_or_default()),
        created: c.created.unwrap_or_default(),
        compose_project: label(super::compose::LABEL_PROJECT),
        compose_service: label(super::compose::LABEL_SERVICE),
    })
}

/// Dangling = untagged (no tags, or only `<none>:<none>`).
pub fn is_dangling(repo_tags: &[String]) -> bool {
    repo_tags.iter().all(|t| t == "<none>:<none>")
}

pub fn platform_string(
    os: Option<&str>,
    arch: Option<&str>,
    variant: Option<&str>,
) -> Option<String> {
    let (os, arch) = (
        os.filter(|s| !s.is_empty())?,
        arch.filter(|s| !s.is_empty())?,
    );
    Some(match variant.filter(|s| !s.is_empty()) {
        Some(v) => format!("{os}/{arch}/{v}"),
        None => format!("{os}/{arch}"),
    })
}

pub fn image_summary(i: &m::ImageSummary, platform: Option<String>) -> d::ImageSummary {
    let repo_tags: Vec<String> = i
        .repo_tags
        .iter()
        .filter(|t| *t != "<none>:<none>")
        .cloned()
        .collect();
    d::ImageSummary {
        id: i.id.clone(),
        dangling: is_dangling(&i.repo_tags),
        repo_tags,
        size: i.size,
        created: i.created,
        containers: i.containers,
        platform,
    }
}

/// 64 hex chars and not a Compose-managed volume.
pub fn is_anonymous_volume(name: &str, labels: &HashMap<String, String>) -> bool {
    name.len() == 64
        && name.chars().all(|c| c.is_ascii_hexdigit())
        && !labels.contains_key(super::compose::LABEL_PROJECT)
}

fn scope_str(s: Option<&m::VolumeScopeEnum>) -> &'static str {
    match s {
        Some(m::VolumeScopeEnum::GLOBAL) => "global",
        _ => "local",
    }
}

/// `used_by`: container names mounting each volume; `sizes`: volume name -> bytes (from df).
pub fn volume_summaries(
    volumes: &[m::Volume],
    containers: &[m::ContainerSummary],
    sizes: &HashMap<String, i64>,
) -> Vec<d::VolumeSummary> {
    let mut used: HashMap<&str, Vec<String>> = HashMap::new();
    for c in containers {
        let cname = c
            .names
            .as_ref()
            .and_then(|n| n.first())
            .map(|n| n.trim_start_matches('/').to_string())
            .or_else(|| c.id.clone())
            .unwrap_or_default();
        for mp in c.mounts.iter().flatten() {
            if mp.typ.as_deref() == Some("volume")
                && let Some(n) = mp.name.as_deref()
            {
                let list = used.entry(n).or_default();
                if !list.contains(&cname) {
                    list.push(cname.clone());
                }
            }
        }
    }
    let mut out: Vec<d::VolumeSummary> = volumes
        .iter()
        .map(|v| d::VolumeSummary {
            name: v.name.clone(),
            driver: v.driver.clone(),
            mountpoint: v.mountpoint.clone(),
            created_at: v.created_at.clone(),
            scope: scope_str(v.scope.as_ref()).to_string(),
            anonymous: is_anonymous_volume(&v.name, &v.labels),
            used_by: used.get(v.name.as_str()).cloned().unwrap_or_default(),
            size: sizes.get(&v.name).copied().filter(|s| *s >= 0),
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Extracts `name -> size` from verbose `/system/df` volume items.
pub fn volume_sizes_from_df(items: &[Value]) -> HashMap<String, i64> {
    items
        .iter()
        .filter_map(|v| {
            let name = v.get("Name")?.as_str()?.to_string();
            let size = v
                .pointer("/UsageData/Size")
                .or_else(|| v.get("Size"))?
                .as_i64()?;
            Some((name, size))
        })
        .collect()
}

pub const BUILTIN_NETWORKS: [&str; 3] = ["bridge", "host", "none"];

pub fn network_containers(n: &m::NetworkInspect) -> Vec<d::NetworkContainer> {
    let mut v: Vec<d::NetworkContainer> = n
        .containers
        .iter()
        .flatten()
        .map(|(id, e)| d::NetworkContainer {
            id: id.clone(),
            name: e.name.clone().unwrap_or_default(),
            ipv4: e
                .ipv4_address
                .as_deref()
                .map(|a| a.split('/').next().unwrap_or(a).to_string())
                .filter(|a| !a.is_empty()),
        })
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

pub fn network_summary(n: &m::Network, containers: Vec<d::NetworkContainer>) -> d::NetworkSummary {
    let name = n.name.clone().unwrap_or_default();
    d::NetworkSummary {
        id: n.id.clone().unwrap_or_default(),
        builtin: BUILTIN_NETWORKS.contains(&name.as_str()),
        name,
        driver: n.driver.clone().unwrap_or_default(),
        scope: n.scope.clone().unwrap_or_default(),
        internal: n.internal.unwrap_or(false),
        subnets: n
            .ipam
            .as_ref()
            .and_then(|i| i.config.as_ref())
            .into_iter()
            .flatten()
            .filter_map(|c| c.subnet.clone())
            .collect(),
        containers,
        created: n.created.clone(),
    }
}

/// Replace `KEY=value` with `KEY=••••••` in `Config.Env`.
pub fn redact_env(v: &mut Value) {
    if let Some(Value::Array(env)) = v.pointer_mut("/Config/Env") {
        for e in env.iter_mut() {
            if let Some(s) = e.as_str() {
                let key = s.split('=').next().unwrap_or(s);
                *e = Value::String(format!("{key}=••••••"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use m::ContainerSummaryStateEnum as S;

    #[test]
    fn state_parsing() {
        assert_eq!(
            container_state(Some(&S::RUNNING)),
            d::ContainerState::Running
        );
        assert_eq!(container_state(Some(&S::EXITED)), d::ContainerState::Exited);
        assert_eq!(
            container_state(Some(&S::CREATED)),
            d::ContainerState::Created
        );
        assert_eq!(container_state(Some(&S::PAUSED)), d::ContainerState::Paused);
        assert_eq!(container_state(Some(&S::DEAD)), d::ContainerState::Dead);
        assert_eq!(container_state(Some(&S::EMPTY)), d::ContainerState::Unknown);
        assert_eq!(container_state(None), d::ContainerState::Unknown);
    }

    fn port(
        ip: &str,
        private: u16,
        public: Option<u16>,
        t: m::PortSummaryTypeEnum,
    ) -> m::PortSummary {
        m::PortSummary {
            ip: Some(ip.into()),
            private_port: private,
            public_port: public,
            typ: Some(t),
        }
    }

    #[test]
    fn port_mapping_dedupes_ip_families() {
        use m::PortSummaryTypeEnum as T;
        let ports = vec![
            port("0.0.0.0", 80, Some(8080), T::TCP),
            port("::", 80, Some(8080), T::TCP),
            port("", 53, None, T::UDP),
            port("0.0.0.0", 443, Some(8443), T::TCP),
        ];
        let out = map_ports(&ports);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].private_port, 53);
        assert_eq!(out[0].protocol, "udp");
        assert_eq!(out[0].ip, None);
        assert_eq!(out[1].public_port, Some(8080));
    }

    #[test]
    fn container_summary_basics() {
        let c = m::ContainerSummary {
            id: Some("abcdef".into()),
            names: Some(vec!["/web".into()]),
            state: Some(S::RUNNING),
            health: Some(m::ContainerSummaryHealth {
                status: Some(m::ContainerSummaryHealthStatusEnum::HEALTHY),
                failing_streak: None,
            }),
            ..Default::default()
        };
        let s = container_summary(&c).unwrap();
        assert_eq!(s.name, "web");
        assert_eq!(s.health.as_deref(), Some("healthy"));
        assert!(container_summary(&m::ContainerSummary::default()).is_none());
    }

    #[test]
    fn dangling_detection() {
        assert!(is_dangling(&[]));
        assert!(is_dangling(&["<none>:<none>".into()]));
        assert!(!is_dangling(&["nginx:latest".into()]));
        assert!(!is_dangling(&["<none>:<none>".into(), "a:b".into()]));
    }

    #[test]
    fn platform() {
        assert_eq!(
            platform_string(Some("linux"), Some("arm64"), Some("v8")).as_deref(),
            Some("linux/arm64/v8")
        );
        assert_eq!(
            platform_string(Some("linux"), Some("amd64"), Some("")).as_deref(),
            Some("linux/amd64")
        );
        assert_eq!(platform_string(None, Some("x"), None), None);
    }

    #[test]
    fn anonymous_volumes() {
        let hex = "a".repeat(64);
        let none = HashMap::new();
        assert!(is_anonymous_volume(&hex, &none));
        assert!(!is_anonymous_volume("pgdata", &none));
        assert!(!is_anonymous_volume(&"g".repeat(64), &none));
        let compose: HashMap<_, _> = [(
            super::super::compose::LABEL_PROJECT.to_string(),
            "x".to_string(),
        )]
        .into();
        assert!(!is_anonymous_volume(&hex, &compose));
    }

    #[test]
    fn volume_usage() {
        let vols = vec![m::Volume {
            name: "data".into(),
            ..Default::default()
        }];
        let ctr = m::ContainerSummary {
            id: Some("1".into()),
            names: Some(vec!["/db".into()]),
            mounts: Some(vec![m::MountPoint {
                typ: Some("volume".to_string()),
                name: Some("data".into()),
                ..Default::default()
            }]),
            ..Default::default()
        };
        let sizes: HashMap<_, _> = [("data".to_string(), 42i64)].into();
        let out = volume_summaries(&vols, &[ctr], &sizes);
        assert_eq!(out[0].used_by, vec!["db"]);
        assert_eq!(out[0].size, Some(42));
        let out = volume_summaries(&vols, &[], &HashMap::new());
        assert!(out[0].used_by.is_empty());
        assert_eq!(out[0].size, None);
    }

    #[test]
    fn df_sizes() {
        let items = vec![
            serde_json::json!({"Name": "a", "UsageData": {"Size": 10, "RefCount": 1}}),
            serde_json::json!({"Name": "b", "Size": 5}),
            serde_json::json!({"x": 1}),
        ];
        let s = volume_sizes_from_df(&items);
        assert_eq!(s.get("a"), Some(&10));
        assert_eq!(s.get("b"), Some(&5));
        assert_eq!(s.len(), 2);
    }

    #[test]
    fn env_redaction() {
        let mut v = serde_json::json!({"Config": {"Env": ["A=secret", "B=x=y", "PATH=/bin"]}});
        redact_env(&mut v);
        assert_eq!(v["Config"]["Env"][0], "A=••••••");
        assert_eq!(v["Config"]["Env"][1], "B=••••••");
        assert!(!v.to_string().contains("secret"));
        let mut none = serde_json::json!({});
        redact_env(&mut none);
    }

    #[test]
    fn network_mapping() {
        let n = m::Network {
            name: Some("bridge".into()),
            id: Some("x".into()),
            ..Default::default()
        };
        assert!(network_summary(&n, vec![]).builtin);
        let ins = m::NetworkInspect {
            containers: Some(
                [(
                    "c1".to_string(),
                    m::EndpointResource {
                        name: Some("web".into()),
                        ipv4_address: Some("172.17.0.2/16".into()),
                        ..Default::default()
                    },
                )]
                .into(),
            ),
            ..Default::default()
        };
        let c = network_containers(&ins);
        assert_eq!(c[0].ipv4.as_deref(), Some("172.17.0.2"));
        assert_eq!(c[0].name, "web");
    }
}
