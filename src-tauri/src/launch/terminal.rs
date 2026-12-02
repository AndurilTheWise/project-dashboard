//! Which shells "Open terminal here" can use (docs/spec.md §6.4): Windows Terminal's own
//! profiles, plus Git Bash whenever Git for Windows is installed (owner decision on #23).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The profile name "Open terminal here" uses for Git Bash.
pub const GIT_BASH: &str = "Git Bash";

/// Visible profile names in a Windows Terminal settings or fragment file (JSON with comments).
/// `profiles` is either `{ "list": [...] }` or, in older files, the list itself.
pub fn profile_names(json: &str) -> Vec<String> {
    let Ok(root) = json5::from_str::<Value>(json) else {
        return Vec::new();
    };
    let list = match &root["profiles"] {
        Value::Array(list) => list.as_slice(),
        other => other["list"].as_array().map_or(&[][..], Vec::as_slice),
    };
    list.iter()
        .filter(|p| p["hidden"].as_bool() != Some(true))
        .filter_map(|p| p["name"].as_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect()
}

/// Profile names from every Terminal settings file and fragment on this PC, without duplicates.
pub fn terminal_profiles() -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for file in profile_files() {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for name in profile_names(&text) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// The choices Settings offers: the Terminal profiles, plus Git Bash if Git is installed
/// and Terminal doesn't already have a profile by that name.
pub fn profile_choices(mut profiles: Vec<String>, has_git_bash: bool) -> Vec<String> {
    if has_git_bash && !profiles.iter().any(|p| p == GIT_BASH) {
        profiles.push(GIT_BASH.to_string());
    }
    profiles
}

/// Git for Windows' `bash.exe`, if installed.
pub fn git_bash() -> Option<PathBuf> {
    git_install_dirs()
        .into_iter()
        .map(|dir| dir.join(r"bin\bash.exe"))
        .find(|bash| bash.is_file())
}

fn git_install_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_LOCAL_MACHINE;
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\GitForWindows")
            && let Ok(path) = key.get_value::<String, _>("InstallPath")
        {
            dirs.push(PathBuf::from(path));
        }
    }
    for (var, rel) in [
        ("ProgramFiles", "Git"),
        ("ProgramFiles(x86)", "Git"),
        ("LOCALAPPDATA", r"Programs\Git"),
    ] {
        if let Some(base) = std::env::var_os(var) {
            dirs.push(PathBuf::from(base).join(rel));
        }
    }
    dirs
}

/// Terminal's settings files (Store, Preview, unpackaged) and every fragment file.
fn profile_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        for package in [
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe",
            "Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe",
        ] {
            files.push(
                local
                    .join("Packages")
                    .join(package)
                    .join(r"LocalState\settings.json"),
            );
        }
        files.push(local.join(r"Microsoft\Windows Terminal\settings.json"));
        files.extend(fragment_files(
            &local.join(r"Microsoft\Windows Terminal\Fragments"),
        ));
    }
    if let Some(shared) = std::env::var_os("ProgramData").map(PathBuf::from) {
        files.extend(fragment_files(
            &shared.join(r"Microsoft\Windows Terminal\Fragments"),
        ));
    }
    files
}

/// `<fragments>\<app>\*.json`.
fn fragment_files(fragments: &Path) -> Vec<PathBuf> {
    let Ok(apps) = fs::read_dir(fragments) else {
        return Vec::new();
    };
    apps.filter_map(Result::ok)
        .filter_map(|app| fs::read_dir(app.path()).ok())
        .flat_map(|files| files.filter_map(Result::ok).map(|f| f.path()))
        .filter(|f| {
            f.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_visible_profile_names_from_settings_with_comments() {
        let json = r#"{
            // The default profile
            "defaultProfile": "{61c54bbd}",
            "profiles": {
                "defaults": {},
                "list": [
                    { "guid": "{61c54bbd}", "name": "Windows PowerShell", "hidden": false },
                    { "name": "Command Prompt" },
                    { "name": "Visual Studio Debug Console", "hidden": true },
                    { "name": "Ubuntu", "source": "Windows.Terminal.Wsl", },
                ],
            },
        }"#;

        assert_eq!(
            profile_names(json),
            vec!["Windows PowerShell", "Command Prompt", "Ubuntu"]
        );
    }

    #[test]
    fn reads_fragments_and_old_style_profile_lists() {
        let fragment = r#"{ "profiles": [ { "name": "Git Bash", "commandline": "bash.exe" } ] }"#;

        assert_eq!(profile_names(fragment), vec!["Git Bash"]);
    }

    #[test]
    fn unreadable_or_odd_files_give_no_profiles() {
        for json in [
            "not json",
            "{}",
            r#"{ "profiles": 3 }"#,
            r#"{ "profiles": { "list": [ { "name": "" } ] } }"#,
        ] {
            assert!(profile_names(json).is_empty(), "{json}");
        }
    }

    #[test]
    fn git_bash_is_offered_when_git_is_installed_and_terminal_lacks_it() {
        let terminal = vec!["Windows PowerShell".to_string()];

        assert_eq!(
            profile_choices(terminal.clone(), true),
            vec!["Windows PowerShell", GIT_BASH]
        );
        assert_eq!(profile_choices(terminal.clone(), false), terminal);
        assert_eq!(
            profile_choices(vec![GIT_BASH.to_string()], true),
            vec![GIT_BASH],
            "not listed twice"
        );
    }
}

/// Reads this PC's real Terminal profiles and Git Bash (read-only).
/// Run with `cargo test -- --ignored real_terminal --nocapture`.
#[cfg(test)]
mod real {
    #[test]
    #[ignore = "reads this PC's Windows Terminal settings; run by hand"]
    fn real_terminal_profiles() {
        let profiles = super::terminal_profiles();
        let bash = super::git_bash();
        println!("profiles: {profiles:?}");
        println!("git bash: {bash:?}");
        println!(
            "choices: {:?}",
            super::profile_choices(profiles, bash.is_some())
        );
    }
}

/// Opens a real Git Bash tab in the owner's non-ASCII folder through the real launch path.
/// Run with `cargo test -- --ignored real_git_bash_tab`.
#[cfg(test)]
mod real_launch {
    use crate::launch::{Shell, Spawner, SystemSpawner, terminal_spec, windows_terminal};
    use std::path::PathBuf;

    #[test]
    #[ignore = "opens a terminal tab; run by hand"]
    fn real_git_bash_tab() {
        let folder = PathBuf::from(std::env::var("USERPROFILE").unwrap())
            .join(r"Desktop\bilişim sistemleri analizi ve tasarımı");
        let bash = super::git_bash().expect("Git Bash");
        let spec = terminal_spec(
            windows_terminal().as_deref(),
            Shell::GitBash(&bash),
            &folder,
        );
        SystemSpawner.spawn(&spec).unwrap();
    }
}
