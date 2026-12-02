//! The app's Catalog service: holds the Catalog in memory, loads it, and runs scans.
//!
//! Kept free of Tauri types so it can be tested directly; `commands.rs` wraps it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::catalog::add::add_folder;
use crate::catalog::patch::apply_patch;
use crate::catalog::relocate::{relocate, remove};
use crate::catalog::roots::{add_root, remove_root};
use crate::catalog::settings::apply_settings;
use crate::catalog::{
    AddError, Catalog, CatalogStore, PatchError, Project, ProjectPatch, RelocateError, RootError,
    ScanRoot, SettingsError, SettingsPatch, StoreError,
};
use crate::git::GitReader;
use crate::scan;
use crate::scan::discover::is_repo;
use crate::scan::health::{ProjectHealth, derive, derive_all};

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("a scan is already running")]
    ScanInProgress,
    #[error("that Project is no longer in the Catalog")]
    UnknownProject,
    #[error(transparent)]
    Patch(#[from] PatchError),
    #[error(transparent)]
    Relocate(#[from] RelocateError),
    #[error(transparent)]
    Add(#[from] AddError),
    #[error(transparent)]
    Root(#[from] RootError),
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error("the Project's folder can't be found")]
    ProjectMissing,
    #[error("git couldn't do that: {0}")]
    Git(crate::git::GitError),
}

/// What the Locate flow shows about a chosen folder before the owner confirms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderCheck {
    pub is_repo: bool,
    /// Current branch when it's a repo and git could read it.
    pub branch: Option<String>,
}

/// What the board renders: the stored Catalog plus derived health, keyed by Project id.
/// `health` is empty until the first scan of this session finishes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub catalog: Catalog,
    pub health: HashMap<String, ProjectHealth>,
}

/// The board after "+ Add folder", and which Project's card to focus.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedFolder {
    pub board: Board,
    pub project_id: String,
}

pub struct CatalogService {
    store: CatalogStore,
    built_in_roots: Vec<(String, PathBuf)>,
    git: Box<dyn GitReader + Send>,
    cached: Mutex<Option<Catalog>>,
    health: Mutex<HashMap<String, ProjectHealth>>,
    scanning: AtomicBool,
    /// Serialises Catalog writers (scans and owner edits) so neither overwrites the other.
    writing: Mutex<()>,
}

impl CatalogService {
    /// `built_in_roots` are `(id, path)` pairs used to seed a brand-new Catalog.
    pub fn new(
        store: CatalogStore,
        built_in_roots: Vec<(String, PathBuf)>,
        git: Box<dyn GitReader + Send>,
    ) -> Self {
        Self {
            store,
            built_in_roots,
            git,
            cached: Mutex::new(None),
            health: Mutex::new(HashMap::new()),
            scanning: AtomicBool::new(false),
            writing: Mutex::new(()),
        }
    }

    /// The Catalog plus whatever health is known so far, for the instant first render.
    pub fn board(&self, now: DateTime<Utc>) -> Result<Board, ServiceError> {
        let catalog = self.catalog(now)?;
        let health = self
            .health
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        Ok(Board { catalog, health })
    }

    /// The current Catalog: cached, else read from disk, else a fresh one seeded with the built-in Scan Roots.
    /// A fresh Catalog is not written until a scan changes it.
    pub fn catalog(&self, now: DateTime<Utc>) -> Result<Catalog, ServiceError> {
        let mut cached = self.cached.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(catalog) = cached.as_ref() {
            return Ok(catalog.clone());
        }
        let catalog = match self.store.load()? {
            Some(catalog) => catalog,
            None => self.fresh_catalog(now),
        };
        *cached = Some(catalog.clone());
        Ok(catalog)
    }

    /// Scans the disk, reads git for every Project, and saves the Catalog if anything changed.
    /// Only one scan runs at a time.
    pub fn rescan(&self, now: DateTime<Utc>) -> Result<Board, ServiceError> {
        if self.scanning.swap(true, Ordering::AcqRel) {
            return Err(ServiceError::ScanInProgress);
        }
        let _guard = ResetOnDrop(&self.scanning);
        let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());

        let before = self.catalog(now)?;
        let known_ids: HashSet<String> = before.projects.iter().map(|p| p.id.clone()).collect();
        let reconciled = scan::scan(&before, now);
        let derived = derive_all(&reconciled.projects, self.git.as_ref());
        let after = scan::apply_derived(reconciled, &derived, &known_ids, now);

