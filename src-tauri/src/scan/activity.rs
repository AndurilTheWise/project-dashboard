//! Last Activity for folders git can't describe (docs/spec.md §5.4): the newest file
//! modification time, found by a bounded walk.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};

use super::discover::SKIPPED_DIRS;

/// The walk stops after visiting this many entries (files and folders) and keeps the newest time seen.
pub const WALK_ENTRY_CAP: usize = 20_000;

/// Newest file modification time under `dir`, skipping hidden and build folders
/// ([`SKIPPED_DIRS`]) and links. `None` when the folder holds no readable files.
pub fn folder_last_activity(dir: &Path) -> Option<DateTime<Utc>> {
    newest_file_time(dir, WALK_ENTRY_CAP).map(DateTime::<Utc>::from)
}

fn newest_file_time(dir: &Path, cap: usize) -> Option<SystemTime> {
    let mut newest: Option<SystemTime> = None;
    let mut visited = 0usize;
    let mut pending: Vec<PathBuf> = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            if visited >= cap {
                return newest;
            }
            visited += 1;
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                if !is_skipped(&entry.file_name().to_string_lossy()) {
                    pending.push(entry.path());
                }
            } else if let Ok(modified) = entry.metadata().and_then(|m| m.modified()) {
                newest = newest.max(Some(modified));
            }
        }
    }
    newest
}

fn is_skipped(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIRS.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::time::Duration;

    fn days_ago(days: u64) -> SystemTime {
        SystemTime::now() - Duration::from_secs(days * 24 * 3600)
    }

    /// Writes a file and back-dates its modification time.
    fn file_at(root: &Path, rel: &str, modified: SystemTime) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let f = File::create(&path).unwrap();
        f.set_modified(modified).unwrap();
    }

    #[test]
    fn finds_the_newest_file_at_any_depth() {
        let tmp = tempfile::tempdir().unwrap();
        file_at(tmp.path(), "notes.md", days_ago(30));
        file_at(tmp.path(), "week1/slides/deck.pptx", days_ago(3));
        file_at(tmp.path(), "week2/hw.docx", days_ago(10));

        let newest = newest_file_time(tmp.path(), WALK_ENTRY_CAP).unwrap();

        let three = days_ago(3);
        let diff = three
            .duration_since(newest)
            .unwrap_or_else(|e| e.duration());
        assert!(diff < Duration::from_secs(5), "picked the 3-day-old file");
    }

    #[test]
    fn skips_hidden_and_build_folders() {
        let tmp = tempfile::tempdir().unwrap();
        file_at(tmp.path(), "report.pdf", days_ago(100));
        for skipped in [
            "node_modules/x.js",
            ".venv/lib/site.py",
            "venv/a.py",
            "target/debug/app.exe",
            "dist/bundle.js",
            "build/out.o",
            "__pycache__/m.pyc",
            ".cache/blob",
        ] {
            file_at(tmp.path(), skipped, days_ago(1));
        }

        let newest = newest_file_time(tmp.path(), WALK_ENTRY_CAP).unwrap();

        assert!(newest < days_ago(99), "only report.pdf counts");
    }

    #[test]
    fn stops_at_the_entry_cap_and_keeps_the_newest_seen() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..50 {
            file_at(tmp.path(), &format!("f{i:02}.txt"), days_ago(10));
        }

        let capped = newest_file_time(tmp.path(), 10);
        let none_allowed = newest_file_time(tmp.path(), 0);

        assert!(
            capped.is_some(),
            "the newest time seen before the cap is kept"
        );
        assert_eq!(none_allowed, None);
    }

    #[test]
    fn the_cap_counts_folders_too() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..20 {
            fs::create_dir_all(tmp.path().join(format!("empty{i:02}"))).unwrap();
        }
        file_at(tmp.path(), "zz/late.txt", days_ago(1));

        // 20 empty folders plus `zz` fill a cap of 21 before `late.txt` is reached.
        assert_eq!(newest_file_time(tmp.path(), 21), None);
    }

    #[test]
    fn empty_or_unreadable_folders_have_no_activity() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("only/folders")).unwrap();

        assert_eq!(folder_last_activity(tmp.path()), None);
        assert_eq!(folder_last_activity(&tmp.path().join("nope")), None);
    }

    #[test]
    fn handles_non_ascii_names() {
        let tmp = tempfile::tempdir().unwrap();
        file_at(tmp.path(), "bilişim sistemleri/ödev ı.docx", days_ago(2));

        assert!(folder_last_activity(tmp.path()).is_some());
    }
}
