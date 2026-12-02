//! Merging a scan's findings into the Catalog (docs/spec.md §4.3–§4.4).
//!
//! Pure with respect to the Catalog: takes the old one and returns a new one.
//! It only reads the disk (folder existence, READMEs).

use std::collections::HashSet;
use std::path::Path;

use chrono::{DateTime, Utc};

use super::discover::{FoundRepo, path_key};
use super::readme::description_for;
use crate::catalog::model::new_project_id;
use crate::catalog::{Catalog, Origin, Project};
use crate::status::ProjectStatus;

/// The Catalog after a scan: existing Projects refreshed, newly found repos added.
pub fn reconcile(catalog: &Catalog, found: &[FoundRepo], now: DateTime<Utc>) -> Catalog {
    let known: HashSet<String> = catalog.projects.iter().map(|p| path_key(&p.path)).collect();
    let ignored: HashSet<String> = catalog.ignored_paths.iter().map(|p| path_key(p)).collect();

    let refreshed = catalog.projects.iter().map(|p| refresh(p, now));
    let added = found
        .iter()
        .filter(|repo| {
            let key = path_key(&repo.path);
            !known.contains(&key) && !ignored.contains(&key)
        })
        .map(|repo| new_discovered(repo, now));

    let mut projects: Vec<Project> = refreshed.chain(added).collect();
    // Same canonical order as the saved file, so memory and disk compare equal.
    projects.sort_by(|a, b| a.id.cmp(&b.id));
    Catalog {
        projects,
        ..catalog.clone()
    }
}

/// Re-checks a known Project: the Missing flag, and the README description unless the owner edited it.
fn refresh(project: &Project, now: DateTime<Utc>) -> Project {
    let exists = project.path.is_dir();
    let description = if exists && !project.description_edited {
        description_for(&project.path, &project.name)
    } else {
        project.description.clone()
    };
    Project {
        missing: !exists,
        missing_since: match (exists, project.missing_since) {
            (true, _) => None,
            (false, Some(since)) => Some(since),
            (false, None) => Some(now),
        },
        description,
        ..project.clone()
    }
}

fn new_discovered(repo: &FoundRepo, now: DateTime<Utc>) -> Project {
    let name = folder_name(&repo.path);
    Project {
        id: new_project_id(),
        description: description_for(&repo.path, &name),
        path: repo.path.clone(),
        name,
        origin: Origin::Discovered,
        scan_root_id: Some(repo.scan_root_id.clone()),
        // Replaced by `initial_status` once Last Activity is known (see scan::apply_derived).
        status: ProjectStatus::Active,
        tags: Vec::new(),
        description_edited: false,
        suggestion_dismissed_at: None,
        status_edited: false,
        missing: false,
        missing_since: None,
        last_activity: None,
        added_at: now,
    }
}

