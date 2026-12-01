//! Reading local git facts for a Project (docs/spec.md §5).
//!
//! Behind the [`GitReader`] trait so a pure-Rust backend (gix) could replace the CLI later (#5).

pub mod cli;
pub mod porcelain;

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::Serialize;

pub use cli::CliGit;
pub use porcelain::{Head, StatusInfo};

/// A merge or rebase stopped half-way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    Merge,
    Rebase,
}

/// Everything the board needs to know about one repo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitFacts {
    pub status: StatusInfo,
    pub has_remote: bool,
    /// Committer date of HEAD; `None` in a repo with no commits yet.
    pub last_commit: Option<DateTime<Utc>>,
    pub operation: Option<Operation>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GitError {
    #[error("git isn't installed")]
    NotInstalled,
    #[error("git took too long to answer")]
    TimedOut,
    /// git refuses repos owned by another Windows user ("dubious ownership").
    #[error("{0}")]
    DubiousOwnership(String),
    /// "Filename too long": the repo needs `core.longpaths`.
    #[error("{0}")]
    PathTooLong(String),
    #[error("{0}")]
    Failed(String),
}

pub trait GitReader: Sync {
    fn read(&self, repo: &Path) -> Result<GitFacts, GitError>;

    /// Adds `repo` to git's global `safe.directory` list ("Trust this folder").
    fn trust_directory(&self, _repo: &Path) -> Result<(), GitError> {
        Err(GitError::Failed(
            "trusting folders isn't supported here".into(),
        ))
    }
}