        if after != before || !self.store.catalog_path().exists() {
            self.store.save(&after, now.date_naive())?;
        }
        let health: HashMap<String, ProjectHealth> =
            derived.into_iter().map(|(id, d)| (id, d.health)).collect();
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(after.clone());
        *self.health.lock().unwrap_or_else(|e| e.into_inner()) = health.clone();
        Ok(Board {
            catalog: after,
            health,
        })
    }

    /// Applies an owner edit to one Project and saves. Waits for a running scan to finish first.
    pub fn update_project(
        &self,
        id: &str,
        patch: &ProjectPatch,
        now: DateTime<Utc>,
    ) -> Result<Board, ServiceError> {
        let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        let before = self.catalog(now)?;
        let project = before
            .projects
            .iter()
            .find(|p| p.id == id)
            .ok_or(ServiceError::UnknownProject)?;
        let updated = apply_patch(project, patch, now)?;
        let after = Catalog {
            projects: before
                .projects
                .iter()
                .map(|p| {
                    if p.id == id {
                        updated.clone()
                    } else {
                        p.clone()
                    }
                })
                .collect(),
            ..before.clone()
        };
        if after != before {
            self.store.save(&after, now.date_naive())?;
            *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(after);
        }
        self.board(now)
    }

    /// Points a Missing Project at its folder's new location and reads its git health there.
    pub fn locate_project(
        &self,
        id: &str,
        new_path: &Path,
        now: DateTime<Utc>,
    ) -> Result<Board, ServiceError> {
        let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        let moved = relocate(&self.catalog(now)?, id, new_path)?;
        self.rederive_and_save(moved, id, false, now)
    }

    /// "Trust this folder": adds the Project's folder to git's global `safe.directory`
    /// (after the owner confirmed in the UI), then re-reads its git health.
    pub fn trust_folder(&self, id: &str, now: DateTime<Utc>) -> Result<Board, ServiceError> {
        let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        let catalog = self.catalog(now)?;
        let project = catalog
            .projects
            .iter()
            .find(|p| p.id == id)
            .ok_or(ServiceError::UnknownProject)?;
        if project.missing || !project.path.is_dir() {
            return Err(ServiceError::ProjectMissing);
        }
        self.git
            .trust_directory(&project.path)
            .map_err(ServiceError::Git)?;
        self.rederive_and_save(catalog.clone(), id, false, now)
    }

    /// "+ Add folder": adds a hand-added Project (or finds the one already there),
    /// reads its health and Last Activity, and saves.
    pub fn add_folder(&self, path: &Path, now: DateTime<Utc>) -> Result<AddedFolder, ServiceError> {
        let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        let added = add_folder(&self.catalog(now)?, path, now)?;
        let board = self.rederive_and_save(added.catalog, &added.project_id, added.is_new, now)?;
        Ok(AddedFolder {
            board,
            project_id: added.project_id,
        })
    }

    /// Re-reads git for one Project in `catalog`, caches its Last Activity and health, and saves.
    /// A brand-new Project (`is_new`) also gets its starting Status from that Last Activity.
    fn rederive_and_save(
        &self,
        catalog: Catalog,
        id: &str,
        is_new: bool,
        now: DateTime<Utc>,
    ) -> Result<Board, ServiceError> {
        let project = catalog
            .projects
            .iter()
            .find(|p| p.id == id)
            .ok_or(ServiceError::UnknownProject)?;
        let derived = derive(project, self.git.as_ref());
        let last_activity = derived.last_activity.or(project.last_activity);
        let status = if is_new {
            scan::initial_status(last_activity, now)
        } else {
            project.status
        };
        let refreshed = Project {
            last_activity,
            status,
            ..project.clone()
        };
        let after = Catalog {
            projects: catalog
                .projects
                .iter()
                .map(|p| {
                    if p.id == id {
                        refreshed.clone()
                    } else {
                        p.clone()
                    }
                })
                .collect(),
            ..catalog.clone()
        };
        self.store.save(&after, now.date_naive())?;
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(after);
        self.health
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.to_string(), derived.health);
        self.board(now)
    }

    /// Takes a Project off the dashboard. Nothing on disk changes.
    pub fn remove_project(&self, id: &str, now: DateTime<Utc>) -> Result<Board, ServiceError> {
        let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        let after = remove(&self.catalog(now)?, id)?;
        self.store.save(&after, now.date_naive())?;
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(after);
        self.health
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
        self.board(now)
    }

    /// Adds a Scan Root from Settings, then scans so its repos appear.
    pub fn add_scan_root(&self, path: &Path, now: DateTime<Utc>) -> Result<Board, ServiceError> {
        {
            let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
            let after = add_root(&self.catalog(now)?, path, now)?;
            self.commit(after, now)?;
        }
        self.rescan_or_board(now)
    }

    /// Removes a Scan Root: its untouched discovered Projects leave, edited ones stay as
    /// hand-added. Then scans, so repos another root still reaches come back.
    pub fn remove_scan_root(&self, id: &str, now: DateTime<Utc>) -> Result<Board, ServiceError> {
        {
            let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
            let after = remove_root(&self.catalog(now)?, id)?;
            let kept: HashSet<&str> = after.projects.iter().map(|p| p.id.as_str()).collect();
            self.health
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|id, _| kept.contains(id.as_str()));
            self.commit(after, now)?;
        }
        self.rescan_or_board(now)
    }

    /// Saves the default editor and Terminal profile chosen in Settings.
    pub fn update_settings(
        &self,
        patch: &SettingsPatch,
        now: DateTime<Utc>,
    ) -> Result<Board, ServiceError> {
        let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        let before = self.catalog(now)?;
        let after = Catalog {
            settings: apply_settings(&before.settings, patch)?,
            ..before.clone()
        };
        if after != before {
            self.commit(after, now)?;
        }
        self.board(now)
    }

    /// The folder holding `catalog.json` (`%APPDATA%\<identifier>`), for "Open Catalog folder".
    pub fn catalog_folder(&self) -> PathBuf {
        self.store.dir().to_path_buf()
    }

    /// Saves `catalog` and makes it the cached one.
    fn commit(&self, catalog: Catalog, now: DateTime<Utc>) -> Result<(), ServiceError> {
        self.store.save(&catalog, now.date_naive())?;
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(catalog);
        Ok(())
    }

    /// A scan, or (when one is already running and will pick up the change) the current board.
    fn rescan_or_board(&self, now: DateTime<Utc>) -> Result<Board, ServiceError> {
        match self.rescan(now) {
            Err(ServiceError::ScanInProgress) => self.board(now),
            result => result,
        }
    }

    /// Describes a folder for the Locate flow: does it exist, is it a repo, which branch.
    pub fn check_folder(&self, path: &Path) -> Result<FolderCheck, ServiceError> {
        if !path.is_absolute() || !path.is_dir() {
            return Err(RelocateError::NotAFolder.into());
        }
        if !is_repo(path) {
            return Ok(FolderCheck {
                is_repo: false,
                branch: None,
            });
        }
        let branch = self
            .git
            .read(path)
            .ok()
            .and_then(|facts| match facts.status.head {
                crate::git::Head::Branch(name) => Some(name),
                crate::git::Head::Detached(_) => None,
            });
        Ok(FolderCheck {
            is_repo: true,
            branch,
        })
    }

    fn fresh_catalog(&self, now: DateTime<Utc>) -> Catalog {
        let roots = self
            .built_in_roots
            .iter()
            .map(|(id, path)| ScanRoot {
                id: id.clone(),
                path: path.clone(),
                added_at: now,
                built_in: true,
            })
            .collect();
        Catalog::with_scan_roots(roots)
    }
}