pub(crate) fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn now() -> DateTime<Utc> {
        "2026-12-01T12:00:00Z".parse().unwrap()
    }

    fn repo_dir(root: &Path, name: &str, readme: Option<&str>) -> PathBuf {
        let dir = root.join(name);
        fs::create_dir_all(dir.join(".git")).unwrap();
        if let Some(text) = readme {
            fs::write(dir.join("README.md"), text).unwrap();
        }
        dir
    }

    fn found(path: &Path) -> FoundRepo {
        FoundRepo {
            path: path.to_path_buf(),
            scan_root_id: "sr_1".into(),
        }
    }

    fn empty() -> Catalog {
        Catalog::with_scan_roots(Vec::new())
    }

    #[test]
    fn adds_new_repos_with_name_and_readme_description() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = repo_dir(
            tmp.path(),
            "brainscans",
            Some("# Brain MRI Tumor Detection\n"),
        );

        let out = reconcile(&empty(), &[found(&dir)], now());

        let p = &out.projects[0];
        assert_eq!(p.name, "brainscans");
        assert_eq!(p.description, "Brain MRI Tumor Detection");
        assert_eq!(p.origin, Origin::Discovered);
        assert_eq!(p.scan_root_id.as_deref(), Some("sr_1"));
        assert_eq!(p.status, ProjectStatus::Active);
        assert_eq!(p.added_at, now());
    }

    #[test]
    fn rescanning_creates_no_duplicates_and_keeps_owner_data() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = repo_dir(tmp.path(), "f1_project", None);
        let first = reconcile(&empty(), &[found(&dir)], now());
        let mut edited = first.clone();
        edited.projects[0].status = ProjectStatus::Done;
        edited.projects[0].tags = vec!["data".into()];

        // Same folder reported with different case and a trailing slash.
        let again = FoundRepo {
            path: PathBuf::from(format!("{}\\", dir.display()).to_uppercase()),
            scan_root_id: "sr_1".into(),
        };
        let second = reconcile(&edited, &[again], now());

        assert_eq!(second.projects.len(), 1);
        assert_eq!(second.projects[0].status, ProjectStatus::Done);
        assert_eq!(second.projects[0].tags, vec!["data".to_string()]);
        assert_eq!(second.projects[0].id, first.projects[0].id);
    }

    #[test]
    fn ignored_paths_are_not_re_added() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = repo_dir(tmp.path(), "scratch", None);
        let catalog = Catalog {
            ignored_paths: vec![dir.clone()],
            ..empty()
        };

        let out = reconcile(&catalog, &[found(&dir)], now());

        assert!(out.projects.is_empty());
    }

    #[test]
    fn vanished_folder_is_flagged_missing_and_keeps_its_data() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = repo_dir(tmp.path(), "old_portfolio", Some("# Personal site\n"));
        let mut catalog = reconcile(&empty(), &[found(&dir)], now());
        catalog.projects[0].tags = vec!["web".into()];
        fs::remove_dir_all(&dir).unwrap();

        let later: DateTime<Utc> = "2026-12-05T00:00:00Z".parse().unwrap();
        let once = reconcile(&catalog, &[], now());
        let twice = reconcile(&once, &[], later);

        let p = &twice.projects[0];
        assert!(p.missing);
        assert_eq!(
            p.missing_since,
            Some(now()),
            "missingSince keeps the first time it was seen missing"
        );
        assert_eq!(p.tags, vec!["web".to_string()]);
        assert_eq!(p.description, "Personal site");
    }

    #[test]
    fn missing_flag_clears_when_the_folder_returns() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = repo_dir(tmp.path(), "scroll", None);
        let catalog = reconcile(&empty(), &[found(&dir)], now());
        fs::remove_dir_all(&dir).unwrap();
        let gone = reconcile(&catalog, &[], now());
        repo_dir(tmp.path(), "scroll", None);

        let back = reconcile(&gone, &[], now());

        assert!(!back.projects[0].missing);
        assert_eq!(back.projects[0].missing_since, None);
    }

    #[test]
    fn readme_changes_update_the_description_until_the_owner_edits_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = repo_dir(tmp.path(), "minspend", Some("Old line\n"));
        let catalog = reconcile(&empty(), &[found(&dir)], now());
        fs::write(dir.join("README.md"), "New line\n").unwrap();

        let updated = reconcile(&catalog, &[], now());
        assert_eq!(updated.projects[0].description, "New line");

        let mut edited = updated.clone();
        edited.projects[0].description = "Mine".into();
        edited.projects[0].description_edited = true;
        fs::write(dir.join("README.md"), "Newest line\n").unwrap();

        let kept = reconcile(&edited, &[], now());
        assert_eq!(kept.projects[0].description, "Mine");
    }

    #[test]
    fn unchanged_disk_gives_an_equal_catalog() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = repo_dir(tmp.path(), "leetcode", Some("Solutions\n"));
        let catalog = reconcile(&empty(), &[found(&dir)], now());

        let again = reconcile(&catalog, &[found(&dir)], now());

        assert_eq!(again, catalog);
    }
}
