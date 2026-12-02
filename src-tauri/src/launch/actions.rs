//! Quick actions keyed by Project id: the UI never hands Rust a path to launch.

use std::path::PathBuf;

use serde::Serialize;

use super::terminal::{GIT_BASH, profile_choices};
use super::{Editor, LaunchSpec, Shell, Spawner, editor_spec, terminal_spec};
use crate::catalog::Catalog;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LaunchError {
    #[error("that Project is no longer in the Catalog")]
    UnknownProject,
    #[error("the Project's folder can't be found")]
    Missing,
    #[error("{0} wasn't found on this PC")]
    EditorNotFound(String),
    #[error("couldn't start {program}: {message}")]
    Spawn { program: String, message: String },
}

/// What the actions need from the system; swapped for fakes in tests.
pub struct Launcher {
    pub spawner: Box<dyn Spawner>,
    pub detect_editors: fn() -> Vec<Editor>,
    pub windows_terminal: fn() -> Option<PathBuf>,
    pub terminal_profiles: fn() -> Vec<String>,
    pub git_bash: fn() -> Option<PathBuf>,
}

/// What the Settings drawer offers for "Open terminal here".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOptions {
    pub has_windows_terminal: bool,
    /// Terminal profile names, plus Git Bash when Git is installed.
    pub profiles: Vec<String>,
}

impl Launcher {
    pub fn editors(&self) -> Vec<Editor> {
        (self.detect_editors)()
    }

    /// Opens the Project in `editor_id`, or in the default editor from settings.
    pub fn open_in_editor(
        &self,
        catalog: &Catalog,
        project_id: &str,
        editor_id: Option<&str>,
    ) -> Result<(), LaunchError> {
        let folder = project_folder(catalog, project_id)?;
        let wanted = editor_id.unwrap_or(&catalog.settings.default_editor);
        let editor = self
            .editors()
            .into_iter()
            .find(|e| e.id == wanted)
            .ok_or_else(|| LaunchError::EditorNotFound(editor_name(wanted)))?;
        self.run(&editor_spec(&editor, &folder))
    }

    pub fn terminal_options(&self) -> TerminalOptions {
        TerminalOptions {
            has_windows_terminal: (self.windows_terminal)().is_some(),
            profiles: profile_choices((self.terminal_profiles)(), (self.git_bash)().is_some()),
        }
    }

    /// Opens a terminal in the Project folder with the profile from settings. "Git Bash"
    /// runs Git's bash directly when Terminal has no profile by that name.
    pub fn open_terminal(&self, catalog: &Catalog, project_id: &str) -> Result<(), LaunchError> {
        let folder = project_folder(catalog, project_id)?;
        let wt = (self.windows_terminal)();
        let profile = catalog.settings.terminal_profile.as_deref();
        let bash = match profile {
            Some(GIT_BASH) if !(self.terminal_profiles)().iter().any(|p| p == GIT_BASH) => {
                (self.git_bash)()
            }
            _ => None,
        };
        let shell = match (&bash, profile) {
            (Some(bash), _) => Shell::GitBash(bash),
            (None, Some(profile)) => Shell::Profile(profile),
            (None, None) => Shell::Default,
        };
        self.run(&terminal_spec(wt.as_deref(), shell, &folder))
    }

    fn run(&self, spec: &LaunchSpec) -> Result<(), LaunchError> {
        self.spawner.spawn(spec).map_err(|e| LaunchError::Spawn {
            program: spec
                .program
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            message: e.to_string(),
        })
    }
}

/// The folder of a present Project. Missing Projects get no quick actions.
pub fn project_folder(catalog: &Catalog, project_id: &str) -> Result<PathBuf, LaunchError> {
    let project = catalog
        .projects
        .iter()
        .find(|p| p.id == project_id)
        .ok_or(LaunchError::UnknownProject)?;
    if project.missing || !project.path.is_dir() {
        return Err(LaunchError::Missing);
    }
    Ok(project.path.clone())
}

