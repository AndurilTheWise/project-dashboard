//! Parsing `git status --porcelain=v2 --branch -z` (docs/spec.md §5.1–§5.2).
//!
//! With `-z`, every record ends in NUL and paths are never quoted, so
//! non-ASCII names (e.g. Turkish) come through as-is.

use std::path::PathBuf;

/// Where HEAD points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    /// On a branch (possibly with no commits yet).
    Branch(String),
    /// Detached at this short commit id.
    Detached(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusInfo {
    pub head: Head,
    /// The upstream branch, e.g. `origin/main`, when one is set.
    pub upstream: Option<String>,
    /// Commits ahead of the upstream, as of this PC's last fetch.
    pub ahead: u32,
    /// Tracked files with changes (modified, added, deleted, renamed, conflicted), relative to the repo.
    pub changed: Vec<PathBuf>,
    /// Untracked files or folders (gitignored ones are never listed), relative to the repo.
    pub untracked: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unexpected git status output: {0}")]
pub struct ParseError(String);

const SHORT_OID_LEN: usize = 7;

pub fn parse_status(output: &str) -> Result<StatusInfo, ParseError> {
    let mut oid: Option<String> = None;
    let mut head_name: Option<String> = None;
    let mut upstream = None;
    let mut ahead = 0;
    let mut changed = Vec::new();
    let mut untracked = Vec::new();

    let mut records = output.split('\0').filter(|r| !r.is_empty());
    while let Some(record) = records.next() {
        if let Some(header) = record.strip_prefix("# ") {
            let (key, value) = header.split_once(' ').unwrap_or((header, ""));
            match key {
                "branch.oid" => oid = Some(value.to_string()),
                "branch.head" => head_name = Some(value.to_string()),
                "branch.upstream" => upstream = Some(value.to_string()),
                "branch.ab" => ahead = parse_ahead(value)?,
                _ => {}
            }
            continue;
        }
        match record.as_bytes().first() {
            Some(b'1') => changed.push(path_field(record, 9)?),
            Some(b'2') => {
                changed.push(path_field(record, 10)?);
                // A rename/copy record is followed by its original path; skip it.
                records.next();
            }
            Some(b'u') => changed.push(path_field(record, 11)?),
            Some(b'?') => untracked.push(PathBuf::from(&record[2..])),
            Some(b'!') => {}
            _ => return Err(ParseError(format!("unknown record {record:?}"))),
        }
    }

    let head = match head_name.as_deref() {
        Some("(detached)") => {
            let oid = oid.unwrap_or_default();
            Head::Detached(oid.chars().take(SHORT_OID_LEN).collect())
        }
        Some(name) => Head::Branch(name.to_string()),
        None => return Err(ParseError("missing branch.head".into())),
    };
    Ok(StatusInfo {
        head,
        upstream,
        ahead,
        changed,
        untracked,
    })
}

/// `+3 -1` → 3.
fn parse_ahead(value: &str) -> Result<u32, ParseError> {
    value
        .split_whitespace()
        .find_map(|part| part.strip_prefix('+'))
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| ParseError(format!("bad branch.ab {value:?}")))
}

/// The path is the last of `fields` space-separated fields; it may itself contain spaces.
fn path_field(record: &str, fields: usize) -> Result<PathBuf, ParseError> {
    record
        .splitn(fields, ' ')
        .nth(fields - 1)
        .map(PathBuf::from)
        .ok_or_else(|| ParseError(format!("short record {record:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(lines: &[&str]) -> String {
        lines.iter().map(|l| format!("{l}\0")).collect()
    }

    #[test]
    fn parses_a_clean_branch_with_upstream() {
        let out = z(&[
            "# branch.oid 9b98d6e0a574",
            "# branch.head main",
            "# branch.upstream origin/main",
            "# branch.ab +0 -0",
        ]);

        let s = parse_status(&out).unwrap();

        assert_eq!(s.head, Head::Branch("main".into()));
        assert_eq!(s.upstream.as_deref(), Some("origin/main"));
        assert_eq!(s.ahead, 0);
        assert!(s.changed.is_empty() && s.untracked.is_empty());
    }

    #[test]
    fn counts_changed_and_untracked_like_brainscans() {
        let out = z(&[
            "# branch.oid 9b98d6e0",
            "# branch.head main",
            "# branch.upstream origin/main",
            "# branch.ab +0 -0",
            "1 .M N... 100644 100644 100644 f1ea544a f1ea544a brainscan/config.py",
            "1 .M N... 100644 100644 100644 a09fed8a a09fed8a brainscan/dataset.py",
            "? brainscan/evaluate_types.py",
            "? tests/test_tumor_types.py",
        ]);

        let s = parse_status(&out).unwrap();

        assert_eq!(
            s.changed,
            vec![
                PathBuf::from("brainscan/config.py"),
                PathBuf::from("brainscan/dataset.py")
            ]
        );
        assert_eq!(s.untracked.len(), 2);
    }

    #[test]
    fn reads_ahead_count() {
        let out = z(&[
            "# branch.oid 2d8f6acf",
            "# branch.head main",
            "# branch.upstream origin/main",
            "# branch.ab +1 -4",
        ]);

        assert_eq!(parse_status(&out).unwrap().ahead, 1);
    }

    #[test]
    fn no_upstream_means_none_and_zero_ahead() {
        let out = z(&["# branch.oid afe4b7e6", "# branch.head main"]);

        let s = parse_status(&out).unwrap();

        assert_eq!(s.upstream, None);
        assert_eq!(s.ahead, 0);
    }

    #[test]
    fn detached_head_uses_short_commit_id() {
        let out = z(&["# branch.oid a1b2c3d4e5f6a7b8", "# branch.head (detached)"]);

        assert_eq!(
            parse_status(&out).unwrap().head,
            Head::Detached("a1b2c3d".into())
        );
    }

    #[test]
    fn a_new_repo_with_no_commits_is_still_on_its_branch() {
        let out = z(&[
            "# branch.oid (initial)",
            "# branch.head main",
            "? notes.txt",
        ]);

        let s = parse_status(&out).unwrap();

        assert_eq!(s.head, Head::Branch("main".into()));
        assert_eq!(s.untracked, vec![PathBuf::from("notes.txt")]);
    }

    #[test]
    fn paths_with_spaces_renames_and_conflicts() {
        let out = z(&[
            "# branch.oid abc",
            "# branch.head main",
            "1 M. N... 100644 100644 100644 aaa bbb my notes/a file.md",
            "2 R. N... 100644 100644 100644 aaa bbb R100 new name.rs",
            "old name.rs",
            "u UU N... 100644 100644 100644 100644 aaa bbb ccc conflict.txt",
            "? bilişim/ödev.docx",
        ]);

        let s = parse_status(&out).unwrap();

        assert_eq!(
            s.changed,
            vec![
                PathBuf::from("my notes/a file.md"),
                PathBuf::from("new name.rs"),
                PathBuf::from("conflict.txt")
            ]
        );
        assert_eq!(s.untracked, vec![PathBuf::from("bilişim/ödev.docx")]);
    }

    #[test]
    fn rejects_output_without_a_head() {
        assert!(parse_status(&z(&["? x"])).is_err());
    }
}
