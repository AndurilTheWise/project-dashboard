//! Scanning: discovering repos under Scan Roots and folding them into the Catalog.

pub mod discover;
pub mod readme;
pub mod reconcile;

use chrono::{DateTime, Utc};

use crate::catalog::Catalog;
use discover::RootToScan;

/// One full scan: discover repos under the Catalog's Scan Roots, then reconcile.
pub fn scan(catalog: &Catalog, now: DateTime<Utc>) -> Catalog {
    let roots: Vec<RootToScan<'_>> = catalog
        .scan_roots
        .iter()
        .map(|r| RootToScan {
            id: &r.id,
            path: &r.path,
        })
        .collect();
    let found = discover::discover(&roots);
    reconcile::reconcile(catalog, &found, now)
}
