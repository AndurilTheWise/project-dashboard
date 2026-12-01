//! Finding git repos beneath Scan Roots (docs/spec.md §4.2).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// How many folder levels below a Scan Root are searched.
pub const MAX_DEPTH: usize = 3;

/// Folder names never descended into (besides hidden ones, which start with `.`).
pub const SKIPPED_DIRS: [&str; 7] = [
    "node_modules",
    ".venv",
    "venv",
    "target",
    "dist",
    "build",
    "__pycache__",
];

/// A git repo found beneath a Scan Root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundRepo {
    pub path: PathBuf,
    pub scan_root_id: String,
}

/// The Scan Root fields discovery needs.
pub struct RootToScan<'a> {
    pub id: &'a str,
    pub path: &'a Path,
}

/// Finds repos under every root, de-duplicated by [`path_key`]. The first root to reach a repo wins.
pub fn discover(roots: &[RootToScan<'_>]) -> Vec<FoundRepo> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for root in roots {
        for path in repos_under(root.path) {
            if seen.insert(path_key(&path)) {
                found.push(FoundRepo {
                    path,
                    scan_root_id: root.id.to_string(),
                });
            }
        }
    }
    found
}

/// Repos at or below `root`, up to [`MAX_DEPTH`] levels down. Never descends into a repo.
fn repos_under(root: &Path) -> Vec<PathBuf> {
    let mut repos = Vec::new();
    let mut frontier = vec![root.to_path_buf()];
    for depth in 0..=MAX_DEPTH {
        let mut next = Vec::new();
        for dir in frontier {
            if is_repo(&dir) {
                repos.push(dir);
            } else if depth < MAX_DEPTH {
                next.extend(child_dirs(&dir));
            }
        }
        frontier = next;
    }
    repos.sort();
    repos
}

/// A folder is a repo when it holds `.git` (a directory, or a file for worktrees).
pub fn is_repo(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// Sub-folders worth searching. Unreadable folders, links/junctions, hidden and skipped folders are left out.
fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_type()
                .is_ok_and(|t| t.is_dir() && !t.is_symlink())
        })
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            !name.starts_with('.') && !SKIPPED_DIRS.contains(&name.as_ref())
        })
        .map(|entry| entry.path())
        .collect()
}

/// Comparison key for paths: Windows paths are case-insensitive and may carry a trailing separator.
pub fn path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mkdirs(root: &Path, rel: &str) -> PathBuf {
        let p = root.join(rel);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn found_names(root: &Path) -> Vec<String> {
        discover(&[RootToScan {
            id: "sr_1",
            path: root,
        }])
        .into_iter()
        .map(|r| {
            r.path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
    }

    #[test]
    fn finds_repos_up_to_three_levels_deep() {
        let tmp = tempfile::tempdir().unwrap();
        mkdirs(tmp.path(), "a/.git");
        mkdirs(tmp.path(), "x/y/b/.git");
        mkdirs(tmp.path(), "x/y/z/too-deep/.git");

        let mut names = found_names(tmp.path());
        names.sort();

        assert_eq!(names, vec!["a", "x/y/b"]);
    }

    #[test]
    fn does_not_descend_into_a_repo() {
        let tmp = tempfile::tempdir().unwrap();
        mkdirs(tmp.path(), "Grain/.git");
        mkdirs(tmp.path(), "Grain/vendor/inner/.git");

        assert_eq!(found_names(tmp.path()), vec!["Grain"]);
    }

    #[test]
    fn a_scan_root_that_is_a_repo_is_itself_the_project() {
        let tmp = tempfile::tempdir().unwrap();
        mkdirs(tmp.path(), ".git");
        mkdirs(tmp.path(), "sub/.git");

        assert_eq!(found_names(tmp.path()), vec![""]);
    }

    #[test]
    fn skips_hidden_and_build_folders() {
        let tmp = tempfile::tempdir().unwrap();
        mkdirs(tmp.path(), "node_modules/pkg/.git");
        mkdirs(tmp.path(), ".cache/thing/.git");
        mkdirs(tmp.path(), "target/x/.git");
        mkdirs(tmp.path(), "real/.git");

        assert_eq!(found_names(tmp.path()), vec!["real"]);
    }

    #[test]
    fn a_git_file_marks_a_repo_too() {
        let tmp = tempfile::tempdir().unwrap();
        let wt = mkdirs(tmp.path(), "worktree");
        fs::write(wt.join(".git"), "gitdir: elsewhere").unwrap();

        assert_eq!(found_names(tmp.path()), vec!["worktree"]);
    }

    #[test]
    fn overlapping_roots_report_each_repo_once_under_the_first_root() {
        let tmp = tempfile::tempdir().unwrap();
        let desktop = tmp.path();
        let coding = mkdirs(desktop, "Coding");
        mkdirs(desktop, "Coding/sql/.git");

        let found = discover(&[
            RootToScan {
                id: "desktop",
                path: desktop,
            },
            RootToScan {
                id: "coding",
                path: &coding,
            },
        ]);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].scan_root_id, "desktop");
    }

    #[test]
    fn missing_root_yields_nothing() {
        let tmp = tempfile::tempdir().unwrap();

        assert!(found_names(&tmp.path().join("nope")).is_empty());
    }

    #[test]
    fn path_key_ignores_case_and_trailing_separator() {
        assert_eq!(
            path_key(Path::new(r"C:\Users\Owner\Desktop\Grain\")),
            path_key(Path::new(r"c:\users\owner\desktop\grain"))
        );
    }

    #[test]
    fn handles_non_ascii_folder_names() {
        let tmp = tempfile::tempdir().unwrap();
        mkdirs(tmp.path(), "bilişim sistemleri/.git");

        assert_eq!(found_names(tmp.path()), vec!["bilişim sistemleri"]);
    }
}
