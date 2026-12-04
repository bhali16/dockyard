//! Compose project grouping from container labels (pure; unit-tested).

use crate::dto::{ComposeProject, ComposeService};
use bollard::models::{ContainerSummary, ContainerSummaryStateEnum};
use std::collections::BTreeMap;

pub const LABEL_PROJECT: &str = "com.docker.compose.project";
pub const LABEL_SERVICE: &str = "com.docker.compose.service";
pub const LABEL_WORKDIR: &str = "com.docker.compose.project.working_dir";
pub const LABEL_CONFIG: &str = "com.docker.compose.project.config_files";

#[derive(Debug, Clone)]
pub struct ComposeInput {
    pub id: String,
    pub running: bool,
    pub project: String,
    pub service: Option<String>,
    pub working_dir: Option<String>,
    /// Comma-separated list, as stored in the label.
    pub config_files: Option<String>,
}

/// None when the container is not part of a Compose project.
pub fn input_from_summary(c: &ContainerSummary) -> Option<ComposeInput> {
    let labels = c.labels.as_ref()?;
    let project = labels.get(LABEL_PROJECT).filter(|p| !p.is_empty())?.clone();
    Some(ComposeInput {
        id: c.id.clone()?,
        running: matches!(c.state, Some(ContainerSummaryStateEnum::RUNNING)),
        project,
        service: labels.get(LABEL_SERVICE).cloned(),
        working_dir: labels.get(LABEL_WORKDIR).filter(|s| !s.is_empty()).cloned(),
        config_files: labels.get(LABEL_CONFIG).cloned(),
    })
}

pub fn split_config_files(label: &str) -> Vec<String> {
    label
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

#[derive(Default)]
struct ProjectAcc {
    working_dir: Option<String>,
    config_files: Vec<String>,
    services: BTreeMap<String, (Vec<String>, u32)>,
    running: u32,
    total: u32,
}

pub fn group(
    inputs: &[ComposeInput],
    dir_accessible: impl Fn(&str) -> bool,
) -> Vec<ComposeProject> {
    let mut projects: BTreeMap<&str, ProjectAcc> = BTreeMap::new();
    for i in inputs {
        let p = projects.entry(i.project.as_str()).or_default();
        if p.working_dir.is_none() {
            p.working_dir = i.working_dir.clone();
        }
        if p.config_files.is_empty()
            && let Some(cf) = &i.config_files
        {
            p.config_files = split_config_files(cf);
        }
        let svc = i.service.clone().unwrap_or_else(|| "(none)".into());
        let entry = p.services.entry(svc).or_default();
        entry.0.push(i.id.clone());
        p.total += 1;
        if i.running {
            entry.1 += 1;
            p.running += 1;
        }
    }
    projects
        .into_iter()
        .map(|(name, p)| ComposeProject {
            name: name.to_string(),
            dir_accessible: p.working_dir.as_deref().is_some_and(&dir_accessible),
            working_dir: p.working_dir,
            config_files: p.config_files,
            services: p
                .services
                .into_iter()
                .map(|(name, (ids, running))| ComposeService {
                    name,
                    total: ids.len() as u32,
                    container_ids: ids,
                    running,
                })
                .collect(),
            running: p.running,
            total: p.total,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inp(id: &str, project: &str, service: &str, running: bool) -> ComposeInput {
        ComposeInput {
            id: id.into(),
            running,
            project: project.into(),
            service: Some(service.into()),
            working_dir: Some("/srv/app".into()),
            config_files: Some("/srv/app/a.yml, /srv/app/b.yml".into()),
        }
    }

    #[test]
    fn groups_by_project_and_service() {
        let v = vec![
            inp("1", "web", "api", true),
            inp("2", "web", "api", false),
            inp("3", "web", "db", true),
            inp("4", "blog", "wp", false),
        ];
        let g = group(&v, |d| d == "/srv/app");
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].name, "blog");
        assert_eq!((g[0].running, g[0].total), (0, 1));
        let web = &g[1];
        assert_eq!((web.running, web.total), (2, 3));
        assert_eq!(web.services.len(), 2);
        assert_eq!(web.services[0].name, "api");
        assert_eq!((web.services[0].running, web.services[0].total), (1, 2));
        assert_eq!(web.config_files, vec!["/srv/app/a.yml", "/srv/app/b.yml"]);
        assert!(web.dir_accessible);
    }

    #[test]
    fn inaccessible_or_missing_dir() {
        let mut one = inp("1", "p", "s", true);
        assert!(!group(&[one.clone()], |_| false)[0].dir_accessible);
        one.working_dir = None;
        assert!(!group(&[one], |_| true)[0].dir_accessible);
    }

    #[test]
    fn labels_to_input() {
        let mut c = ContainerSummary {
            id: Some("abc".into()),
            state: Some(ContainerSummaryStateEnum::RUNNING),
            ..Default::default()
        };
        assert!(input_from_summary(&c).is_none());
        c.labels = Some([(LABEL_PROJECT.to_string(), "demo".to_string())].into());
        let i = input_from_summary(&c).unwrap();
        assert_eq!(i.project, "demo");
        assert!(i.running);
    }
}
