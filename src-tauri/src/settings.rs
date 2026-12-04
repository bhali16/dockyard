//! Persisted UI settings (JSON in the app config dir).

use crate::dto::Settings;
use crate::error::{AppError, AppResult};
use std::path::Path;

pub fn load(path: &Path) -> Settings {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> AppResult<()> {
    let io = |e: std::io::Error| AppError::internal(format!("Cannot save settings: {e}"));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let json = serde_json::to_vec_pretty(settings)
        .map_err(|e| AppError::internal(format!("Cannot encode settings: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)
}

/// Validates and normalizes incoming settings.
pub fn validate(mut s: Settings) -> AppResult<Settings> {
    s.socket_path = match s.socket_path.take().map(|p| p.trim().to_string()) {
        None => None,
        Some(p) if p.is_empty() => None,
        Some(p) => {
            let path = p.strip_prefix("unix://").unwrap_or(&p).to_string();
            if !path.starts_with('/') || path.contains('\0') {
                return Err(AppError::invalid("Socket path must be an absolute path"));
            }
            Some(path)
        }
    };
    if s.selected_view.len() > 64 {
        return Err(AppError::invalid("Invalid selected view"));
    }
    s.sidebar_width = s.sidebar_width.clamp(120, 600);
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_path_rules() {
        let mk = |p: Option<&str>| Settings {
            socket_path: p.map(str::to_string),
            ..Settings::default()
        };
        assert!(validate(mk(Some("relative/docker.sock"))).is_err());
        assert_eq!(validate(mk(Some("  "))).unwrap().socket_path, None);
        assert_eq!(
            validate(mk(Some("unix:///run/docker.sock")))
                .unwrap()
                .socket_path
                .as_deref(),
            Some("/run/docker.sock")
        );
    }

    #[test]
    fn roundtrip_and_defaults() {
        let dir = std::env::temp_dir().join(format!("dockyard-test-{}", std::process::id()));
        let file = dir.join("settings.json");
        assert_eq!(load(&file).sidebar_width, 200);
        let s = Settings {
            sidebar_width: 250,
            ..Settings::default()
        };
        save(&file, &s).unwrap();
        assert_eq!(load(&file).sidebar_width, 250);
        let _ = std::fs::remove_dir_all(dir);
    }
}
