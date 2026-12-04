//! Input validation. Every frontend-supplied value passes through here.

use crate::dto::{CreateContainerRequest, MountKind, PortBinding};
use crate::error::{AppError, AppResult};
use std::net::IpAddr;
use std::path::Path;

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')
}

/// Docker object name / hex id: `[a-zA-Z0-9][a-zA-Z0-9_.-]*`, at most 128 chars.
pub fn name(kind: &str, s: &str) -> AppResult<()> {
    let mut chars = s.chars();
    let ok = s.len() <= 128
        && chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(is_name_char);
    if ok {
        Ok(())
    } else {
        Err(AppError::invalid(format!("Invalid {kind}: {s:?}")))
    }
}

/// Container/network/volume reference (id or name).
pub fn resource_id(s: &str) -> AppResult<()> {
    name("identifier", s)
}

/// Image reference: `repo[:tag]`, `repo@sha256:..`, registry host with port, or `sha256:<id>`.
pub fn image_ref(s: &str) -> AppResult<()> {
    let ok = !s.is_empty()
        && s.len() <= 255
        && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '/' | ':' | '@'));
    if ok {
        Ok(())
    } else {
        Err(AppError::invalid(format!("Invalid image reference: {s:?}")))
    }
}

/// Repository part for tagging (no tag / digest).
pub fn repo(s: &str) -> AppResult<()> {
    image_ref(s)?;
    if s.contains('@') || s.rsplit('/').next().is_some_and(|l| l.contains(':')) {
        // A ':' in the last path component would be a tag; host:port/ is fine.
        return Err(AppError::invalid("Repository must not include a tag"));
    }
    Ok(())
}

pub fn tag(s: &str) -> AppResult<()> {
    let mut chars = s.chars();
    let ok = s.len() <= 128
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        && chars.all(is_name_char);
    if ok {
        Ok(())
    } else {
        Err(AppError::invalid(format!("Invalid tag: {s:?}")))
    }
}

pub fn port(p: u16) -> AppResult<()> {
    if p == 0 {
        Err(AppError::invalid("Port must be between 1 and 65535"))
    } else {
        Ok(())
    }
}

pub fn env_entry(e: &str) -> AppResult<()> {
    match e.split_once('=') {
        Some((k, _)) if !k.is_empty() && !k.chars().any(|c| c.is_whitespace() || c == '\0') => {
            if e.contains('\0') {
                Err(AppError::invalid("Environment value contains NUL"))
            } else {
                Ok(())
            }
        }
        _ => Err(AppError::invalid(
            "Environment entries must look like KEY=VALUE",
        )),
    }
}

pub fn absolute_path(what: &str, p: &str) -> AppResult<()> {
    if p.starts_with('/') && !p.contains('\0') {
        Ok(())
    } else {
        Err(AppError::invalid(format!(
            "{what} must be an absolute path"
        )))
    }
}

pub fn port_binding(b: &PortBinding) -> AppResult<()> {
    port(b.host_port)?;
    port(b.container_port)?;
    if !matches!(b.protocol.as_str(), "tcp" | "udp") {
        return Err(AppError::invalid("Protocol must be tcp or udp"));
    }
    if let Some(ip) = b.host_ip.as_deref().filter(|s| !s.is_empty())
        && ip.parse::<IpAddr>().is_err()
    {
        return Err(AppError::invalid(format!("Invalid host IP: {ip:?}")));
    }
    Ok(())
}

pub fn create_container(r: &CreateContainerRequest) -> AppResult<()> {
    image_ref(&r.image)?;
    if let Some(n) = r.name.as_deref().filter(|n| !n.is_empty()) {
        name("container name", n)?;
    }
    r.env.iter().try_for_each(|e| env_entry(e))?;
    r.ports.iter().try_for_each(port_binding)?;
    for m in &r.mounts {
        absolute_path("Mount target", &m.target)?;
        match m.kind {
            MountKind::Bind => absolute_path("Bind mount source", &m.source)?,
            MountKind::Volume => name("volume name", &m.source)?,
        }
    }
    if let Some(cmd) = &r.command
        && cmd.iter().any(|a| a.contains('\0'))
    {
        return Err(AppError::invalid("Command contains NUL"));
    }
    Ok(())
}

