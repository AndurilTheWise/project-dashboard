//! Locating and removing Projects (docs/spec.md §4.4, §6.2, §6.5). Pure: Catalog in, Catalog out.
//! Nothing on disk changes; only the Catalog's record does.

use std::path::Path;

use super::{Catalog, Origin, Project};
use crate::scan::discover::path_key;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RelocateError {
    #[error("that Project is no longer in the Catalog")]
    UnknownProject,
    #[error("that folder doesn't exist")]
    NotAFolder,
    #[error("that folder is already in the dashboard as \"{0}\"")]
    AlreadyCataloged(String),
}

/// Points a Project at its folder's new location. Status, Tags and description carry over.
pub fn relocate(catalog: &Catalog, id: &str, new_path: &Path) -> Result<Catalog, RelocateError> {
    if !new_path.is_absolute() || !new_path.is_dir() {
        return Err(RelocateError::NotAFolder);
    }
    let key = path_key(new_path);
    if let Some(other) = catalog
        .projects
        .iter()
        .find(|p| p.id != id && path_key(&p.path) == key)
    {
        return Err(RelocateError::AlreadyCataloged(other.name.clone()));
    }
    let project = find(catalog, id)?;
    let moved = Project {
        path: new_path.to_path_buf(),
        missing: false,
        missing_since: None,
        ..project.clone()
    };
    Ok(replace(catalog, moved))
}

/// Takes a Project off the dashboard. A discovered one is remembered in `ignoredPaths`
/// so the next scan doesn't bring it back.
pub fn remove(catalog: &Catalog, id: &str) -> Result<Catalog, RelocateError> {
    let project = find(catalog, id)?;
    let mut ignored_paths = catalog.ignored_paths.clone();
    if project.origin == Origin::Discovered
        && !ignored_paths
            .iter()
            .any(|p| path_key(p) == path_key(&project.path))
    {
        ignored_paths.push(project.path.clone());
    }
    Ok(Catalog {
        projects: catalog
            .projects
            .iter()
            .filter(|p| p.id != id)
            .cloned()
            .collect(),
        ignored_paths,
        ..catalog.clone()
    })
}

fn find<'a>(catalog: &'a Catalog, id: &str) -> Result<&'a Project, RelocateError> {
    catalog
        .projects
        .iter()
        .find(|p| p.id == id)
        .ok_or(RelocateError::UnknownProject)
}

fn replace(catalog: &Catalog, updated: Project) -> Catalog {
    Catalog {
        projects: catalog
            .projects
            .iter()
            .map(|p| {
                if p.id == updated.id {
                    updated.clone()
                } else {
                    p.clone()
                }
            })
            .collect(),
        ..catalog.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::ProjectStatus;
    use std::fs;
    use std::path::PathBuf;

    fn project(id: &str, path: &Path, origin: Origin) -> Project {
        Project {
            id: id.into(),
            path: path.to_path_buf(),
            name: id.into(),
            origin,
            scan_root_id: None,
            status: ProjectStatus::Paused,
            tags: vec!["web".into()],
            description: "Personal site".into(),
            description_edited: true,
            suggestion_dismissed_at: None,
            status_edited: false,
            missing: true,
            missing_since: Some("2026-11-01T00:00:00Z".parse().unwrap()),
            last_activity: None,
            added_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        }
    }

    fn catalog(projects: Vec<Project>) -> Catalog {
        Catalog {
            projects,
            ..Catalog::with_scan_roots(vec![])
        }
    }

    #[test]
    fn relocating_keeps_owner_data_and_clears_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let new_home = tmp.path().join("Archive").join("old_portfolio");
        fs::create_dir_all(&new_home).unwrap();
        let c = catalog(vec![project(
            "p_1",
            Path::new(r"C:\gone\old_portfolio"),
            Origin::Discovered,
        )]);

        let out = relocate(&c, "p_1", &new_home).unwrap();

        let p = &out.projects[0];
        assert_eq!(p.path, new_home);
        assert!(!p.missing);
        assert_eq!(p.missing_since, None);
        assert_eq!(p.status, ProjectStatus::Paused);
        assert_eq!(p.tags, vec!["web".to_string()]);
        assert_eq!(p.description, "Personal site");
    }

    #[test]
    fn relocating_to_a_non_folder_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("file.txt");
        fs::write(&file, "x").unwrap();
        let c = catalog(vec![project(
            "p_1",
            Path::new(r"C:\gone"),
            Origin::Discovered,
        )]);

        assert_eq!(relocate(&c, "p_1", &file), Err(RelocateError::NotAFolder));
        assert_eq!(
            relocate(&c, "p_1", &tmp.path().join("nope")),
            Err(RelocateError::NotAFolder)
        );
        assert_eq!(
            relocate(&c, "p_1", Path::new("relative")),
            Err(RelocateError::NotAFolder)
        );
    }

    #[test]
    fn relocating_onto_another_projects_folder_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let mut other = project("p_2", tmp.path(), Origin::Discovered);
        other.name = "brainscans".into();
        let c = catalog(vec![
            project("p_1", Path::new(r"C:\gone"), Origin::Discovered),
            other,
        ]);

        assert_eq!(
            relocate(&c, "p_1", tmp.path()),
            Err(RelocateError::AlreadyCataloged("brainscans".into()))
        );
    }

    #[test]
    fn relocating_an_unknown_project_is_refused() {
        let tmp = tempfile::tempdir().unwrap();

        assert_eq!(
            relocate(&catalog(vec![]), "p_x", tmp.path()),
            Err(RelocateError::UnknownProject)
        );
    }

    #[test]
    fn removing_a_discovered_project_ignores_its_path() {
        let path = PathBuf::from(r"C:\Users\o\Desktop\scratch");
        let c = catalog(vec![project("p_1", &path, Origin::Discovered)]);

        let out = remove(&c, "p_1").unwrap();

        assert!(out.projects.is_empty());
        assert_eq!(out.ignored_paths, vec![path]);
    }

    #[test]
    fn removing_a_manual_project_does_not_ignore_it() {
        let c = catalog(vec![project("p_1", Path::new(r"C:\x"), Origin::Manual)]);

        let out = remove(&c, "p_1").unwrap();

        assert!(out.projects.is_empty());
        assert!(out.ignored_paths.is_empty());
    }

    #[test]
    fn removing_twice_does_not_duplicate_the_ignored_path() {
        let path = PathBuf::from(r"C:\x");
        let mut c = catalog(vec![project("p_1", &path, Origin::Discovered)]);
        c.ignored_paths = vec![PathBuf::from(r"c:\X\")];

        assert_eq!(remove(&c, "p_1").unwrap().ignored_paths.len(), 1);
    }
}