struct ResetOnDrop<'a>(&'a AtomicBool);

impl Drop for ResetOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::{GitError, GitFacts, Head, StatusInfo};
    use std::fs;
    use std::path::Path;

    /// Every repo reads as clean `main`, last committed `commit_days_ago` days before `now()`.
    struct FakeGit {
        commit_days_ago: i64,
    }

    impl GitReader for FakeGit {
        fn read(&self, _repo: &Path) -> Result<GitFacts, GitError> {
            Ok(GitFacts {
                status: StatusInfo {
                    head: Head::Branch("main".into()),
                    upstream: Some("origin/main".into()),
                    ahead: 0,
                    changed: vec![],
                    untracked: vec![],
                },
                has_remote: true,
                last_commit: Some(now() - chrono::Duration::days(self.commit_days_ago)),
                operation: None,
            })
        }
    }

    fn now() -> DateTime<Utc> {
        "2026-12-01T12:00:00Z".parse().unwrap()
    }

    struct Fixture {
        _tmp: tempfile::TempDir,
        desktop: PathBuf,
        data: PathBuf,
    }

    fn fixture() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let desktop = tmp.path().join("Desktop");
        fs::create_dir_all(desktop.join("brainscans/.git")).unwrap();
        fs::create_dir_all(desktop.join("Grain/.git")).unwrap();
        let data = tmp.path().join("AppData");
        Fixture {
            desktop,
            data,
            _tmp: tmp,
        }
    }

    fn service_with(f: &Fixture, commit_days_ago: i64) -> CatalogService {
        CatalogService::new(
            CatalogStore::new(&f.data),
            vec![("sr_desktop".into(), f.desktop.clone())],
            Box::new(FakeGit { commit_days_ago }),
        )
    }

    fn service(f: &Fixture) -> CatalogService {
        service_with(f, 1)
    }

    #[test]
    fn first_launch_seeds_built_in_roots_without_writing() {
        let f = fixture();

        let catalog = service(&f).catalog(now()).unwrap();

        assert_eq!(catalog.scan_roots.len(), 1);
        assert!(catalog.scan_roots[0].built_in);
        assert!(catalog.projects.is_empty());
        assert!(!f.data.join("catalog.json").exists());
    }

    #[test]
    fn rescan_discovers_and_persists_projects() {
        let f = fixture();

        let scanned = service(&f).rescan(now()).unwrap();

        let mut names: Vec<_> = scanned
            .catalog
            .projects
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        names.sort();
        assert_eq!(names, vec!["Grain", "brainscans"]);

        // A new service (as after an app restart) reads the same Projects back.
        let reloaded = service(&f).catalog(now()).unwrap();
        assert_eq!(reloaded, scanned.catalog);
    }

    #[test]
    fn rescan_reports_health_and_caches_last_activity() {
        let f = fixture();
        let svc = service(&f);

        let board = svc.rescan(now()).unwrap();

        assert_eq!(board.health.len(), 2);
        assert!(
            board
                .health
                .values()
                .all(|h| matches!(h, ProjectHealth::Repo(_)))
        );
        assert!(
            board
                .catalog
                .projects
                .iter()
                .all(|p| p.last_activity.is_some()),
            "Last Activity is cached in the Catalog"
        );
        assert_eq!(svc.board(now()).unwrap().health, board.health);
    }

    #[test]
    fn stale_new_projects_start_paused() {
        let f = fixture();

        let board = service_with(&f, 200).rescan(now()).unwrap();

        assert!(
            board
                .catalog
                .projects
                .iter()
                .all(|p| p.status == crate::status::ProjectStatus::Paused)
        );
    }

    #[test]
    fn update_project_saves_the_edit() {
        let f = fixture();
        let svc = service(&f);
        let id = svc.rescan(now()).unwrap().catalog.projects[0].id.clone();
        let patch = ProjectPatch {
            status: Some(crate::status::ProjectStatus::Done),
            tags: Some(vec!["ml".into()]),
            ..Default::default()
        };

        let board = svc.update_project(&id, &patch, now()).unwrap();

        let edited = board.catalog.projects.iter().find(|p| p.id == id).unwrap();
        assert_eq!(edited.status, crate::status::ProjectStatus::Done);
        assert_eq!(edited.tags, vec!["ml".to_string()]);
        assert_eq!(board.health.len(), 2, "health survives an edit");
        let reloaded = service(&f).catalog(now()).unwrap();
        assert_eq!(reloaded, board.catalog);
    }

    #[test]
    fn an_edit_survives_the_next_scan() {
        let f = fixture();
        let svc = service(&f);
        let id = svc.rescan(now()).unwrap().catalog.projects[0].id.clone();
        let patch = ProjectPatch {
            description: Some("Mine".into()),
            ..Default::default()
        };
        svc.update_project(&id, &patch, now()).unwrap();

        let board = svc.rescan(now()).unwrap();

        let p = board.catalog.projects.iter().find(|p| p.id == id).unwrap();
        assert_eq!(p.description, "Mine");
    }

    #[test]
    fn update_of_an_unknown_project_is_refused() {
        let f = fixture();
        let svc = service(&f);

        let result = svc.update_project("p_nope", &ProjectPatch::default(), now());

        assert!(matches!(result, Err(ServiceError::UnknownProject)));
    }

    #[test]
    fn invalid_edits_are_refused_without_saving() {
        let f = fixture();
        let svc = service(&f);
        let id = svc.rescan(now()).unwrap().catalog.projects[0].id.clone();
        let before = fs::read_to_string(f.data.join("catalog.json")).unwrap();
        let patch = ProjectPatch {
            tags: Some(vec!["x".repeat(500)]),
            ..Default::default()
        };

        assert!(matches!(
            svc.update_project(&id, &patch, now()),
            Err(ServiceError::Patch(_))
        ));
        assert_eq!(
            fs::read_to_string(f.data.join("catalog.json")).unwrap(),
            before
        );
    }

    #[test]
    fn locating_a_missing_project_moves_it_and_reads_git_there() {
        let f = fixture();
        let svc = service(&f);
        let board = svc.rescan(now()).unwrap();
        let grain = board
            .catalog
            .projects
            .iter()
            .find(|p| p.name == "Grain")
            .unwrap()
            .clone();
        let new_home = f.desktop.parent().unwrap().join("Archive").join("Grain");
        fs::create_dir_all(new_home.parent().unwrap()).unwrap();
        fs::rename(f.desktop.join("Grain"), &new_home).unwrap();
        let missing = svc.rescan(now()).unwrap();
        assert!(matches!(missing.health[&grain.id], ProjectHealth::Missing));

        let located = svc.locate_project(&grain.id, &new_home, now()).unwrap();

        let p = located
            .catalog
            .projects
            .iter()
            .find(|p| p.id == grain.id)
            .unwrap();
        assert_eq!(p.path, new_home);
        assert!(!p.missing);
        assert!(matches!(located.health[&grain.id], ProjectHealth::Repo(_)));
        assert_eq!(
            service(&f).catalog(now()).unwrap(),
            located.catalog,
            "saved"
        );
    }

    #[test]
    fn removed_discovered_projects_stay_removed_after_a_scan() {
        let f = fixture();
        let svc = service(&f);
        let id = svc.rescan(now()).unwrap().catalog.projects[0].id.clone();

        let after_remove = svc.remove_project(&id, now()).unwrap();
        let after_scan = svc.rescan(now()).unwrap();

        assert_eq!(after_remove.catalog.projects.len(), 1);
        assert!(!after_remove.health.contains_key(&id));
        assert_eq!(after_scan.catalog.projects.len(), 1);
    }

    #[test]
    fn check_folder_describes_repos_and_plain_folders() {
        let f = fixture();
        let svc = service(&f);
        let plain = f.desktop.join("notes");
        fs::create_dir_all(&plain).unwrap();

        let repo = svc.check_folder(&f.desktop.join("Grain")).unwrap();
        let not_repo = svc.check_folder(&plain).unwrap();

        assert_eq!(
            repo,
            FolderCheck {
                is_repo: true,
                branch: Some("main".into())
            }
        );
        assert_eq!(
            not_repo,
            FolderCheck {
                is_repo: false,
                branch: None
            }
        );
        assert!(svc.check_folder(&f.desktop.join("nope")).is_err());
    }

    /// A plain (non-git) folder outside every Scan Root, holding one file written `days_ago` days ago.
    fn plain_folder(f: &Fixture, name: &str, days_ago: u64) -> PathBuf {
        let dir = f.desktop.parent().unwrap().join("Elsewhere").join(name);
        fs::create_dir_all(&dir).unwrap();
        let file = fs::File::create(dir.join("notes.md")).unwrap();
        file.set_modified(
            std::time::SystemTime::now() - std::time::Duration::from_secs(days_ago * 24 * 3600),
        )
        .unwrap();
        dir
    }

    fn project_in<'a>(board: &'a Board, id: &str) -> &'a Project {
        board.catalog.projects.iter().find(|p| p.id == id).unwrap()
    }

    #[test]
    fn adding_a_plain_folder_shows_it_as_not_a_repo_with_file_activity() {
        let f = fixture();
        let svc = service(&f);
        svc.rescan(now()).unwrap();
        let dir = plain_folder(&f, "bilişim sistemleri analizi ve tasarımı", 2);

        let added = svc.add_folder(&dir, now()).unwrap();

        let p = project_in(&added.board, &added.project_id);
        assert_eq!(p.name, "bilişim sistemleri analizi ve tasarımı");
        assert_eq!(p.origin, crate::catalog::Origin::Manual);
        assert!(
            p.last_activity.is_some(),
            "Last Activity from the newest file"
        );
        assert_eq!(
            added.board.health[&added.project_id],
            ProjectHealth::NotRepo
        );
        assert_eq!(added.board.catalog.projects.len(), 3);
        assert_eq!(
            service(&f).catalog(now()).unwrap(),
            added.board.catalog,
            "saved"
        );
    }

    #[test]
    fn a_long_untouched_folder_starts_paused() {
        let f = fixture();
        let svc = service(&f);
        let dir = plain_folder(&f, "Data Engineering", 400);

        let added = svc.add_folder(&dir, Utc::now()).unwrap();

        assert_eq!(
            project_in(&added.board, &added.project_id).status,
            crate::status::ProjectStatus::Paused
        );
    }

    #[test]
    fn adding_a_folder_already_on_the_board_returns_that_project() {
        let f = fixture();
        let svc = service(&f);
        let board = svc.rescan(now()).unwrap();
        let grain = board
            .catalog
            .projects
            .iter()
            .find(|p| p.name == "Grain")
            .unwrap();

        let added = svc.add_folder(&f.desktop.join("Grain"), now()).unwrap();

        assert_eq!(added.project_id, grain.id);
        assert_eq!(added.board.catalog.projects.len(), 2, "no duplicate");
        assert_eq!(added.board.health.len(), 2, "other health is kept");
    }

    #[test]
    fn a_hand_added_folder_that_becomes_a_repo_shows_git_health_after_refresh() {
        let f = fixture();
        let svc = service(&f);
        let dir = plain_folder(&f, "notebook", 1);
        let id = svc.add_folder(&dir, now()).unwrap().project_id;

        fs::create_dir_all(dir.join(".git")).unwrap();
        let board = svc.rescan(now()).unwrap();

        assert!(matches!(board.health[&id], ProjectHealth::Repo(_)));
        assert_eq!(
            project_in(&board, &id).origin,
            crate::catalog::Origin::Manual
        );
    }

    #[test]
    fn adding_a_removed_folder_brings_it_back_and_un_ignores_it() {
        let f = fixture();
        let svc = service(&f);
        let board = svc.rescan(now()).unwrap();
        let grain = board
            .catalog
            .projects
            .iter()
            .find(|p| p.name == "Grain")
            .unwrap();
        svc.remove_project(&grain.id, now()).unwrap();

        let added = svc.add_folder(&f.desktop.join("Grain"), now()).unwrap();

        assert!(added.board.catalog.ignored_paths.is_empty());
        assert_eq!(added.board.catalog.projects.len(), 2);
        assert!(matches!(
            added.board.health[&added.project_id],
            ProjectHealth::Repo(_)
        ));
    }

    #[test]
    fn adding_something_that_is_not_a_folder_is_refused() {
        let f = fixture();
        let svc = service(&f);

        let result = svc.add_folder(&f.desktop.join("nope"), now());

        assert!(matches!(result, Err(ServiceError::Add(_))));
    }

    /// A folder outside the built-in Desktop root holding two repos.
    fn second_root(f: &Fixture) -> PathBuf {
        let root = f.desktop.parent().unwrap().join("GitHub");
        fs::create_dir_all(root.join("leetcode/.git")).unwrap();
        fs::create_dir_all(root.join("scroll/.git")).unwrap();
        root
    }

    fn names(board: &Board) -> Vec<String> {
        let mut names: Vec<String> = board
            .catalog
            .projects
            .iter()
            .map(|p| p.name.clone())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn adding_a_scan_root_discovers_its_repos() {
        let f = fixture();
        let svc = service(&f);
        svc.rescan(now()).unwrap();

        let board = svc.add_scan_root(&second_root(&f), now()).unwrap();

        assert_eq!(board.catalog.scan_roots.len(), 2);
        assert_eq!(
            names(&board),
            vec!["Grain", "brainscans", "leetcode", "scroll"]
        );
        assert_eq!(board.health.len(), 4, "the new repos were read too");
        assert_eq!(service(&f).catalog(now()).unwrap(), board.catalog, "saved");
    }

    #[test]
    fn adding_the_same_scan_root_twice_is_refused() {
        let f = fixture();
        let svc = service(&f);

        let result = svc.add_scan_root(&f.desktop, now());

        assert!(matches!(result, Err(ServiceError::Root(_))));
    }

    #[test]
    fn removing_a_scan_root_keeps_only_edited_projects_as_hand_added() {
        let f = fixture();
        let svc = service(&f);
        let board = svc.add_scan_root(&second_root(&f), now()).unwrap();
        let root_id = board.catalog.scan_roots[1].id.clone();
        let leetcode = board
            .catalog
            .projects
            .iter()
            .find(|p| p.name == "leetcode")
            .unwrap();
        let tags = ProjectPatch {
            tags: Some(vec!["dsa".into()]),
            ..Default::default()
        };
        svc.update_project(&leetcode.id, &tags, now()).unwrap();

        let after = svc.remove_scan_root(&root_id, now()).unwrap();

        assert_eq!(names(&after), vec!["Grain", "brainscans", "leetcode"]);
        let kept = after
            .catalog
            .projects
            .iter()
            .find(|p| p.name == "leetcode")
            .unwrap();
        assert_eq!(kept.origin, crate::catalog::Origin::Manual);
        assert_eq!(kept.tags, vec!["dsa".to_string()]);
        assert_eq!(after.catalog.scan_roots.len(), 1);
        assert!(
            after.health.contains_key(&kept.id),
            "a kept Project still has health"
        );
        assert_eq!(after.health.len(), 3, "dropped Projects lose theirs");

        let rescanned = svc.rescan(now()).unwrap();
        assert_eq!(
            names(&rescanned),
            vec!["Grain", "brainscans", "leetcode"],
            "scroll stays gone"
        );
    }

    #[test]
    fn removing_an_unknown_scan_root_is_refused() {
        let f = fixture();

        assert!(matches!(
            service(&f).remove_scan_root("sr_nope", now()),
            Err(ServiceError::Root(_))
        ));
    }

    #[test]
    fn settings_changes_are_saved_and_survive_a_restart() {
        let f = fixture();
        let svc = service(&f);
        let patch = crate::catalog::SettingsPatch {
            default_editor: Some("cursor".into()),
            terminal_profile: Some("Git Bash".into()),
        };

        let board = svc.update_settings(&patch, now()).unwrap();

        assert_eq!(board.catalog.settings.default_editor, "cursor");
        let reloaded = service(&f).catalog(now()).unwrap();
        assert_eq!(reloaded.settings.default_editor, "cursor");
        assert_eq!(
            reloaded.settings.terminal_profile.as_deref(),
            Some("Git Bash")
        );
    }

    #[test]
    fn invalid_settings_are_refused() {
        let f = fixture();
        let patch = crate::catalog::SettingsPatch {
            default_editor: Some("".into()),
            ..Default::default()
        };

        assert!(matches!(
            service(&f).update_settings(&patch, now()),
            Err(ServiceError::Settings(_))
        ));
    }

    #[test]
    fn the_catalog_folder_is_the_stores_folder() {
        let f = fixture();

        assert_eq!(service(&f).catalog_folder(), f.data);
    }

    /// Refuses every repo as "dubious ownership" until `trust_directory` is called.
    struct DistrustfulGit {
        trusted: std::sync::Mutex<Vec<PathBuf>>,
    }

    impl GitReader for DistrustfulGit {
        fn read(&self, repo: &Path) -> Result<GitFacts, GitError> {
            if self.trusted.lock().unwrap().iter().any(|p| p == repo) {
                FakeGit { commit_days_ago: 1 }.read(repo)
            } else {
                Err(GitError::DubiousOwnership(
                    "detected dubious ownership".into(),
                ))
            }
        }

        fn trust_directory(&self, repo: &Path) -> Result<(), GitError> {
            self.trusted.lock().unwrap().push(repo.to_path_buf());
            Ok(())
        }
    }

    #[test]
    fn trusting_a_folder_rereads_its_git_health() {
        let f = fixture();
        let svc = CatalogService::new(
            CatalogStore::new(&f.data),
            vec![("sr_desktop".into(), f.desktop.clone())],
            Box::new(DistrustfulGit {
                trusted: std::sync::Mutex::new(vec![]),
            }),
        );
        let board = svc.rescan(now()).unwrap();
        let id = board.catalog.projects[0].id.clone();
        assert!(matches!(board.health[&id], ProjectHealth::Untrusted { .. }));

        let trusted = svc.trust_folder(&id, now()).unwrap();

        assert!(matches!(trusted.health[&id], ProjectHealth::Repo(_)));
        let other = &board.catalog.projects[1].id;
        assert!(
            matches!(trusted.health[other], ProjectHealth::Untrusted { .. }),
            "only the chosen folder is trusted"
        );
    }

    #[test]
    fn trusting_needs_a_present_project() {
        let f = fixture();
        let svc = service(&f);
        svc.rescan(now()).unwrap();

        assert!(matches!(
            svc.trust_folder("p_nope", now()),
            Err(ServiceError::UnknownProject)
        ));
    }

    #[test]
    fn health_is_empty_before_the_first_scan() {
        let f = fixture();

        assert!(service(&f).board(now()).unwrap().health.is_empty());
    }

    #[test]
    fn rescanning_an_unchanged_disk_does_not_rewrite_the_file() {
        let f = fixture();
        let svc = service(&f);
        svc.rescan(now()).unwrap();
        let path = f.data.join("catalog.json");
        let before = fs::metadata(&path).unwrap().modified().unwrap();

        svc.rescan(now()).unwrap();

        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
    }

    #[test]
    fn a_second_scan_is_refused_while_one_runs() {
        let f = fixture();
        let svc = service(&f);
        svc.scanning.store(true, Ordering::Release);

        assert!(matches!(
            svc.rescan(now()),
            Err(ServiceError::ScanInProgress)
        ));
    }

    #[test]
    fn the_scan_flag_resets_after_a_scan() {
        let f = fixture();
        let svc = service(&f);

        svc.rescan(now()).unwrap();

        assert!(svc.rescan(now()).is_ok());
    }

    #[test]
    fn a_corrupt_catalog_is_reported_not_replaced() {
        let f = fixture();
        fs::create_dir_all(&f.data).unwrap();
        fs::write(f.data.join("catalog.json"), "garbage").unwrap();
        let svc = service(&f);

        assert!(svc.catalog(now()).is_err());
        assert!(svc.rescan(now()).is_err());
        assert_eq!(
            fs::read_to_string(f.data.join("catalog.json")).unwrap(),
            "garbage"
        );
    }
}

