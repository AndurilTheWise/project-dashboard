//! Quick actions: opening a Project in an editor or a terminal (docs/spec.md §7).
//!
//! Launches are described as [`LaunchSpec`]s first, so tests can check exactly what
//! would run; a [`Spawner`] then starts them. Explorer goes through the opener plugin
//! in `commands.rs`.

pub mod actions;
pub mod editors;

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub use actions::{LaunchError, Launcher};
pub use editors::Editor;

/// How a console window is handled for the spawned program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    /// A GUI program: suppress any console.
    Hidden,
    /// A console program that needs its own window (PowerShell fallback).
    NewConsole,
}

/// A program to start: never through `cmd.exe`, the folder always as its own argument or working directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub window: Window,
}

/// Opens `folder` in `editor`, in a new window when the editor supports it.
pub fn editor_spec(editor: &Editor, folder: &Path) -> LaunchSpec {
    let mut args = Vec::new();
    if editor.supports_new_window {
        args.push("--new-window".to_string());
    }
    args.push(folder.to_string_lossy().into_owned());
    LaunchSpec {
        program: editor.exe.clone(),
        args,
        cwd: folder.to_path_buf(),
        window: Window::Hidden,
    }
}

/// A new tab in the last Windows Terminal window, starting in `folder`; PowerShell if `wt` is absent.
///
/// The folder is passed only as the working directory (`-d .`), so characters wt treats
/// specially (like `;`) in folder names never reach its command line.
pub fn terminal_spec(wt: Option<&Path>, profile: Option<&str>, folder: &Path) -> LaunchSpec {
    match wt {
        Some(wt) => {
            let mut args: Vec<String> = ["-w", "0", "new-tab"].map(String::from).to_vec();
            if let Some(profile) = profile {
                args.extend(["-p".to_string(), profile.to_string()]);
            }
            args.extend(["-d".to_string(), ".".to_string()]);
            LaunchSpec {
                program: wt.to_path_buf(),
                args,
                cwd: folder.to_path_buf(),
                window: Window::Hidden,
            }
        }
        None => LaunchSpec {
            program: PathBuf::from("powershell.exe"),
            args: vec!["-NoExit".into()],
            cwd: folder.to_path_buf(),
            window: Window::NewConsole,
        },
    }
}

/// `%LOCALAPPDATA%\Microsoft\WindowsApps\wt.exe` if it exists. It is often not on PATH.
pub fn windows_terminal() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let wt = PathBuf::from(base).join(r"Microsoft\WindowsApps\wt.exe");
    wt.exists().then_some(wt)
}

pub trait Spawner: Send + Sync {
    fn spawn(&self, spec: &LaunchSpec) -> io::Result<()>;
}

/// Starts programs for real and does not wait for them.
pub struct SystemSpawner;

impl Spawner for SystemSpawner {
    fn spawn(&self, spec: &LaunchSpec) -> io::Result<()> {
        let mut command = Command::new(&spec.program);
        command
            .args(&spec.args)
            .current_dir(&spec.cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match spec.window {
            Window::Hidden => crate::process::hide_console_window(&mut command),
            Window::NewConsole => crate::process::new_console_window(&mut command),
        }
        command.spawn().map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(id: &str, new_window: bool) -> Editor {
        Editor {
            id: id.into(),
            name: id.into(),
            exe: PathBuf::from(format!(r"D:\{id}\{id}.exe")),
            supports_new_window: new_window,
        }
    }

    #[test]
    fn vscode_family_opens_the_folder_in_a_new_window() {
        let folder = Path::new(r"C:\Users\o\Desktop\bilişim sistemleri analizi ve tasarımı");

        let spec = editor_spec(&editor("vscode", true), folder);

        assert_eq!(
            spec.args,
            vec![
                "--new-window".to_string(),
                folder.to_string_lossy().into_owned()
            ]
        );
        assert_eq!(spec.cwd, folder);
        assert_eq!(spec.window, Window::Hidden);
    }

    #[test]
    fn visual_studio_gets_just_the_folder() {
        let spec = editor_spec(&editor("visualstudio", false), Path::new(r"C:\p"));

        assert_eq!(spec.args, vec![r"C:\p".to_string()]);
    }

    #[test]
    fn terminal_opens_a_tab_in_the_folder_without_putting_the_path_on_wts_command_line() {
        let folder = Path::new(r"C:\odd;name's folder");

        let spec = terminal_spec(Some(Path::new(r"C:\wt.exe")), None, folder);

        assert_eq!(spec.args, vec!["-w", "0", "new-tab", "-d", "."]);
        assert_eq!(spec.cwd, folder);
        assert!(spec.args.iter().all(|a| !a.contains("odd")));
    }

    #[test]
    fn terminal_uses_the_chosen_profile() {
        let spec = terminal_spec(
            Some(Path::new(r"C:\wt.exe")),
            Some("Git Bash"),
            Path::new(r"C:\p"),
        );

        assert_eq!(
            spec.args,
            vec!["-w", "0", "new-tab", "-p", "Git Bash", "-d", "."]
        );
    }

    #[test]
    fn without_windows_terminal_falls_back_to_powershell_in_a_new_console() {
        let spec = terminal_spec(None, Some("Git Bash"), Path::new(r"C:\p"));

        assert_eq!(spec.program, PathBuf::from("powershell.exe"));
        assert_eq!(spec.args, vec!["-NoExit"]);
        assert_eq!(spec.cwd, PathBuf::from(r"C:\p"));
        assert_eq!(spec.window, Window::NewConsole);
    }
}