/// Friendly name for an editor id, for error messages.
fn editor_name(id: &str) -> String {
    match id {
        "vscode" => "VS Code",
        "cursor" => "Cursor",
        "antigravity" => "Antigravity",
        "visualstudio" => "Visual Studio",
        other => other,
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Origin, Project};
    use crate::launch::Window;
    use crate::status::ProjectStatus;
    use std::io;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Recorder(Arc<Mutex<Vec<LaunchSpec>>>);

    impl Spawner for Recorder {
        fn spawn(&self, spec: &LaunchSpec) -> io::Result<()> {
            self.0.lock().unwrap().push(spec.clone());
            Ok(())
        }
    }

    struct Failing;
    impl Spawner for Failing {
        fn spawn(&self, _spec: &LaunchSpec) -> io::Result<()> {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "access denied",
            ))
        }
    }

    fn two_editors() -> Vec<Editor> {
        vec![
            Editor {
                id: "vscode".into(),
                name: "VS Code".into(),
                exe: PathBuf::from(r"C:\Code.exe"),
                supports_new_window: true,
            },
            Editor {
                id: "cursor".into(),
                name: "Cursor".into(),
                exe: PathBuf::from(r"D:\cursor\Cursor.exe"),
                supports_new_window: true,
            },
        ]
    }

    fn no_editors() -> Vec<Editor> {
        vec![]
    }

    fn with_wt() -> Option<PathBuf> {
        Some(PathBuf::from(r"C:\wt.exe"))
    }

    fn launcher(spawner: Box<dyn Spawner>, detect_editors: fn() -> Vec<Editor>) -> Launcher {
        Launcher {
            spawner,
            detect_editors,
            windows_terminal: with_wt,
            terminal_profiles: || vec!["Windows PowerShell".into(), "Git Bash".into()],
            git_bash: || None,
        }
    }

    fn catalog_with(dir: &std::path::Path, missing: bool) -> Catalog {
        let mut catalog = Catalog::with_scan_roots(vec![]);
        catalog.projects.push(Project {
            id: "p_1".into(),
            path: dir.to_path_buf(),
            name: "x".into(),
            origin: Origin::Discovered,
            scan_root_id: None,
            status: ProjectStatus::Active,
            tags: vec![],
            description: String::new(),
            description_edited: false,
            suggestion_dismissed_at: None,
            status_edited: false,
            missing,
            missing_since: None,
            last_activity: None,
            added_at: "2026-12-01T00:00:00Z".parse().unwrap(),
        });
        catalog
    }

    #[test]
    fn opens_the_default_editor() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = Recorder::default();

        launcher(Box::new(rec.clone()), two_editors)
            .open_in_editor(&catalog_with(tmp.path(), false), "p_1", None)
            .unwrap();

        let specs = rec.0.lock().unwrap();
        assert_eq!(specs[0].program, PathBuf::from(r"C:\Code.exe"));
        assert_eq!(specs[0].cwd, tmp.path());
    }

    #[test]
    fn open_with_picks_another_editor() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = Recorder::default();

        launcher(Box::new(rec.clone()), two_editors)
            .open_in_editor(&catalog_with(tmp.path(), false), "p_1", Some("cursor"))
            .unwrap();

        assert_eq!(
            rec.0.lock().unwrap()[0].program,
            PathBuf::from(r"D:\cursor\Cursor.exe")
        );
    }

    #[test]
    fn a_missing_default_editor_is_reported_by_name() {
        let tmp = tempfile::tempdir().unwrap();

        let err = launcher(Box::new(Recorder::default()), no_editors)
            .open_in_editor(&catalog_with(tmp.path(), false), "p_1", None)
            .unwrap_err();

        assert_eq!(err, LaunchError::EditorNotFound("VS Code".into()));
        assert_eq!(err.to_string(), "VS Code wasn't found on this PC");
    }

    #[test]
    fn missing_or_unknown_projects_launch_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = Recorder::default();
        let l = launcher(Box::new(rec.clone()), two_editors);

        assert_eq!(
            l.open_in_editor(&catalog_with(tmp.path(), true), "p_1", None),
            Err(LaunchError::Missing)
        );
        assert_eq!(
            l.open_terminal(&catalog_with(&tmp.path().join("gone"), false), "p_1"),
            Err(LaunchError::Missing)
        );
        assert_eq!(
            l.open_terminal(&catalog_with(tmp.path(), false), "p_nope"),
            Err(LaunchError::UnknownProject)
        );
        assert!(rec.0.lock().unwrap().is_empty());
    }

    #[test]
    fn terminal_uses_the_settings_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = Recorder::default();
        let mut catalog = catalog_with(tmp.path(), false);
        catalog.settings.terminal_profile = Some("Git Bash".into());

        launcher(Box::new(rec.clone()), two_editors)
            .open_terminal(&catalog, "p_1")
            .unwrap();

        let spec = &rec.0.lock().unwrap()[0];
        assert!(spec.args.windows(2).any(|w| w == ["-p", "Git Bash"]));
        assert_eq!(spec.window, Window::Hidden);
    }

    #[test]
    fn git_bash_without_a_terminal_profile_runs_the_installed_bash() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = Recorder::default();
        let mut catalog = catalog_with(tmp.path(), false);
        catalog.settings.terminal_profile = Some("Git Bash".into());
        let l = Launcher {
            terminal_profiles: || vec!["Windows PowerShell".into()],
            git_bash: || Some(PathBuf::from(r"C:\Git\bin\bash.exe")),
            ..launcher(Box::new(rec.clone()), two_editors)
        };

        l.open_terminal(&catalog, "p_1").unwrap();

        let spec = &rec.0.lock().unwrap()[0];
        assert!(!spec.args.iter().any(|a| a == "-p"));
        assert!(spec.args.iter().any(|a| a == r"C:\Git\bin\bash.exe"));
    }

    #[test]
    fn terminal_options_list_profiles_and_add_git_bash_when_installed() {
        let l = Launcher {
            terminal_profiles: || vec!["Windows PowerShell".into()],
            git_bash: || Some(PathBuf::from(r"C:\Git\bin\bash.exe")),
            ..launcher(Box::new(Recorder::default()), two_editors)
        };

        assert_eq!(
            l.terminal_options(),
            TerminalOptions {
                has_windows_terminal: true,
                profiles: vec!["Windows PowerShell".into(), "Git Bash".into()],
            }
        );
    }

    #[test]
    fn spawn_failures_name_the_program() {
        let tmp = tempfile::tempdir().unwrap();

        let err = launcher(Box::new(Failing), two_editors)
            .open_in_editor(&catalog_with(tmp.path(), false), "p_1", None)
            .unwrap_err();

        assert_eq!(err.to_string(), "couldn't start Code.exe: access denied");
    }
}
