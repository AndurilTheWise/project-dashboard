//! [`GitReader`] that shells out to the installed `git` (decision in #5).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};

use super::porcelain::parse_status;
use super::{GitError, GitFacts, GitReader, Operation};

/// Per-call limit so one stuck repo can't stall the board.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(5);

#[derive(Debug, Clone)]
pub struct CliGit {
    program: PathBuf,
    timeout: Duration,
}

impl Default for CliGit {
    fn default() -> Self {
        Self {
            program: PathBuf::from("git"),
            timeout: CALL_TIMEOUT,
        }
    }
}

impl CliGit {
    #[cfg(test)]
    pub fn with_program(program: impl Into<PathBuf>, timeout: Duration) -> Self {
        Self {
            program: program.into(),
            timeout,
        }
    }

    /// Runs `git <args>` in `repo` and returns stdout.
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, GitError> {
        let mut command = Command::new(&self.program);
        command
            .arg("--no-optional-locks")
            .args(args)
            .current_dir(repo)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        crate::process::hide_console_window(&mut command);
        run_with_timeout(command, self.timeout)
    }
}

/// Spawns `command`, kills it if it outlives `timeout`, and returns stdout on success.
fn run_with_timeout(mut command: Command, timeout: Duration) -> Result<String, GitError> {
    let mut child = command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => GitError::NotInstalled,
        _ => GitError::Failed(e.to_string()),
    })?;
    // Drain pipes on threads so a chatty process can't block on a full pipe.
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(GitError::TimedOut);
            }
            Ok(None) => thread::sleep(POLL_INTERVAL),
            Err(e) => return Err(GitError::Failed(e.to_string())),
        }
    };
    let out = stdout.join().unwrap_or_default();
    if status.success() {
        Ok(out)
    } else {
        let err = stderr.join().unwrap_or_default();
        Err(classify(err.trim()))
    }
}

impl GitReader for CliGit {
    fn trust_directory(&self, repo: &Path) -> Result<(), GitError> {
        let value = safe_directory_value(repo);
        self.run(
            repo,
            &["config", "--global", "--add", "safe.directory", &value],
        )
        .map(|_| ())
    }

    fn read(&self, repo: &Path) -> Result<GitFacts, GitError> {
        let status =
            parse_status(&self.run(repo, &["status", "--porcelain=v2", "--branch", "-z"])?)
                .map_err(|e| GitError::Failed(e.to_string()))?;
        let has_remote = !self.run(repo, &["remote"])?.trim().is_empty();
        // `log` fails in a repo with no commits; that just means there's no commit date.
        let last_commit = self
            .run(repo, &["log", "-1", "--format=%cI"])
            .ok()
            .and_then(|out| DateTime::parse_from_rfc3339(out.trim()).ok())
            .map(|d| d.with_timezone(&Utc));
        Ok(GitFacts {
            status,
            has_remote,
            last_commit,
            operation: operation_in_progress(repo),
        })
    }
}

/// Sorts git's stderr into the cases the board explains differently (docs/spec.md §5.5).
fn classify(stderr: &str) -> GitError {
    if stderr.contains("dubious ownership") {
        GitError::DubiousOwnership(stderr.to_string())
    } else if stderr.contains("Filename too long") {
        GitError::PathTooLong(stderr.to_string())
    } else {
        GitError::Failed(stderr.to_string())
    }
}

/// git on Windows matches `safe.directory` entries written with forward slashes.
pub fn safe_directory_value(repo: &Path) -> String {
    repo.to_string_lossy().replace('\\', "/")
}

fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// Looks for git's own markers of a stopped merge or rebase.
fn operation_in_progress(repo: &Path) -> Option<Operation> {
    let git_dir = git_dir(repo)?;
    if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
        Some(Operation::Rebase)
    } else if git_dir.join("MERGE_HEAD").exists() {
        Some(Operation::Merge)
    } else {
        None
    }
}

