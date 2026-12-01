//! Project Status: where a Project stands in the owner's life (see GLOSSARY.md).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectStatus {
    Active,
    Paused,
    Done,
    Abandoned,
}

impl ProjectStatus {
    /// Board column order, left to right.
    pub const ALL: [ProjectStatus; 4] = [
        ProjectStatus::Active,
        ProjectStatus::Paused,
        ProjectStatus::Done,
        ProjectStatus::Abandoned,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_lowercase_words_for_catalog_json() {
        let json = serde_json::to_string(&ProjectStatus::ALL).unwrap();

        assert_eq!(json, r#"["active","paused","done","abandoned"]"#);
    }

    #[test]
    fn round_trips_through_json() {
        for status in ProjectStatus::ALL {
            let json = serde_json::to_string(&status).unwrap();
            let back: ProjectStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(back, status);
        }
    }

    #[test]
    fn rejects_unknown_status() {
        let result: Result<ProjectStatus, _> = serde_json::from_str(r#""archived""#);

        assert!(result.is_err());
    }
}