/// Docker subnet in CIDR form, e.g. `172.30.0.0/16`.
pub fn cidr(s: &str) -> AppResult<()> {
    let bad = || AppError::invalid(format!("Invalid subnet: {s:?}"));
    let (ip, prefix) = s.split_once('/').ok_or_else(bad)?;
    let ip: IpAddr = ip.parse().map_err(|_| bad())?;
    let prefix: u8 = prefix.parse().map_err(|_| bad())?;
    let max = if ip.is_ipv4() { 32 } else { 128 };
    if prefix > max {
        return Err(bad());
    }
    Ok(())
}

pub fn directory(what: &str, p: &str) -> AppResult<()> {
    absolute_path(what, p)?;
    if Path::new(p).is_dir() {
        Ok(())
    } else {
        Err(AppError::invalid(format!(
            "{what} is not an existing directory"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::MountSpec;

    #[test]
    fn names() {
        assert!(name("x", "web-1").is_ok());
        assert!(name("x", "a1b2c3d4e5f6").is_ok());
        assert!(name("x", "_bad").is_err());
        assert!(name("x", "-rm").is_err());
        assert!(name("x", "a b").is_err());
        assert!(name("x", "").is_err());
        assert!(name("x", &"a".repeat(129)).is_err());
        assert!(resource_id("../etc").is_err());
    }

    #[test]
    fn images() {
        assert!(image_ref("nginx").is_ok());
        assert!(image_ref("ghcr.io/foo/bar:1.2").is_ok());
        assert!(image_ref("localhost:5000/a/b@sha256:abcd").is_ok());
        assert!(image_ref("sha256:0123abcd").is_ok());
        assert!(image_ref("--privileged").is_err());
        assert!(image_ref("a b").is_err());
        assert!(image_ref("a;b").is_err());
        assert!(repo("localhost:5000/app").is_ok());
        assert!(repo("app:1").is_err());
        assert!(tag("v1.2-rc").is_ok());
        assert!(tag("-x").is_err());
    }

    #[test]
    fn ports_env_paths() {
        assert!(port(0).is_err());
        assert!(port(65535).is_ok());
        assert!(env_entry("A=b").is_ok());
        assert!(env_entry("A=").is_ok());
        assert!(env_entry("=b").is_err());
        assert!(env_entry("AB").is_err());
        assert!(absolute_path("p", "/x").is_ok());
        assert!(absolute_path("p", "x").is_err());
        assert!(cidr("10.0.0.0/8").is_ok());
        assert!(cidr("10.0.0.0/33").is_err());
        assert!(cidr("nope").is_err());
        assert!(directory("d", "/definitely/not/here").is_err());
        assert!(directory("d", "/tmp").is_ok());
    }

    #[test]
    fn create_request() {
        let mut r = CreateContainerRequest {
            image: "nginx".into(),
            name: Some("web".into()),
            env: vec!["A=1".into()],
            ports: vec![PortBinding {
                host_ip: Some("127.0.0.1".into()),
                host_port: 8080,
                container_port: 80,
                protocol: "tcp".into(),
            }],
            mounts: vec![MountSpec {
                kind: MountKind::Volume,
                source: "data".into(),
                target: "/data".into(),
                read_only: false,
            }],
            command: None,
            start: true,
        };
        assert!(create_container(&r).is_ok());
        r.mounts[0].target = "data".into();
        assert!(create_container(&r).is_err());
        r.mounts[0].target = "/data".into();
        r.ports[0].protocol = "icmp".into();
        assert!(create_container(&r).is_err());
    }
}