/// `.git` is usually a folder; in worktrees and submodules it's a file saying `gitdir: <path>`.
fn git_dir(repo: &Path) -> Option<PathBuf> {
    let dot_git = repo.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git);
    }
    let text = fs::read_to_string(&dot_git).ok()?;
    let target = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
    Some(if target.is_absolute() {
        target
    } else {
        repo.join(target)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::Head;

    /// Runs real git for test setup, with a fixed identity.
    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?} failed");
    }

    fn repo_with_commit() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        git(tmp.path(), &["init", "-q", "-b", "main"]);
        fs::write(tmp.path().join("a.txt"), "one").unwrap();
        git(tmp.path(), &["add", "."]);
        git(tmp.path(), &["commit", "-q", "-m", "first"]);
        tmp
    }

    #[test]
    fn reads_a_real_repo() {
        let repo = repo_with_commit();
        fs::write(repo.path().join("a.txt"), "two").unwrap();
        fs::write(repo.path().join("new.txt"), "x").unwrap();

        let facts = CliGit::default().read(repo.path()).unwrap();

        assert_eq!(facts.status.head, Head::Branch("main".into()));
        assert_eq!(facts.status.changed.len(), 1);
        assert_eq!(facts.status.untracked.len(), 1);
        assert!(!facts.has_remote);
        assert!(facts.last_commit.is_some());
        assert_eq!(facts.operation, None);
    }

    #[test]
    fn a_repo_with_no_commits_has_no_commit_date() {
        let tmp = tempfile::tempdir().unwrap();
        git(tmp.path(), &["init", "-q", "-b", "main"]);

        let facts = CliGit::default().read(tmp.path()).unwrap();

        assert_eq!(facts.last_commit, None);
    }

    #[test]
    fn detects_a_remote_without_an_upstream() {
        let repo = repo_with_commit();
        git(
            repo.path(),
            &["remote", "add", "origin", "https://example.com/x.git"],
        );

        let facts = CliGit::default().read(repo.path()).unwrap();

        assert!(facts.has_remote);
        assert_eq!(facts.status.upstream, None);
    }

    #[test]
    fn detects_detached_head() {
        let repo = repo_with_commit();
        git(repo.path(), &["checkout", "-q", "--detach"]);

        let facts = CliGit::default().read(repo.path()).unwrap();

        assert!(matches!(facts.status.head, Head::Detached(ref id) if id.len() == 7));
    }

    #[test]
    fn detects_a_merge_in_progress() {
        let repo = repo_with_commit();
        fs::write(repo.path().join(".git").join("MERGE_HEAD"), "abc").unwrap();

        assert_eq!(operation_in_progress(repo.path()), Some(Operation::Merge));
    }

    #[test]
    fn missing_git_program_reports_not_installed() {
        let repo = repo_with_commit();
        let git = CliGit::with_program("definitely-not-git-xyz", CALL_TIMEOUT);

        assert_eq!(git.read(repo.path()), Err(GitError::NotInstalled));
    }

    #[test]
    fn a_folder_that_is_not_a_repo_fails_with_gits_message() {
        let tmp = tempfile::tempdir().unwrap();

        let err = CliGit::default().read(tmp.path()).unwrap_err();

        assert!(matches!(err, GitError::Failed(msg) if msg.contains("not a git repository")));
    }

    #[test]
    fn classifies_dubious_ownership_and_long_paths() {
        let owner = "fatal: detected dubious ownership in repository at 'C:/x'";
        let long = "error: unable to create file a/b/c: Filename too long";

        assert!(matches!(classify(owner), GitError::DubiousOwnership(m) if m == owner));
        assert!(matches!(classify(long), GitError::PathTooLong(_)));
        assert!(matches!(
            classify("fatal: bad object HEAD"),
            GitError::Failed(_)
        ));
    }

    #[test]
    fn safe_directory_uses_forward_slashes() {
        assert_eq!(
            safe_directory_value(Path::new(r"C:\Users\o\Desktop\bilişim sistemleri")),
            "C:/Users/o/Desktop/bilişim sistemleri"
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_hung_call_is_killed_at_the_timeout() {
        // `ping -n 30` runs for ~30 s, standing in for a git that never answers.
        let mut slow = Command::new("ping");
        slow.args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let started = Instant::now();
        let result = run_with_timeout(slow, Duration::from_millis(200));

        assert_eq!(result, Err(GitError::TimedOut));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
