//! Derived, never-stored facts per Project: git health and Last Activity (docs/spec.md §5).

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::activity::folder_last_activity;
use super::discover::is_repo;
use crate::catalog::Project;
use crate::git::{GitError, GitFacts, GitReader, Head, Operation};

/// At most this many git reads run at once.
pub const MAX_PARALLEL_READS: usize = 8;

/// What the board shows about a Project's folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProjectHealth {
    Repo(RepoHealth),
    NotRepo,
    Missing,
    Error {
        message: String,
    },
    /// git refused the folder: it belongs to another Windows user.
    Untrusted {
        message: String,
    },
    /// git hit Windows' path length limit.
    PathTooLong {
        message: String,
    },
    /// git isn't installed.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoHealth {
    /// Current branch, or `None` when detached.
    pub branch: Option<String>,
    pub detached_at: Option<String>,
    pub operation: Option<Operation>,
    /// Changed tracked files.
    pub changed: usize,
    /// New, untracked files or folders.
    pub untracked: usize,
    /// Commits ahead of upstream, as of the last fetch.
    pub ahead: u32,
    pub upstream: Option<String>,
    pub has_remote: bool,
    /// Has a remote but this branch was never pushed.
    pub not_pushed: bool,
    pub needs_attention: bool,
}

impl RepoHealth {
    pub fn from_facts(facts: &GitFacts) -> Self {
        let s = &facts.status;
        let (branch, detached_at) = match &s.head {
            Head::Branch(name) => (Some(name.clone()), None),
            Head::Detached(id) => (None, Some(id.clone())),
        };
        let not_pushed = facts.has_remote && s.upstream.is_none() && branch.is_some();
        let needs_attention = !s.changed.is_empty()
            || !s.untracked.is_empty()
            || s.ahead > 0
            || not_pushed
            || detached_at.is_some()
            || facts.operation.is_some();
        Self {
            branch,
            detached_at,
            operation: facts.operation,
            changed: s.changed.len(),
            untracked: s.untracked.len(),
            ahead: s.ahead,
            upstream: s.upstream.clone(),
            has_remote: facts.has_remote,
            not_pushed,
            needs_attention,
        }
    }
}

/// Health and freshly derived Last Activity (if any) for one Project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    pub health: ProjectHealth,
    pub last_activity: Option<DateTime<Utc>>,
}

/// Last Activity for a repo: the later of the last commit and the newest changed or untracked file.
pub fn repo_last_activity(repo: &Path, facts: &GitFacts) -> Option<DateTime<Utc>> {
    let newest_file = facts
        .status
        .changed
        .iter()
        .chain(&facts.status.untracked)
        .filter_map(|rel| fs::metadata(repo.join(rel)).and_then(|m| m.modified()).ok())
        .map(DateTime::<Utc>::from)
        .max();
    facts.last_commit.max(newest_file)
}

/// Derives health for one Project.
pub fn derive<G: GitReader + ?Sized>(project: &Project, git: &G) -> Derived {
    if project.missing {
        return Derived {
            health: ProjectHealth::Missing,
            last_activity: None,
        };
    }
    if !is_repo(&project.path) {
        return Derived {
            health: ProjectHealth::NotRepo,
            last_activity: folder_last_activity(&project.path),
        };
    }
    match git.read(&project.path) {
        Ok(facts) => Derived {
            last_activity: repo_last_activity(&project.path, &facts),
            health: ProjectHealth::Repo(RepoHealth::from_facts(&facts)),
        },
        Err(GitError::DubiousOwnership(message)) => Derived {
            health: ProjectHealth::Untrusted { message },
            last_activity: None,
        },
        Err(GitError::PathTooLong(message)) => Derived {
            health: ProjectHealth::PathTooLong { message },
            last_activity: None,
        },
        // Without git, Last Activity uses the non-git rule (spec §5.5).
        Err(GitError::NotInstalled) => Derived {
            health: ProjectHealth::Unavailable,
            last_activity: folder_last_activity(&project.path),
        },
        Err(e) => Derived {
            health: ProjectHealth::Error {
                message: e.to_string(),
            },
            last_activity: None,
        },
    }
}

