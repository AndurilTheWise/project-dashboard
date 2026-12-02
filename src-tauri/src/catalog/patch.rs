//! Owner edits to one Project from the detail drawer (docs/spec.md §6.2).

use chrono::{DateTime, Utc};
use serde::Deserialize;

use super::Project;
use crate::status::ProjectStatus;

pub const MAX_DESCRIPTION_CHARS: usize = 1000;
pub const MAX_TAG_CHARS: usize = 50;
pub const MAX_TAGS: usize = 30;

/// Fields the owner may change; absent fields stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectPatch {
    pub status: Option<ProjectStatus>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    /// "Keep active" on the 90-day nudge: the backend stamps the time itself.
    #[serde(default)]
    pub dismiss_suggestion: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PatchError {
    #[error("descriptions can be at most {MAX_DESCRIPTION_CHARS} characters")]
    DescriptionTooLong,
    #[error("tags can be at most {MAX_TAG_CHARS} characters")]
    TagTooLong,
    #[error("a Project can have at most {MAX_TAGS} tags")]
    TooManyTags,
}

/// Returns the Project with `patch` applied. An edited description stops README updates.
pub fn apply_patch(
    project: &Project,
    patch: &ProjectPatch,
    now: DateTime<Utc>,
) -> Result<Project, PatchError> {
    let mut next = project.clone();
    if patch.dismiss_suggestion {
        next.suggestion_dismissed_at = Some(now);
    }
    if let Some(status) = patch.status
        && status != project.status
    {
        next.status = status;
        next.status_edited = true;
    }
    if let Some(description) = &patch.description {
        let description = description.trim();
        if description.chars().count() > MAX_DESCRIPTION_CHARS {
            return Err(PatchError::DescriptionTooLong);
        }
        if description != project.description {
            next.description = description.to_string();
            next.description_edited = true;
        }
    }
    if let Some(tags) = &patch.tags {
        next.tags = normalize_tags(tags)?;
    }
    Ok(next)
}

/// Trims, drops empties, and removes duplicates ignoring case (the first spelling wins).
pub fn normalize_tags(tags: &[String]) -> Result<Vec<String>, PatchError> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        if tag.chars().count() > MAX_TAG_CHARS {
            return Err(PatchError::TagTooLong);
        }
        let lower = tag.to_lowercase();
        if !out.iter().any(|t| t.to_lowercase() == lower) {
            out.push(tag.to_string());
        }
    }
    if out.len() > MAX_TAGS {
        return Err(PatchError::TooManyTags);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Origin;
    use std::path::PathBuf;

    fn project() -> Project {
        Project {
            id: "p_1".into(),
            path: PathBuf::from("x"),
            name: "x".into(),
            origin: Origin::Discovered,
            scan_root_id: None,
            status: ProjectStatus::Active,
            tags: vec!["ml".into()],
            description: "From README".into(),
            description_edited: false,
            suggestion_dismissed_at: None,
            status_edited: false,
            missing: false,
            missing_since: None,
            last_activity: None,
            added_at: "2026-12-01T00:00:00Z".parse().unwrap(),
        }
    }

    fn now() -> DateTime<Utc> {
        "2026-12-01T12:00:00Z".parse().unwrap()
    }

    #[test]
    fn keep_active_stamps_the_dismissal_time() {
        let patch = ProjectPatch {
            dismiss_suggestion: true,
            ..Default::default()
        };

        assert_eq!(
            apply_patch(&project(), &patch, now())
                .unwrap()
                .suggestion_dismissed_at,
            Some(now())
        );
    }

    #[test]
    fn patches_without_the_flag_leave_the_dismissal_alone() {
        let mut dismissed = project();
        dismissed.suggestion_dismissed_at = Some("2026-10-01T00:00:00Z".parse().unwrap());

        let p = apply_patch(&dismissed, &ProjectPatch::default(), now()).unwrap();

        assert_eq!(p.suggestion_dismissed_at, dismissed.suggestion_dismissed_at);
    }

    #[test]
    fn the_dismissal_time_cannot_be_sent_from_the_ui() {
        let result: Result<ProjectPatch, _> =
            serde_json::from_str(r#"{ "suggestionDismissedAt": "2099-01-01T00:00:00Z" }"#);

        assert!(result.is_err());
    }

    #[test]
    fn empty_patch_changes_nothing() {
        assert_eq!(
            apply_patch(&project(), &ProjectPatch::default(), now()).unwrap(),
            project()
        );
    }

    #[test]
    fn sets_status() {
        let patch = ProjectPatch {
            status: Some(ProjectStatus::Done),
            ..Default::default()
        };

        let next = apply_patch(&project(), &patch, now()).unwrap();

        assert_eq!(next.status, ProjectStatus::Done);
        assert!(next.status_edited, "remembered as an owner edit");
    }

    #[test]
    fn resending_the_same_status_is_not_an_edit() {
        let patch = ProjectPatch {
            status: Some(project().status),
            ..Default::default()
        };

        assert!(
            !apply_patch(&project(), &patch, now())
                .unwrap()
                .status_edited
        );
    }

    #[test]
    fn editing_the_description_marks_it_owner_edited() {
        let patch = ProjectPatch {
            description: Some("  Mine  ".into()),
            ..Default::default()
        };

        let p = apply_patch(&project(), &patch, now()).unwrap();

        assert_eq!(p.description, "Mine");
        assert!(p.description_edited);
    }

    #[test]
    fn resending_the_same_description_is_not_an_edit() {
        let patch = ProjectPatch {
            description: Some("From README".into()),
            ..Default::default()
        };

        assert!(
            !apply_patch(&project(), &patch, now())
                .unwrap()
                .description_edited
        );
    }

    #[test]
    fn rejects_an_overlong_description() {
        let patch = ProjectPatch {
            description: Some("x".repeat(MAX_DESCRIPTION_CHARS + 1)),
            ..Default::default()
        };

        assert_eq!(
            apply_patch(&project(), &patch, now()),
            Err(PatchError::DescriptionTooLong)
        );
    }

    #[test]
    fn tags_are_trimmed_and_deduplicated_ignoring_case() {
        let tags = vec![
            " ML ".into(),
            "ml".into(),
            "".into(),
            "Data".into(),
            "data ".into(),
        ];

        assert_eq!(
            normalize_tags(&tags).unwrap(),
            vec!["ML".to_string(), "Data".to_string()]
        );
    }

    #[test]
    fn tags_keep_non_ascii_text() {
        assert_eq!(
            normalize_tags(&["okul".into(), "Bilişim".into()]).unwrap(),
            vec!["okul", "Bilişim"]
        );
    }

    #[test]
    fn rejects_overlong_tags_and_too_many_tags() {
        assert_eq!(
            normalize_tags(&["x".repeat(MAX_TAG_CHARS + 1)]),
            Err(PatchError::TagTooLong)
        );
        let many: Vec<String> = (0..=MAX_TAGS).map(|i| format!("t{i}")).collect();
        assert_eq!(normalize_tags(&many), Err(PatchError::TooManyTags));
    }

    #[test]
    fn unknown_fields_are_refused() {
        let result: Result<ProjectPatch, _> = serde_json::from_str(r#"{ "path": "C:\\evil" }"#);

        assert!(result.is_err());
    }
}
