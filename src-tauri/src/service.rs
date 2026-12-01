//! The app's Catalog service: holds the Catalog in memory, loads it, and runs scans.
//!
//! Kept free of Tauri types so it can be tested directly; `commands.rs` wraps it.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Utc};

use crate::catalog::{Catalog, CatalogStore, ScanRoot, StoreError};
use crate::scan;

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("a scan is already running")]
    ScanInProgress,
}

pub struct CatalogService {
    store: CatalogStore,
    built_in_roots: Vec<(String, PathBuf)>,
    cached: Mutex<Option<Catalog>>,
    scanning: AtomicBool,
}

impl CatalogService {
    /// `built_in_roots` are `(id, path)` pairs used to seed a brand-new Catalog.
    pub fn new(store: CatalogStore, built_in_roots: Vec<(String, PathBuf)>) -> Self {
        Self {
            store,
            built_in_roots,
            cached: Mutex::new(None),
            scanning: AtomicBool::new(false),
        }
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

    /// Scans the disk and saves the Catalog if anything changed. Only one scan runs at a time.
    pub fn rescan(&self, now: DateTime<Utc>) -> Result<Catalog, ServiceError> {
        if self.scanning.swap(true, Ordering::AcqRel) {
            return Err(ServiceError::ScanInProgress);
        }
        let _guard = ResetOnDrop(&self.scanning);

        let before = self.catalog(now)?;
        let after = scan::scan(&before, now);
        if after != before || !self.store.catalog_path().exists() {
            self.store.save(&after, now.date_naive())?;
        }
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(after.clone());
        Ok(after)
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
    use std::fs;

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

    fn service(f: &Fixture) -> CatalogService {
        CatalogService::new(
            CatalogStore::new(&f.data),
            vec![("sr_desktop".into(), f.desktop.clone())],
        )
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

        let mut names: Vec<_> = scanned.projects.iter().map(|p| p.name.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["Grain", "brainscans"]);

        // A new service (as after an app restart) reads the same Projects back.
        let reloaded = service(&f).catalog(now()).unwrap();
        assert_eq!(reloaded, scanned);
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