/// Manual benchmark against the owner's real folders (read-only; the Catalog goes to a temp dir).
/// Run with `cargo test --release -- --ignored real_scan --nocapture`.
#[cfg(test)]
mod benchmark {
    use super::*;
    use crate::git::CliGit;
    use std::time::Instant;

    #[test]
    #[ignore = "reads the real Desktop; run by hand"]
    fn real_scan_is_fast() {
        let home = PathBuf::from(std::env::var("USERPROFILE").expect("USERPROFILE"));
        let tmp = tempfile::tempdir().unwrap();
        let svc = CatalogService::new(
            CatalogStore::new(tmp.path()),
            vec![
                ("sr_desktop".into(), home.join("Desktop")),
                ("sr_coding".into(), home.join("Desktop").join("Coding")),
                ("sr_github".into(), home.join("Documents").join("GitHub")),
            ],
            Box::new(CliGit::default()),
        );

        let started = Instant::now();
        let board = svc.rescan(Utc::now()).unwrap();
        let elapsed = started.elapsed();

        println!("{} Projects in {elapsed:?}", board.catalog.projects.len());
        assert!(elapsed.as_secs_f64() < 3.0, "scan took {elapsed:?}");
    }

    /// Adds the owner's two non-git folders to a throwaway Catalog (the real one is untouched).
    /// Run with `cargo test --release -- --ignored real_add --nocapture`.
    #[test]
    #[ignore = "reads the real Desktop; run by hand"]
    fn real_add_folders() {
        let desktop =
            PathBuf::from(std::env::var("USERPROFILE").expect("USERPROFILE")).join("Desktop");
        let tmp = tempfile::tempdir().unwrap();
        let svc = CatalogService::new(
            CatalogStore::new(tmp.path()),
            vec![],
            Box::new(CliGit::default()),
        );

        for name in ["bilişim sistemleri analizi ve tasarımı", "Data Engineering"] {
            let started = Instant::now();
            let added = svc.add_folder(&desktop.join(name), Utc::now()).unwrap();
            let elapsed = started.elapsed();
            let p = added
                .board
                .catalog
                .projects
                .iter()
                .find(|p| p.id == added.project_id)
                .unwrap();
            println!(
                "{} | {:?} | status {:?} | last activity {:?} | {:?} | {elapsed:?}",
                p.name, added.board.health[&p.id], p.status, p.last_activity, p.description
            );
            let again = svc.add_folder(&desktop.join(name), Utc::now()).unwrap();
            assert_eq!(again.project_id, added.project_id, "no duplicate");
        }
        assert_eq!(svc.board(Utc::now()).unwrap().catalog.projects.len(), 2);
    }
}
