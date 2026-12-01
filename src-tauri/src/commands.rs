//! Tauri commands the UI calls (docs/spec.md §8). Thin wrappers over [`CatalogService`].

use std::sync::Arc;

use chrono::Utc;
use tauri::State;

use crate::catalog::Catalog;
use crate::service::CatalogService;

pub type SharedService = Arc<CatalogService>;

/// The Catalog as it is now, for the instant first render.
#[tauri::command]
pub fn get_catalog(service: State<'_, SharedService>) -> Result<Catalog, String> {
    service.catalog(Utc::now()).map_err(|e| e.to_string())
}

/// Scans the Scan Roots on a background thread and returns the updated Catalog.
#[tauri::command]
pub async fn rescan(service: State<'_, SharedService>) -> Result<Catalog, String> {
    let service = Arc::clone(service.inner());
    tauri::async_runtime::spawn_blocking(move || service.rescan(Utc::now()))
        .await
        .map_err(|e| format!("the scan stopped unexpectedly: {e}"))?
        .map_err(|e| e.to_string())
}
