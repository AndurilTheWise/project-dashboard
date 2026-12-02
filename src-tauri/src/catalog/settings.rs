//! Owner edits to the Catalog's settings section from the Settings drawer (docs/spec.md §6.4).

use serde::Deserialize;

use super::model::Settings;

/// Longest editor id or Terminal profile name accepted.
pub const MAX_SETTING_CHARS: usize = 200;

/// Settings the owner may change; absent fields stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    pub default_editor: Option<String>,
    /// A Windows Terminal profile name; an empty string means "Windows Terminal default".
    pub terminal_profile: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("that setting is empty or too long")]
    Invalid,
}

/// Returns `settings` with `patch` applied.
pub fn apply_settings(
    settings: &Settings,
    patch: &SettingsPatch,
) -> Result<Settings, SettingsError> {
    let default_editor = match &patch.default_editor {
        Some(id) => checked(id)?.ok_or(SettingsError::Invalid)?,
        None => settings.default_editor.clone(),
    };
    let terminal_profile = match &patch.terminal_profile {
        Some(name) => checked(name)?,
        None => settings.terminal_profile.clone(),
    };
    Ok(Settings {
        default_editor,
        terminal_profile,
        ..settings.clone()
    })
}

/// Trimmed text, `None` when blank. Refuses overlong text and control characters.
fn checked(value: &str) -> Result<Option<String>, SettingsError> {
    let value = value.trim();
    if value.chars().count() > MAX_SETTING_CHARS || value.chars().any(char::is_control) {
        return Err(SettingsError::Invalid);
    }
    Ok((!value.is_empty()).then(|| value.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_the_editor_and_terminal_profile() {
        let patch = SettingsPatch {
            default_editor: Some("cursor".into()),
            terminal_profile: Some("Git Bash".into()),
        };

        let out = apply_settings(&Settings::default(), &patch).unwrap();

        assert_eq!(out.default_editor, "cursor");
        assert_eq!(out.terminal_profile.as_deref(), Some("Git Bash"));
        assert!(out.rescan_on_startup, "other settings are kept");
    }

    #[test]
    fn an_empty_profile_means_the_terminal_default() {
        let start = Settings {
            terminal_profile: Some("Git Bash".into()),
            ..Settings::default()
        };
        let patch = SettingsPatch {
            terminal_profile: Some("  ".into()),
            ..Default::default()
        };

        assert_eq!(
            apply_settings(&start, &patch).unwrap().terminal_profile,
            None
        );
    }

    #[test]
    fn absent_fields_stay() {
        let start = Settings {
            default_editor: "cursor".into(),
            terminal_profile: Some("Git Bash".into()),
            ..Settings::default()
        };

        assert_eq!(
            apply_settings(&start, &SettingsPatch::default()).unwrap(),
            start
        );
    }

    #[test]
    fn refuses_blank_editors_overlong_text_and_control_characters() {
        for patch in [
            SettingsPatch {
                default_editor: Some(" ".into()),
                ..Default::default()
            },
            SettingsPatch {
                terminal_profile: Some("x".repeat(MAX_SETTING_CHARS + 1)),
                ..Default::default()
            },
            SettingsPatch {
                terminal_profile: Some("Git\nBash".into()),
                ..Default::default()
            },
        ] {
            assert_eq!(
                apply_settings(&Settings::default(), &patch),
                Err(SettingsError::Invalid)
            );
        }
    }

    #[test]
    fn unknown_fields_are_refused() {
        let result: Result<SettingsPatch, _> =
            serde_json::from_str(r#"{ "rescanOnStartup": false }"#);

        assert!(result.is_err());
    }
}
