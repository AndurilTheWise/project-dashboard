//! The Catalog's on-disk shape (`catalog.json`, docs/spec.md §3).
//!
//! Only owner-stated facts and Project identity are stored here; git health
//! and Last Activity are derived on each scan.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::status::ProjectStatus;

/// Newest `schemaVersion` this build understands.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub schema_version: u32,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub scan_roots: Vec<ScanRoot>,
    /// Discovered Projects the owner removed; discovery never re-adds them.
    #[serde(default)]
    pub ignored_paths: Vec<PathBuf>,
    #[serde(default)]
    pub projects: Vec<Project>,
}

impl Catalog {
    /// A fresh Catalog with the given Scan Roots and nothing else.
    pub fn with_scan_roots(scan_roots: Vec<ScanRoot>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            settings: Settings::default(),
            scan_roots,
            ignored_paths: Vec::new(),
            projects: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub default_editor: String,
    /// `None` means the Windows Terminal default profile.
    pub terminal_profile: Option<String>,
    pub rescan_on_startup: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_editor: "vscode".to_string(),
            terminal_profile: None,
            rescan_on_startup: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanRoot {
    pub id: String,
    pub path: PathBuf,
    pub added_at: DateTime<Utc>,
    #[serde(default)]
    pub built_in: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Discovered,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub origin: Origin,
    #[serde(default)]
    pub scan_root_id: Option<String>,
    pub status: ProjectStatus,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub description: String,
    /// Once the owner edits the description, the README stops overwriting it.
    #[serde(default)]
    pub description_edited: bool,
    #[serde(default)]
    pub suggestion_dismissed_at: Option<DateTime<Utc>>,
    /// The owner changed the Status at least once (so removing a Scan Root keeps the Project).
    #[serde(default)]
    pub status_edited: bool,
    #[serde(default)]
    pub missing: bool,
    #[serde(default)]
    pub missing_since: Option<DateTime<Utc>>,
    /// Last known Last Activity, cached so the board can render before a scan finishes.
    #[serde(default)]
    pub last_activity: Option<DateTime<Utc>>,
    pub added_at: DateTime<Utc>,
}

/// A new, unique Project id.
pub fn new_project_id() -> String {
    format!("p_{}", uuid::Uuid::new_v4().simple())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_json_fills_defaults() {
        let json = r#"{ "schemaVersion": 1 }"#;

        let catalog: Catalog = serde_json::from_str(json).unwrap();

        assert_eq!(catalog.settings.default_editor, "vscode");
        assert!(catalog.settings.rescan_on_startup);
        assert!(catalog.projects.is_empty());
        assert!(catalog.ignored_paths.is_empty());
    }

    #[test]
    fn project_round_trips_with_camel_case_keys() {
        let project = Project {
            id: "p_1".into(),
            path: PathBuf::from(r"C:\Users\owner\Desktop\brainscans"),
            name: "brainscans".into(),
            origin: Origin::Discovered,
            scan_root_id: Some("sr_1".into()),
            status: ProjectStatus::Active,
            tags: vec!["ml".into()],
            description: "Brain MRI Tumor Detection".into(),
            description_edited: false,
            suggestion_dismissed_at: None,
            status_edited: false,
            missing: false,
            missing_since: None,
            last_activity: None,
            added_at: "2026-12-01T10:00:00Z".parse().unwrap(),
        };

        let json = serde_json::to_value(&project).unwrap();
        assert_eq!(json["scanRootId"], "sr_1");
        assert_eq!(json["origin"], "discovered");
        assert_eq!(json["descriptionEdited"], false);

        let back: Project = serde_json::from_value(json).unwrap();
        assert_eq!(back, project);
    }

    #[test]
    fn project_ids_are_unique_and_prefixed() {
        let a = new_project_id();
        let b = new_project_id();

        assert!(a.starts_with("p_"));
        assert_ne!(a, b);
    }
}
