//! Finding installed editors (docs/spec.md §7, research #7).
//!
//! Sources, per editor: Windows "Uninstall" entries (matched on DisplayName, never on GUIDs),
//! VS Code's App Paths entry, and `vswhere` for Visual Studio. The GUI executable is
//! launched directly, never a `.cmd` shim.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// An editor that can open a Project folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Editor {
    /// Stable id stored in settings (`vscode`, `cursor`, `antigravity`, `visualstudio`).
    pub id: String,
    pub name: String,
    #[serde(skip)]
    pub exe: PathBuf,
    /// VS Code-family editors accept `--new-window`.
    #[serde(skip)]
    pub supports_new_window: bool,
}

/// Known editors, in menu order.
struct Known {
    id: &'static str,
    name: &'static str,
    /// Uninstall DisplayName prefix.
    display_name: &'static str,
    exe_name: &'static str,
    supports_new_window: bool,
}

const KNOWN: [Known; 3] = [
    Known {
        id: "vscode",
        name: "VS Code",
        display_name: "Microsoft Visual Studio Code",
        exe_name: "Code.exe",
        supports_new_window: true,
    },
    Known {
        id: "cursor",
        name: "Cursor",
        display_name: "Cursor",
        exe_name: "Cursor.exe",
        supports_new_window: true,
    },
    Known {
        id: "antigravity",
        name: "Antigravity",
        display_name: "Antigravity",
        exe_name: "Antigravity.exe",
        supports_new_window: true,
    },
];

pub const VISUAL_STUDIO_ID: &str = "visualstudio";

/// One Windows Uninstall entry, as far as detection cares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UninstallEntry {
    pub display_name: String,
    pub install_location: Option<PathBuf>,
    pub display_icon: Option<String>,
}

/// Facts gathered from the system; kept separate so detection rules can be tested.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    pub uninstall: Vec<UninstallEntry>,
    /// HKCU/HKLM `App Paths\code.exe`.
    pub vscode_app_path: Option<PathBuf>,
    /// `vswhere -latest -prerelease -property productPath`.
    pub visual_studio: Option<PathBuf>,
}

/// Editors whose executable exists, in menu order.
pub fn editors_from(sources: &Sources, exists: impl Fn(&Path) -> bool) -> Vec<Editor> {
    let mut found = Vec::new();
    for known in &KNOWN {
        let from_app_path = (known.id == "vscode")
            .then(|| sources.vscode_app_path.clone())
            .flatten();
        let exe = from_app_path
            .into_iter()
            .chain(
                sources
                    .uninstall
                    .iter()
                    .filter(|e| e.display_name.starts_with(known.display_name))
                    .flat_map(|e| candidates(e, known.exe_name)),
            )
            .find(|p| exists(p));
        if let Some(exe) = exe {
            found.push(Editor {
                id: known.id.into(),
                name: known.name.into(),
                exe,
                supports_new_window: known.supports_new_window,
            });
        }
    }
    if let Some(exe) = sources.visual_studio.as_ref().filter(|p| exists(p)) {
        found.push(Editor {
            id: VISUAL_STUDIO_ID.into(),
            name: "Visual Studio".into(),
            exe: exe.clone(),
            supports_new_window: false,
        });
    }
    found
}

/// Possible exe paths from an Uninstall entry: `InstallLocation\<exe>`, then `DisplayIcon`.
fn candidates(entry: &UninstallEntry, exe_name: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = &entry.install_location {
        out.push(dir.join(exe_name));
    }
    if let Some(icon) = &entry.display_icon {
        let path = PathBuf::from(clean_icon_path(icon));
        if path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(exe_name))
        {
            out.push(path);
        }
    }
    out
}

/// `"D:\cursor\Cursor.exe",0` → `D:\cursor\Cursor.exe`.
fn clean_icon_path(icon: &str) -> &str {
    let without_index = match icon.rsplit_once(',') {
        Some((path, index)) if index.trim().parse::<i32>().is_ok() => path,
        _ => icon,
    };
    without_index.trim().trim_matches('"')
}

/// Reads the real system sources (registry and vswhere).
pub fn detect() -> Vec<Editor> {
    editors_from(&system::read_sources(), Path::exists)
}

#[cfg(windows)]
mod system {
    use std::path::PathBuf;
    use std::process::Command;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    use super::{Sources, UninstallEntry};

    const UNINSTALL: [&str; 2] = [
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ];
    const CODE_APP_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths\code.exe";

    pub fn read_sources() -> Sources {
        Sources {
            uninstall: uninstall_entries(),
            vscode_app_path: code_app_path(),
            visual_studio: vswhere(),
        }
    }

