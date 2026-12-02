//! Reading and writing `catalog.json` safely (docs/spec.md §3).
//!
//! - Saves are atomic: write a temp file, flush it to disk, then rename over the old file.
//! - Before the first save of each day, the current file is copied to
//!   `backups/catalog-YYYY-MM-DD.json`; only the newest [`BACKUPS_KEPT`] are kept.
//! - A file that can't be parsed is never overwritten: loading returns an error instead.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;

use super::model::{Catalog, SCHEMA_VERSION};

pub const CATALOG_FILE: &str = "catalog.json";
pub const BACKUP_DIR: &str = "backups";
pub const BACKUPS_KEPT: usize = 7;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("couldn't read or write the Catalog: {0}")]
    Io(#[from] std::io::Error),
    #[error("the Catalog file is not valid JSON ({0}); it was left untouched")]
    Corrupt(serde_json::Error),
    #[error(
        "the Catalog was written by a newer version of the app (schema {found}, this app reads {supported}); it was left untouched"
    )]
    TooNew { found: u32, supported: u32 },
    #[error("couldn't encode the Catalog: {0}")]
    Encode(serde_json::Error),
}

/// Where the Catalog and its backups live.
#[derive(Debug, Clone)]
pub struct CatalogStore {
    dir: PathBuf,
}

impl CatalogStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The folder holding `catalog.json` and its backups.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn catalog_path(&self) -> PathBuf {
        self.dir.join(CATALOG_FILE)
    }

    fn backup_dir(&self) -> PathBuf {
        self.dir.join(BACKUP_DIR)
    }

    /// Loads the Catalog, or `None` if there is no file yet.
    pub fn load(&self) -> Result<Option<Catalog>, StoreError> {
        let path = self.catalog_path();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let catalog: Catalog = serde_json::from_str(&text).map_err(StoreError::Corrupt)?;
        if catalog.schema_version > SCHEMA_VERSION {
            return Err(StoreError::TooNew {
                found: catalog.schema_version,
                supported: SCHEMA_VERSION,
            });
        }
        Ok(Some(catalog))
    }

    /// Saves the Catalog atomically, taking the day's safety copy first.
    pub fn save(&self, catalog: &Catalog, today: NaiveDate) -> Result<(), StoreError> {
        fs::create_dir_all(&self.dir)?;
        self.backup_once_per_day(today)?;

        let json = encode(catalog)?;
        let path = self.catalog_path();
        let tmp = path.with_extension("json.tmp");
        {
            let mut file = File::create(&tmp)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
        }
        // On Windows `rename` replaces the destination (MoveFileExW + REPLACE_EXISTING).
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    fn backup_once_per_day(&self, today: NaiveDate) -> Result<(), StoreError> {
        let current = self.catalog_path();
        if !current.exists() {
            return Ok(());
        }
        let dir = self.backup_dir();
        fs::create_dir_all(&dir)?;
        let todays = dir.join(format!("catalog-{}.json", today.format("%Y-%m-%d")));
        if !todays.exists() {
            fs::copy(&current, &todays)?;
        }
        prune_backups(&dir)
    }
}

/// Pretty JSON with Projects sorted by id, so diffs and backups stay readable.
fn encode(catalog: &Catalog) -> Result<String, StoreError> {
    let mut sorted = catalog.clone();
    sorted.projects.sort_by(|a, b| a.id.cmp(&b.id));
    let mut json = serde_json::to_string_pretty(&sorted).map_err(StoreError::Encode)?;
    json.push('\n');
    Ok(json)
}

/// Keeps the newest [`BACKUPS_KEPT`] backups. Dated names sort chronologically.
fn prune_backups(dir: &Path) -> Result<(), StoreError> {
    let mut backups: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| is_backup_file(p))
        .collect();
    backups.sort();
    let excess = backups.len().saturating_sub(BACKUPS_KEPT);
    for old in &backups[..excess] {
        fs::remove_file(old)?;
    }
    Ok(())
}

fn is_backup_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("catalog-") && n.ends_with(".json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::model::Catalog;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    fn catalog_with_editor(editor: &str) -> Catalog {
        let mut c = Catalog::with_scan_roots(Vec::new());
        c.settings.default_editor = editor.to_string();
        c
    }

    #[test]
    fn load_returns_none_when_no_file_exists() {
        let dir = tempfile::tempdir().unwrap();

        let loaded = CatalogStore::new(dir.path()).load().unwrap();

        assert!(loaded.is_none());
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let store = CatalogStore::new(dir.path().join("nested"));
        let catalog = catalog_with_editor("cursor");

        store.save(&catalog, day(1)).unwrap();

        assert_eq!(store.load().unwrap(), Some(catalog));
        assert!(!store.catalog_path().with_extension("json.tmp").exists());
    }

    #[test]
    fn saved_file_is_pretty_printed() {
        let dir = tempfile::tempdir().unwrap();
        let store = CatalogStore::new(dir.path());

        store.save(&catalog_with_editor("vscode"), day(1)).unwrap();

        let text = fs::read_to_string(store.catalog_path()).unwrap();
        assert!(text.contains("\n  \"schemaVersion\": 1"));
    }

    #[test]
    fn corrupt_file_is_reported_and_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let store = CatalogStore::new(dir.path());
        fs::write(store.catalog_path(), "{ not json").unwrap();

        let err = store.load().unwrap_err();

        assert!(matches!(err, StoreError::Corrupt(_)));
        assert_eq!(
            fs::read_to_string(store.catalog_path()).unwrap(),
            "{ not json"
        );
    }

    #[test]
    fn newer_schema_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let store = CatalogStore::new(dir.path());
        fs::write(store.catalog_path(), r#"{ "schemaVersion": 99 }"#).unwrap();

        let err = store.load().unwrap_err();

        assert!(matches!(err, StoreError::TooNew { found: 99, .. }));
    }

    #[test]
    fn first_save_of_the_day_backs_up_the_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = CatalogStore::new(dir.path());
        store.save(&catalog_with_editor("old"), day(1)).unwrap();

        store.save(&catalog_with_editor("new"), day(2)).unwrap();
        store.save(&catalog_with_editor("newer"), day(2)).unwrap();

        let backup = dir.path().join("backups").join("catalog-2026-12-02.json");
        let backed_up: Catalog =
            serde_json::from_str(&fs::read_to_string(backup).unwrap()).unwrap();
        assert_eq!(backed_up.settings.default_editor, "old");
    }

    #[test]
    fn keeps_only_the_newest_seven_backups() {
        let dir = tempfile::tempdir().unwrap();
        let store = CatalogStore::new(dir.path());

        for d in 1..=10 {
            store
                .save(&catalog_with_editor(&format!("v{d}")), day(d))
                .unwrap();
        }

        let mut names: Vec<String> = fs::read_dir(dir.path().join("backups"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), BACKUPS_KEPT);
        assert_eq!(names.first().unwrap(), "catalog-2026-12-04.json");
        assert_eq!(names.last().unwrap(), "catalog-2026-12-10.json");
    }
}
