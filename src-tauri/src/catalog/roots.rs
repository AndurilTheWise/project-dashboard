//! Adding and removing Scan Roots from Settings (docs/spec.md §6.4). Pure: Catalog in, Catalog out.

use std::path::Path;

use chrono::{DateTime, Utc};

use super::{Catalog, Origin, Project, ScanRoot};
use crate::scan::discover::path_key;
use crate::status::ProjectStatus;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RootError {
    #[error("that folder doesn't exist")]
    NotAFolder,
    #[error("that folder is already a Scan Root")]
    AlreadyAdded,
    #[error("that Scan Root is no longer in the Catalog")]
    UnknownRoot,
}

/// Adds `path` as a Scan Root. Its repos join the Catalog on the next scan.
pub fn add_root(catalog: &Catalog, path: &Path, now: DateTime<Utc>) -> Result<Catalog, RootError> {
    if !path.is_absolute() || !path.is_dir() {
        return Err(RootError::NotAFolder);
    }
    let key = path_key(path);
    if catalog.scan_roots.iter().any(|r| path_key(&r.path) == key) {
        return Err(RootError::AlreadyAdded);
    }
    let root = ScanRoot {
        id: format!("sr_{}", uuid::Uuid::new_v4().simple()),
        path: path.to_path_buf(),
        added_at: now,
        built_in: false,
    };
    let mut scan_roots = catalog.scan_roots.clone();
    scan_roots.push(root);
    Ok(Catalog {
        scan_roots,
        ..catalog.clone()
    })
}

/// Removes a Scan Root. Its discovered Projects the owner never touched leave the Catalog;
/// Projects the owner edited (or added by hand) stay, as hand-added.
pub fn remove_root(catalog: &Catalog, id: &str) -> Result<Catalog, RootError> {
    if !catalog.scan_roots.iter().any(|r| r.id == id) {
        return Err(RootError::UnknownRoot);
    }
    let projects = catalog
        .projects
        .iter()
        .filter_map(|p| {
            if p.scan_root_id.as_deref() != Some(id) {
                return Some(p.clone());
            }
            let keep = p.origin == Origin::Manual || is_owner_edited(p);
            keep.then(|| Project {
                origin: Origin::Manual,
                scan_root_id: None,
                ..p.clone()
            })
        })
        .collect();
    Ok(Catalog {
        scan_roots: catalog
            .scan_roots
            .iter()
            .filter(|r| r.id != id)
            .cloned()
            .collect(),
        projects,
        ..catalog.clone()
    })
}

/// Has the owner put anything of their own into this Project? Done and Abandoned
/// only come from the owner, which also covers edits made before `statusEdited` existed.
pub fn is_owner_edited(p: &Project) -> bool {
    p.status_edited
        || matches!(p.status, ProjectStatus::Done | ProjectStatus::Abandoned)
        || !p.tags.is_empty()
        || p.description_edited
        || p.suggestion_dismissed_at.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn now() -> DateTime<Utc> {
        "2026-12-02T12:00:00Z".parse().unwrap()
    }

    fn root(id: &str, path: &str) -> ScanRoot {
        ScanRoot {
            id: id.into(),
            path: PathBuf::from(path),
            added_at: now(),
            built_in: true,
        }
    }

    fn discovered(id: &str, root_id: &str) -> Project {
        Project {
            id: id.into(),
            path: PathBuf::from(format!(r"C:\x\{id}")),
            name: id.into(),
            origin: Origin::Discovered,
            scan_root_id: Some(root_id.into()),
            status: ProjectStatus::Active,
            tags: vec![],
            description: String::new(),
            description_edited: false,
            suggestion_dismissed_at: None,
            status_edited: false,
            missing: false,
            missing_since: None,
            last_activity: None,
            added_at: now(),
        }
    }

    fn catalog(projects: Vec<Project>) -> Catalog {
        Catalog {
            projects,
            ..Catalog::with_scan_roots(vec![
                root("sr_desktop", r"C:\Users\o\Desktop"),
                root("sr_github", r"C:\Users\o\Documents\GitHub"),
            ])
        }
    }

    fn ids(c: &Catalog) -> Vec<&str> {
        c.projects.iter().map(|p| p.id.as_str()).collect()
    }

    #[test]
    fn adds_a_folder_as_a_new_scan_root() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Projeler");
        fs::create_dir_all(&dir).unwrap();

        let out = add_root(&catalog(vec![]), &dir, now()).unwrap();

        let added = out.scan_roots.last().unwrap();
        assert_eq!(out.scan_roots.len(), 3);
        assert_eq!(added.path, dir);
        assert!(added.id.starts_with("sr_"));
        assert!(!added.built_in);
        assert_eq!(added.added_at, now());
    }

    #[test]
    fn refuses_a_folder_that_is_already_a_root() {
        let tmp = tempfile::tempdir().unwrap();
        let c = add_root(&catalog(vec![]), tmp.path(), now()).unwrap();
        let other_spelling = PathBuf::from(format!("{}\\", tmp.path().display()).to_uppercase());

        assert_eq!(
            add_root(&c, &other_spelling, now()),
            Err(RootError::AlreadyAdded)
        );
    }

    #[test]
    fn refuses_paths_that_are_not_folders() {
        let tmp = tempfile::tempdir().unwrap();

        for bad in [tmp.path().join("nope"), PathBuf::from("relative")] {
            assert_eq!(
                add_root(&catalog(vec![]), &bad, now()),
                Err(RootError::NotAFolder)
            );
        }
    }

    #[test]
    fn removing_a_root_drops_its_untouched_projects_only() {
        let other_root = discovered("p_other", "sr_github");
        let untouched = discovered("p_plain", "sr_desktop");

        let out = remove_root(&catalog(vec![other_root, untouched]), "sr_desktop").unwrap();

        assert_eq!(ids(&out), vec!["p_other"]);
        assert_eq!(out.scan_roots.len(), 1);
        assert_eq!(out.scan_roots[0].id, "sr_github");
    }

    #[test]
    fn removing_a_root_keeps_edited_projects_as_hand_added() {
        let mut tagged = discovered("p_tags", "sr_desktop");
        tagged.tags = vec!["ml".into()];
        let mut described = discovered("p_desc", "sr_desktop");
        described.description_edited = true;
        let mut paused = discovered("p_paused", "sr_desktop");
        paused.status = ProjectStatus::Paused;
        paused.status_edited = true;
        let mut done = discovered("p_done", "sr_desktop");
        done.status = ProjectStatus::Done;
        let mut kept_active = discovered("p_keep", "sr_desktop");
        kept_active.suggestion_dismissed_at = Some(now());
        let mut manual = discovered("p_manual", "sr_desktop");
        manual.origin = Origin::Manual;

        let out = remove_root(
            &catalog(vec![tagged, described, paused, done, kept_active, manual]),
            "sr_desktop",
        )
        .unwrap();

        assert_eq!(out.projects.len(), 6, "all of them stay");
        assert!(
            out.projects
                .iter()
                .all(|p| p.origin == Origin::Manual && p.scan_root_id.is_none())
        );
        assert_eq!(out.projects[0].tags, vec!["ml".to_string()]);
    }

    #[test]
    fn a_starting_paused_status_is_not_an_edit() {
        let mut p = discovered("p_1", "sr_desktop");
        p.status = ProjectStatus::Paused;

        assert!(!is_owner_edited(&p));
    }

    #[test]
    fn removing_an_unknown_root_is_refused() {
        assert_eq!(
            remove_root(&catalog(vec![]), "sr_nope"),
            Err(RootError::UnknownRoot)
        );
    }
}