/// Derives health for every Project, [`MAX_PARALLEL_READS`] at a time. Keyed by Project id.
pub fn derive_all<G: GitReader + ?Sized>(
    projects: &[Project],
    git: &G,
) -> HashMap<String, Derived> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new(HashMap::with_capacity(projects.len()));
    let workers = MAX_PARALLEL_READS.min(projects.len());
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(project) = projects.get(i) else {
                        break;
                    };
                    let derived = derive(project, git);
                    results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(project.id.clone(), derived);
                }
            });
        }
    });
    results.into_inner().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Origin;
    use crate::git::StatusInfo;
    use crate::status::ProjectStatus;
    use std::path::PathBuf;

    fn facts(head: Head) -> GitFacts {
        GitFacts {
            status: StatusInfo {
                head,
                upstream: Some("origin/main".into()),
                ahead: 0,
                changed: vec![],
                untracked: vec![],
            },
            has_remote: true,
            last_commit: Some("2026-11-01T00:00:00Z".parse().unwrap()),
            operation: None,
        }
    }

    fn main_branch() -> GitFacts {
        facts(Head::Branch("main".into()))
    }

    fn project(id: &str, path: &Path) -> Project {
        Project {
            id: id.into(),
            path: path.to_path_buf(),
            name: id.into(),
            origin: Origin::Discovered,
            scan_root_id: None,
            status: ProjectStatus::Active,
            tags: vec![],
            description: String::new(),
            description_edited: false,
            suggestion_dismissed_at: None,
            status_edited: false,
            missing: false,
            missing_since: None,
            last_activity: None,
            added_at: "2026-12-01T00:00:00Z".parse().unwrap(),
        }
    }

    struct FakeGit(Result<GitFacts, GitError>);
    impl GitReader for FakeGit {
        fn read(&self, _repo: &Path) -> Result<GitFacts, GitError> {
            self.0.clone()
        }
    }

    #[test]
    fn clean_branch_needs_no_attention() {
        let h = RepoHealth::from_facts(&main_branch());

        assert_eq!(h.branch.as_deref(), Some("main"));
        assert!(!h.needs_attention && !h.not_pushed);
    }

    #[test]
    fn uncommitted_or_untracked_or_ahead_needs_attention() {
        let mut dirty = main_branch();
        dirty.status.changed = vec![PathBuf::from("a")];
        let mut new_file = main_branch();
        new_file.status.untracked = vec![PathBuf::from("b")];
        let mut ahead = main_branch();
        ahead.status.ahead = 1;

        for f in [dirty, new_file, ahead] {
            assert!(RepoHealth::from_facts(&f).needs_attention);
        }
    }

    #[test]
    fn no_remote_is_quiet_but_remote_without_upstream_is_not_pushed() {
        let mut local_only = main_branch();
        local_only.has_remote = false;
        local_only.status.upstream = None;
        let mut never_pushed = main_branch();
        never_pushed.status.upstream = None;

        let quiet = RepoHealth::from_facts(&local_only);
        let loud = RepoHealth::from_facts(&never_pushed);

        assert!(!quiet.needs_attention && !quiet.not_pushed);
        assert!(loud.needs_attention && loud.not_pushed);
    }

    #[test]
    fn detached_head_and_merges_need_attention() {
        let detached = RepoHealth::from_facts(&facts(Head::Detached("a1b2c3d".into())));
        let mut merging = main_branch();
        merging.operation = Some(Operation::Merge);

        assert_eq!(detached.detached_at.as_deref(), Some("a1b2c3d"));
        assert!(detached.needs_attention);
        assert!(RepoHealth::from_facts(&merging).needs_attention);
    }

    #[test]
    fn last_activity_prefers_a_newer_changed_file_over_the_commit() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("edited.py"), "x").unwrap();
        let mut f = main_branch();
        f.status.changed = vec![PathBuf::from("edited.py")];

        let when = repo_last_activity(tmp.path(), &f).unwrap();

        assert!(
            when > f.last_commit.unwrap(),
            "the just-written file is newer than Nov 1"
        );
    }

    #[test]
    fn last_activity_falls_back_to_the_commit_and_skips_deleted_files() {
        let tmp = tempfile::tempdir().unwrap();
        let mut f = main_branch();
        f.status.changed = vec![PathBuf::from("deleted.py")];

        assert_eq!(repo_last_activity(tmp.path(), &f), f.last_commit);
    }

    #[test]
    fn missing_and_non_repo_folders_skip_git() {
        let tmp = tempfile::tempdir().unwrap();
        let mut gone = project("p_1", &tmp.path().join("gone"));
        gone.missing = true;
        let plain = project("p_2", tmp.path());
        let git = FakeGit(Err(GitError::Failed("should not be called".into())));

        assert_eq!(derive(&gone, &git).health, ProjectHealth::Missing);
        assert_eq!(derive(&plain, &git).health, ProjectHealth::NotRepo);
    }

    #[test]
    fn a_plain_folder_takes_last_activity_from_its_files() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("notes.md"), "x").unwrap();
        let plain = project("p_1", tmp.path());
        let git = FakeGit(Err(GitError::Failed("should not be called".into())));

        let d = derive(&plain, &git);

        assert_eq!(d.health, ProjectHealth::NotRepo);
        assert!(d.last_activity.is_some(), "the newest file's time");
    }

    #[test]
    fn without_git_a_repo_falls_back_to_the_file_walk() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join(".git")).unwrap();
        fs::write(tmp.path().join("main.py"), "x").unwrap();
        let p = project("p_1", tmp.path());

        let d = derive(&p, &FakeGit(Err(GitError::NotInstalled)));

        assert_eq!(d.health, ProjectHealth::Unavailable);
        assert!(
            d.last_activity.is_some(),
            "spec §5.5: Last Activity uses the non-git rule"
        );
    }

    #[test]
    fn git_errors_become_health_states() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join(".git")).unwrap();
        let p = project("p_1", tmp.path());

        let missing_git = derive(&p, &FakeGit(Err(GitError::NotInstalled)));
        let broken = derive(&p, &FakeGit(Err(GitError::TimedOut)));

        assert_eq!(missing_git.health, ProjectHealth::Unavailable);
        assert!(
            matches!(broken.health, ProjectHealth::Error { ref message } if message.contains("too long"))
        );
    }

    #[test]
    fn owner_mismatch_and_long_paths_get_their_own_states() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join(".git")).unwrap();
        let p = project("p_1", tmp.path());

        let untrusted = derive(
            &p,
            &FakeGit(Err(GitError::DubiousOwnership("dubious".into()))),
        );
        let too_long = derive(&p, &FakeGit(Err(GitError::PathTooLong("too long".into()))));

        assert_eq!(
            untrusted.health,
            ProjectHealth::Untrusted {
                message: "dubious".into()
            }
        );
        assert_eq!(
            too_long.health,
            ProjectHealth::PathTooLong {
                message: "too long".into()
            }
        );
        assert_eq!(
            serde_json::to_value(&untrusted.health).unwrap()["kind"],
            "untrusted"
        );
        assert_eq!(
            serde_json::to_value(&too_long.health).unwrap()["kind"],
            "pathTooLong"
        );
    }

    #[test]
    fn derive_all_covers_every_project() {
        let tmp = tempfile::tempdir().unwrap();
        let projects: Vec<Project> = (0..20)
            .map(|i| {
                let dir = tmp.path().join(format!("r{i}"));
                fs::create_dir_all(dir.join(".git")).unwrap();
                project(&format!("p_{i}"), &dir)
            })
            .collect();

        let all = derive_all(&projects, &FakeGit(Ok(main_branch())));

        assert_eq!(all.len(), 20);
        assert!(
            all.values()
                .all(|d| matches!(d.health, ProjectHealth::Repo(_)))
        );
    }

    #[test]
    fn serializes_with_a_kind_tag_for_the_ui() {
        let json =
            serde_json::to_value(ProjectHealth::Repo(RepoHealth::from_facts(&main_branch())))
                .unwrap();

        assert_eq!(json["kind"], "repo");
        assert_eq!(json["branch"], "main");
        assert_eq!(json["needsAttention"], false);
        assert_eq!(
            serde_json::to_value(ProjectHealth::NotRepo).unwrap()["kind"],
            "notRepo"
        );
    }
}
