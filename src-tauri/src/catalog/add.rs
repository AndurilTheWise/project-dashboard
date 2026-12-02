//! "+ Add folder" (docs/spec.md §6.3). Pure: Catalog in, Catalog out; only reads the disk.

use std::path::Path;

use chrono::{DateTime, Utc};

use super::model::new_project_id;
use super::{Catalog, Origin, Project};
use crate::scan::discover::path_key;
use crate::scan::readme::description_for;
use crate::scan::reconcile::folder_name;
use crate::status::ProjectStatus;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AddError {
    #[error("that folder doesn't exist")]
    NotAFolder,
}

/// The Catalog after adding a folder, and which Project it now is.
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub catalog: Catalog,
    pub project_id: String,
    /// `false` when the folder was already in the Catalog.
    pub is_new: bool,
}

/// Adds `path` as a hand-added Project. A folder already in the Catalog isn't duplicated:
/// that Project is returned and becomes hand-added (spec §4.2, "hand-added wins its origin").
/// A folder in `ignoredPaths` is taken off that list.
pub fn add_folder(catalog: &Catalog, path: &Path, now: DateTime<Utc>) -> Result<Added, AddError> {
    if !path.is_absolute() || !path.is_dir() {
        return Err(AddError::NotAFolder);
    }
    let key = path_key(path);
    let ignored_paths = catalog
        .ignored_paths
        .iter()
        .filter(|p| path_key(p) != key)
        .cloned()
        .collect();

    if let Some(existing) = catalog.projects.iter().find(|p| path_key(&p.path) == key) {
        let claimed = Project {
            origin: Origin::Manual,
            missing: false,
            missing_since: None,
            ..existing.clone()
        };
        let projects = catalog
            .projects
            .iter()
            .map(|p| {
                if p.id == claimed.id {
                    claimed.clone()
                } else {
                    p.clone()
                }
            })
            .collect();
        return Ok(Added {
            project_id: claimed.id,
            is_new: false,
            catalog: Catalog {
                projects,
                ignored_paths,
                ..catalog.clone()
            },
        });
    }

    let project = new_manual(path, now);
    let project_id = project.id.clone();
    let mut projects = catalog.projects.clone();
    projects.push(project);
    // Same canonical order as the saved file, so memory and disk compare equal.
    projects.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Added {
        project_id,
        is_new: true,
        catalog: Catalog {
            projects,
            ignored_paths,
            ..catalog.clone()
        },
    })
}

fn new_manual(path: &Path, now: DateTime<Utc>) -> Project {
    let name = folder_name(path);
    Project {
        id: new_project_id(),
        description: description_for(path, &name),
        path: path.to_path_buf(),
        name,
        origin: Origin::Manual,
        scan_root_id: None,
        // Replaced by `initial_status` once Last Activity is known.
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn now() -> DateTime<Utc> {
        "2026-12-02T12:00:00Z".parse().unwrap()
    }

    fn empty() -> Catalog {
        Catalog::with_scan_roots(Vec::new())
    }

    fn discovered(path: &Path) -> Project {
        Project {
            id: "p_disc".into(),
            path: path.to_path_buf(),
            name: "Grain".into(),
            origin: Origin::Discovered,
            scan_root_id: Some("sr_1".into()),
            status: ProjectStatus::Done,
            tags: vec!["ml".into()],
            description: "Mine".into(),
            description_edited: true,
            suggestion_dismissed_at: None,
            status_edited: false,
            missing: false,
            missing_since: None,
            last_activity: None,
            added_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        }
    }

    #[test]
    fn adds_a_plain_folder_as_a_hand_added_project() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("bilişim sistemleri analizi ve tasarımı");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("README.md"), "# Ödev planı\n").unwrap();

        let added = add_folder(&empty(), &dir, now()).unwrap();

        assert!(added.is_new);
        let p = &added.catalog.projects[0];
        assert_eq!(p.id, added.project_id);
        assert_eq!(p.name, "bilişim sistemleri analizi ve tasarımı");
        assert_eq!(p.origin, Origin::Manual);
        assert_eq!(p.scan_root_id, None);
        assert_eq!(p.description, "Ödev planı");
        assert_eq!(p.added_at, now());
    }

    #[test]
    fn a_folder_already_in_the_catalog_is_not_duplicated() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Grain");
        fs::create_dir_all(&dir).unwrap();
        let catalog = Catalog {
            projects: vec![discovered(&dir)],
            ..empty()
        };
        let same_folder_other_spelling =
            PathBuf::from(format!("{}\\", dir.display()).to_uppercase());

        let added = add_folder(&catalog, &same_folder_other_spelling, now()).unwrap();

        assert!(!added.is_new);
        assert_eq!(added.project_id, "p_disc");
        assert_eq!(added.catalog.projects.len(), 1);
        let p = &added.catalog.projects[0];
        assert_eq!(p.origin, Origin::Manual, "hand-added wins its origin");
        assert_eq!(p.path, dir, "the stored path is kept");
        assert_eq!(p.status, ProjectStatus::Done);
        assert_eq!(p.tags, vec!["ml".to_string()]);
        assert_eq!(p.description, "Mine");
    }

    #[test]
    fn adding_an_ignored_folder_un_ignores_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("scratch");
        fs::create_dir_all(&dir).unwrap();
        let other = tmp.path().join("other");
        let catalog = Catalog {
            ignored_paths: vec![dir.clone(), other.clone()],
            ..empty()
        };

        let added = add_folder(&catalog, &dir, now()).unwrap();

        assert_eq!(added.catalog.ignored_paths, vec![other]);
        assert_eq!(added.catalog.projects.len(), 1);
    }

    #[test]
    fn refuses_paths_that_are_not_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a.txt");
        fs::write(&file, "x").unwrap();

        for bad in [
            tmp.path().join("nope"),
            file,
            PathBuf::from("relative\\dir"),
        ] {
            assert_eq!(
                add_folder(&empty(), &bad, now()),
                Err(AddError::NotAFolder),
                "{bad:?}"
            );
        }
    }
}
