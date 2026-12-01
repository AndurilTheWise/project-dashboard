//! Tauri commands the UI calls (docs/spec.md §8). Thin wrappers over [`CatalogService`].

use std::sync::Arc;

use chrono::Utc;
use tauri::State;

use crate::catalog::ProjectPatch;
use crate::service::{Board, CatalogService};

pub type SharedService = Arc<CatalogService>;

/// The saved Catalog plus any health already known, for the instant first render.
#[tauri::command]
pub fn get_board(service: State<'_, SharedService>) -> Result<Board, String> {
    service.board(Utc::now()).map_err(|e| e.to_string())
}

/// Scans Scan Roots and reads git on a background thread, then returns the updated board.
#[tauri::command]
pub async fn rescan(service: State<'_, SharedService>) -> Result<Board, String> {
    let service = Arc::clone(service.inner());
    tauri::async_runtime::spawn_blocking(move || service.rescan(Utc::now()))
        .await
        .map_err(|e| format!("the scan stopped unexpectedly: {e}"))?
        .map_err(|e| e.to_string())
}

/// Applies an owner edit (Status, description, Tags) to one Project.
#[tauri::command]
pub fn update_project(
    service: State<'_, SharedService>,
    id: String,
    patch: ProjectPatch,
) -> Result<Board, String> {
    service
        .update_project(&id, &patch, Utc::now())
        .map_err(|e| e.to_string())
}
