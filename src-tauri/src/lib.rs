pub mod catalog;
pub mod commands;
pub mod git;
pub mod launch;
pub mod process;
pub mod scan;
pub mod service;
pub mod status;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::Manager;

use catalog::CatalogStore;
use service::CatalogService;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Used only from Rust (Explorer); the webview gets no opener permissions.
        .plugin(tauri_plugin_opener::init())
        // Folder picker, called from Rust only.
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let paths = app.path();
            let store = CatalogStore::new(paths.app_data_dir()?);
            let roots = built_in_scan_roots(paths.desktop_dir().ok(), paths.document_dir().ok());
            app.manage(Arc::new(CatalogService::new(
                store,
                roots,
                Box::new(git::CliGit::default()),
            )));
            app.manage(launch::Launcher {
                spawner: Box::new(launch::SystemSpawner),
                detect_editors: launch::editors::detect,
                windows_terminal: launch::windows_terminal,
                terminal_profiles: launch::terminal::terminal_profiles,
                git_bash: launch::terminal::git_bash,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_board,
            commands::rescan,
            commands::update_project,
            commands::list_editors,
            commands::open_in_editor,
            commands::open_terminal,
            commands::open_in_explorer,
            commands::pick_folder,
            commands::check_folder,
            commands::locate_project,
            commands::add_folder,
            commands::add_scan_root,
            commands::remove_scan_root,
            commands::update_settings,
            commands::terminal_options,
            commands::open_catalog_folder,
            commands::remove_project,
            commands::trust_folder,
            commands::open_git_download
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// The default Scan Roots (docs/spec.md §4.2): Desktop, Desktop\Coding, Documents\GitHub.
fn built_in_scan_roots(
    desktop: Option<PathBuf>,
    documents: Option<PathBuf>,
) -> Vec<(String, PathBuf)> {
    let mut roots = Vec::new();
    if let Some(desktop) = desktop {
        roots.push(("sr_coding".to_string(), desktop.join("Coding")));
        roots.push(("sr_desktop".to_string(), desktop));
    }
    if let Some(documents) = documents {
        roots.push(("sr_github".to_string(), documents.join("GitHub")));
    }
    // Desktop goes first so repos it reaches are attributed to it, not to Desktop\Coding.
    roots.sort_by_key(|(id, _)| id != "sr_desktop");
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_roots_are_desktop_coding_and_github() {
        let roots = built_in_scan_roots(
            Some(PathBuf::from(r"C:\Users\o\Desktop")),
            Some(PathBuf::from(r"C:\Users\o\Documents")),
        );

        assert_eq!(
            roots,
            vec![
                (
                    "sr_desktop".to_string(),
                    PathBuf::from(r"C:\Users\o\Desktop")
                ),
                (
                    "sr_coding".to_string(),
                    PathBuf::from(r"C:\Users\o\Desktop\Coding")
                ),
                (
                    "sr_github".to_string(),
                    PathBuf::from(r"C:\Users\o\Documents\GitHub")
                ),
            ]
        );
    }
}
