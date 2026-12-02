//! Tauri commands the UI calls (docs/spec.md §8). Thin wrappers over [`CatalogService`].

use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::catalog::{ProjectPatch, SettingsPatch};
use crate::launch::actions::TerminalOptions;
use crate::launch::actions::project_folder;
use crate::launch::{Editor, Launcher};
use crate::service::{AddedFolder, Board, CatalogService, FolderCheck};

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

/// Editors found on this PC, in menu order (ids and names only; paths stay in Rust).
#[tauri::command]
pub fn list_editors(launcher: State<'_, Launcher>) -> Vec<Editor> {
    launcher.editors()
}

/// Opens a Project in `editor`, or in the default editor from settings.
#[tauri::command]
pub fn open_in_editor(
    service: State<'_, SharedService>,
    launcher: State<'_, Launcher>,
    id: String,
    editor: Option<String>,
) -> Result<(), String> {
    let catalog = service.catalog(Utc::now()).map_err(|e| e.to_string())?;
    launcher
        .open_in_editor(&catalog, &id, editor.as_deref())
        .map_err(|e| e.to_string())
}

/// Opens a terminal in the Project's folder.
#[tauri::command]
pub fn open_terminal(
    service: State<'_, SharedService>,
    launcher: State<'_, Launcher>,
    id: String,
) -> Result<(), String> {
    let catalog = service.catalog(Utc::now()).map_err(|e| e.to_string())?;
    launcher
        .open_terminal(&catalog, &id)
        .map_err(|e| e.to_string())
}

/// Opens the Project's folder in File Explorer (UTF-16 shell call via the opener plugin).
#[tauri::command]
pub fn open_in_explorer(
    app: AppHandle,
    service: State<'_, SharedService>,
    id: String,
) -> Result<(), String> {
    let catalog = service.catalog(Utc::now()).map_err(|e| e.to_string())?;
    let folder = project_folder(&catalog, &id).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("couldn't open Explorer: {e}"))
}

/// Native folder picker. `None` when the owner cancels.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .set_title("Choose the Project's folder")
        .blocking_pick_folder()
        .and_then(|picked| picked.into_path().ok())
        .map(|path| path.to_string_lossy().into_owned())
}

/// Describes a chosen folder before the owner confirms a Locate.
#[tauri::command]
pub fn check_folder(
    service: State<'_, SharedService>,
    path: String,
) -> Result<FolderCheck, String> {
    service
        .check_folder(Path::new(&path))
        .map_err(|e| e.to_string())
}

/// Points a Missing Project at its folder's new location.
#[tauri::command]
pub fn locate_project(
    service: State<'_, SharedService>,
    id: String,
    path: String,
) -> Result<Board, String> {
    service
        .locate_project(&id, Path::new(&path), Utc::now())
        .map_err(|e| e.to_string())
}

/// "+ Add folder": adds the chosen folder as a hand-added Project, or finds the one already there.
/// Walks the folder's files for Last Activity, so it runs on a background thread.
#[tauri::command]
pub async fn add_folder(
    service: State<'_, SharedService>,
    path: String,
) -> Result<AddedFolder, String> {
    let service = Arc::clone(service.inner());
    tauri::async_runtime::spawn_blocking(move || service.add_folder(Path::new(&path), Utc::now()))
        .await
        .map_err(|e| format!("adding the folder stopped unexpectedly: {e}"))?
        .map_err(|e| e.to_string())
}

/// Takes a Project off the dashboard. Nothing on disk changes.
#[tauri::command]
pub fn remove_project(service: State<'_, SharedService>, id: String) -> Result<Board, String> {
    service
        .remove_project(&id, Utc::now())
        .map_err(|e| e.to_string())
}

/// "Trust this folder" for a repo git refused over ownership. The UI confirms first.
#[tauri::command]
pub fn trust_folder(service: State<'_, SharedService>, id: String) -> Result<Board, String> {
    service
        .trust_folder(&id, Utc::now())
        .map_err(|e| e.to_string())
}

/// Settings: adds a Scan Root and scans it (on a background thread).
#[tauri::command]
pub async fn add_scan_root(
    service: State<'_, SharedService>,
    path: String,
) -> Result<Board, String> {
    let service = Arc::clone(service.inner());
    tauri::async_runtime::spawn_blocking(move || {
        service.add_scan_root(Path::new(&path), Utc::now())
    })
    .await
    .map_err(|e| format!("adding the Scan Root stopped unexpectedly: {e}"))?
    .map_err(|e| e.to_string())
}

/// Settings: removes a Scan Root, keeping edited Projects as hand-added, then rescans.
#[tauri::command]
pub async fn remove_scan_root(
    service: State<'_, SharedService>,
    id: String,
) -> Result<Board, String> {
    let service = Arc::clone(service.inner());
    tauri::async_runtime::spawn_blocking(move || service.remove_scan_root(&id, Utc::now()))
        .await
        .map_err(|e| format!("removing the Scan Root stopped unexpectedly: {e}"))?
        .map_err(|e| e.to_string())
}

/// Settings: saves the default editor and Terminal profile. The editor must be one detected on this PC.
#[tauri::command]
pub fn update_settings(
    service: State<'_, SharedService>,
    launcher: State<'_, Launcher>,
    patch: SettingsPatch,
) -> Result<Board, String> {
    if let Some(id) = &patch.default_editor
        && !launcher.editors().iter().any(|e| &e.id == id)
    {
        return Err("that editor wasn't found on this PC".to_string());
    }
    service
        .update_settings(&patch, Utc::now())
        .map_err(|e| e.to_string())
}

/// Settings: the Terminal profiles "Open terminal here" can use.
#[tauri::command]
pub fn terminal_options(launcher: State<'_, Launcher>) -> TerminalOptions {
    launcher.terminal_options()
}

/// Settings: opens the folder holding the Catalog in File Explorer.
#[tauri::command]
pub fn open_catalog_folder(
    app: AppHandle,
    service: State<'_, SharedService>,
) -> Result<(), String> {
    let folder = service.catalog_folder();
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("couldn't create the Catalog folder: {e}"))?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("couldn't open Explorer: {e}"))
}

/// Where to get git for Windows. A fixed URL: the UI can't open arbitrary links.
pub const GIT_DOWNLOAD_URL: &str = "https://git-scm.com/downloads/win";

/// Opens the git download page in the default browser.
#[tauri::command]
pub fn open_git_download(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(GIT_DOWNLOAD_URL, None::<&str>)
        .map_err(|e| format!("couldn't open the browser: {e}"))
}