    fn uninstall_entries() -> Vec<UninstallEntry> {
        let mut entries = Vec::new();
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            for path in UNINSTALL {
                let Ok(root) = RegKey::predef(hive).open_subkey(path) else {
                    continue;
                };
                for name in root.enum_keys().filter_map(Result::ok) {
                    let Ok(key) = root.open_subkey(&name) else {
                        continue;
                    };
                    let Ok(display_name) = key.get_value::<String, _>("DisplayName") else {
                        continue;
                    };
                    entries.push(UninstallEntry {
                        display_name,
                        install_location: key
                            .get_value::<String, _>("InstallLocation")
                            .ok()
                            .filter(|s| !s.is_empty())
                            .map(PathBuf::from),
                        display_icon: key.get_value::<String, _>("DisplayIcon").ok(),
                    });
                }
            }
        }
        entries
    }

    fn code_app_path() -> Option<PathBuf> {
        [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
            .into_iter()
            .find_map(|hive| {
                let key = RegKey::predef(hive).open_subkey(CODE_APP_PATH).ok()?;
                key.get_value::<String, _>("")
                    .ok()
                    .map(|v| PathBuf::from(v.trim_matches('"')))
            })
    }

    fn vswhere() -> Option<PathBuf> {
        let base = std::env::var_os("ProgramFiles(x86)")?;
        let exe = PathBuf::from(base).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
        let mut command = Command::new(exe);
        command.args([
            "-latest",
            "-prerelease",
            "-property",
            "productPath",
            "-utf8",
        ]);
        crate::process::hide_console_window(&mut command);
        let out = command.output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let line = text.lines().next()?.trim();
        (!line.is_empty()).then(|| PathBuf::from(line))
    }
}

#[cfg(not(windows))]
mod system {
    pub fn read_sources() -> super::Sources {
        super::Sources::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn entry(name: &str, location: Option<&str>, icon: Option<&str>) -> UninstallEntry {
        UninstallEntry {
            display_name: name.into(),
            install_location: location.map(PathBuf::from),
            display_icon: icon.map(String::from),
        }
    }

    fn exists_in(paths: &[&str]) -> impl Fn(&Path) -> bool {
        let set: HashSet<PathBuf> = paths.iter().map(PathBuf::from).collect();
        move |p: &Path| set.contains(p)
    }

    #[test]
    fn finds_the_owners_editors_in_menu_order() {
        let sources = Sources {
            uninstall: vec![
                entry("Cursor (User)", Some(r"D:\cursor\"), None),
                entry("Antigravity (User)", Some(r"D:\Antigravity\"), None),
                entry(
                    "Microsoft Visual Studio Code (User)",
                    Some(r"C:\Users\o\AppData\Local\Programs\Microsoft VS Code\"),
                    None,
                ),
                entry("Git", Some(r"C:\Program Files\Git\"), None),
            ],
            vscode_app_path: None,
            visual_studio: Some(PathBuf::from(
                r"D:\Microsoft Visual Studio 2026\Common7\IDE\devenv.exe",
            )),
        };
        let exists = exists_in(&[
            r"D:\cursor\Cursor.exe",
            r"D:\Antigravity\Antigravity.exe",
            r"C:\Users\o\AppData\Local\Programs\Microsoft VS Code\Code.exe",
            r"D:\Microsoft Visual Studio 2026\Common7\IDE\devenv.exe",
        ]);

        let editors = editors_from(&sources, exists);

        let ids: Vec<&str> = editors.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["vscode", "cursor", "antigravity", "visualstudio"]);
        assert_eq!(editors[1].exe, PathBuf::from(r"D:\cursor\Cursor.exe"));
        assert!(!editors[3].supports_new_window);
    }

    #[test]
    fn vscode_app_path_wins() {
        let sources = Sources {
            vscode_app_path: Some(PathBuf::from(r"C:\VSCode\Code.exe")),
            ..Default::default()
        };

        let editors = editors_from(&sources, exists_in(&[r"C:\VSCode\Code.exe"]));

        assert_eq!(editors[0].exe, PathBuf::from(r"C:\VSCode\Code.exe"));
    }

    #[test]
    fn falls_back_to_display_icon() {
        let sources = Sources {
            uninstall: vec![entry(
                "Cursor (User)",
                None,
                Some(r#""D:\cursor\Cursor.exe",0"#),
            )],
            ..Default::default()
        };

        let editors = editors_from(&sources, exists_in(&[r"D:\cursor\Cursor.exe"]));

        assert_eq!(editors[0].exe, PathBuf::from(r"D:\cursor\Cursor.exe"));
    }

    #[test]
    fn skips_editors_whose_exe_is_gone() {
        let sources = Sources {
            uninstall: vec![entry("Cursor (User)", Some(r"D:\cursor\"), None)],
            ..Default::default()
        };

        assert!(editors_from(&sources, |_| false).is_empty());
    }

    #[test]
    fn icon_path_cleanup() {
        assert_eq!(
            clean_icon_path(r#""C:\a b\Code.exe",0"#),
            r"C:\a b\Code.exe"
        );
        assert_eq!(clean_icon_path(r"C:\x\Code.exe"), r"C:\x\Code.exe");
        assert_eq!(
            clean_icon_path(r"C:\odd,name\Code.exe"),
            r"C:\odd,name\Code.exe"
        );
    }

    #[test]
    fn editors_serialise_without_paths() {
        let editor = Editor {
            id: "vscode".into(),
            name: "VS Code".into(),
            exe: PathBuf::from(r"C:\secret\Code.exe"),
            supports_new_window: true,
        };

        let json = serde_json::to_value(&editor).unwrap();

        assert_eq!(
            json,
            serde_json::json!({ "id": "vscode", "name": "VS Code" })
        );
    }
}

/// Manual check against this PC's registry. Run with `cargo test -- --ignored real_editors --nocapture`.
#[cfg(test)]
mod real {
    #[test]
    #[ignore = "reads the real registry; run by hand"]
    fn real_editors() {
        for editor in super::detect() {
            println!(
                "{} ({}) -> {}",
                editor.name,
                editor.id,
                editor.exe.display()
            );
        }
    }
}
