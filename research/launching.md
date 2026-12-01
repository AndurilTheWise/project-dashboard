# Opening a Project in an editor, Explorer, and a terminal on Windows

Research for issue #7. Researched 2026-12-01. Machine facts were checked read-only on the owner's PC. Nothing was launched.

## Question

From a Tauri v2 app on Windows, how do we reliably:

1. detect the installed editors (Cursor, Antigravity, VS Code, Visual Studio) and their executables
2. open a Project folder in the chosen editor
3. open the Project folder in File Explorer
4. open Windows Terminal in the Project folder, falling back to PowerShell

The answer also covers the Tauri v2 capability config this needs, and paths that contain spaces or non-ASCII characters such as `bilişim sistemleri analizi ve tasarımı`.

## Recommendation (short)

- **Do all launching in Rust.** Write a few app-defined `#[tauri::command]`s (`open_in_editor`, `open_in_explorer`, `open_in_terminal`). Each one takes a **Project id**, never a raw path. The Rust side looks the folder up in the Catalog and launches with `std::process::Command` or the opener plugin's Rust API. The webview never receives shell or `open_path` permissions.
- **Editors:** spawn the editor's **GUI executable directly** with the folder as one argument, for example `Cursor.exe <folder>`. Do not go through the `cursor.cmd` / `code.cmd` shims. This avoids `cmd.exe`, the BatBadBut escaping rules, and a flashing console window. It is the same form VS Code's own installer registers for "Open with Code".
- **Explorer:** call `tauri_plugin_opener::open_path(folder, None)` from Rust. To show the folder selected inside its parent instead, call `reveal_item_in_dir`.
- **Terminal:** spawn `%LOCALAPPDATA%\Microsoft\WindowsApps\wt.exe` with `.current_dir(folder)` and `-d <folder>`. If it is missing, fall back to `powershell.exe -NoExit` with `.current_dir(folder)` in a new console.
- **No shell plugin.** Use the opener plugin only, and only for Explorer.

## 1. Editor detection

All four editors write standard Windows install metadata. Detect them in this order, stopping at the first hit for each editor:

| Editor | Primary source | Secondary sources | GUI exe to launch |
|---|---|---|---|
| Cursor | `HKCU\...\Uninstall\{DADADADA-ADAD-ADAD-ADAD-ADADADADADAD}}_is1` (DisplayName `Cursor (User)`): `InstallLocation` / `DisplayIcon` | `cursor.cmd` on PATH (`<install>\resources\app\bin\cursor.cmd`) | `<InstallLocation>\Cursor.exe` |
| Antigravity | `HKCU\...\Uninstall\{AA73B3E3-...}_is1` (DisplayName `Antigravity (User)`) | `antigravity.cmd` on PATH (`<install>\bin\antigravity.cmd`) | `<InstallLocation>\Antigravity.exe` |
| VS Code | `HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths\code.exe` | Uninstall key `Microsoft Visual Studio Code (User)`, `code.cmd` on PATH; check HKLM too for system installs | `<install>\Code.exe` |
| Visual Studio | `vswhere.exe -all -prerelease -property productPath` at `%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe` | HKLM `App Paths\devenv.exe` | `devenv.exe` (path from vswhere) |

Notes:

- **Match Uninstall entries on DisplayName and read `DisplayIcon` / `InstallLocation`.** Do not hard-code GUIDs. Scan `HKCU` and `HKLM` (plus `WOW6432Node`) `Software\Microsoft\Windows\CurrentVersion\Uninstall`. Cursor, Antigravity and VS Code are per-user Inno Setup installs (`_is1` suffix). The owner installed Cursor and Antigravity on `D:`, so we cannot guess their paths.
- **Use the PATH shims for detection only.** Each `.cmd` is a wrapper that runs `<GUI exe> <cli.js> %*` with `ELECTRON_RUN_AS_NODE=1`. The GUI exe sits at a fixed relative offset from it (`..\..\..\Cursor.exe` for Cursor, `..\Antigravity.exe` for Antigravity). VS Code documents that its installer adds `...\Microsoft VS Code\bin` to PATH. Cursor installs its shim with the "Install 'cursor' to shell" palette command.
- **Visual Studio:** `vswhere` is Microsoft's supported locator. It can return several instances. Here it returned only VS 2026 Community.
- **Store the detected exe paths, and re-check `Path::exists` before each launch.** An editor update or uninstall can make a stored path stale. Show a "not found, re-detect?" state rather than failing silently.
- **Settings override:** the owner should be able to set or override each editor's exe path by hand. Detection is a convenience, not the source of truth.

## 2. Opening a folder in an editor

```rust
use std::os::windows::process::CommandExt;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

std::process::Command::new(&editor_exe)   // absolute path to Cursor.exe / Code.exe / Antigravity.exe / devenv.exe
    .arg(&project_dir)                     // one argument; Rust quotes it
    .current_dir(&project_dir)
    .creation_flags(CREATE_NO_WINDOW)      // harmless for GUI apps; avoids a console if one is ever a console exe
    .spawn()?;                             // do not wait; the editor is long-lived
```

- **The `<exe> "<folder>"` form is the vendor's own.** VS Code's installer registers `"{app}\Code.exe" "%V"` as the folder context-menu command (`build/win32/code.iss`). Cursor and Antigravity are VS Code forks with the same Electron entry point. Opening a folder with `code <path>` is documented. `-n` / `--new-window` and `-r` / `--reuse-window` are optional flags.
- **Avoid the `.cmd` shims.** Spawning a `.bat`/`.cmd` goes through `cmd.exe`. Rust's std escapes arguments for batch files specially (CVE-2024-24576 fix, Rust 1.77.2) and returns `InvalidInput` when it cannot do so safely. The Rust docs warn that `cmd.exe` and `.bat` files decode arguments in a non-standard way. Launching the `.exe` directly sidesteps all of this, and avoids a console window flash.
- **Visual Studio:** this PC registers "Open with Visual Studio" (`AnyCode`) as `VSLauncher.exe "%1" source:Explorer`. `devenv.exe <folder>` is the expected form (`devenv /?` lists `folder` as a first argument), but Microsoft Learn's devenv page only documents solution and project files. Verify this in the prototype. If it misbehaves, use `VSLauncher.exe "<folder>"`, which is what Explorer itself does here.
- **Antigravity:** no primary CLI doc was found. The local `antigravity.cmd` is the same VS Code-style wrapper, so the same approach applies. Verify in the prototype.

## 3. Opening a folder in File Explorer

Use the **opener plugin's Rust API**:

```rust
use tauri_plugin_opener::OpenerExt;
app.opener().open_path(project_dir.to_string_lossy(), None::<&str>)?;   // opens the folder itself
// or: app.opener().reveal_item_in_dir(&project_dir)?;                   // opens the parent with the folder selected
```

- `tauri-plugin-opener` 2.7.3 depends on `open` v5 with the `shellexecute-on-windows` feature. For a directory, `open` calls `SHOpenFolderAndSelectItems` with the folder itself, and falls back to `ShellExecuteExW` with verb `explore`. These are wide-character (UTF-16) Win32 calls, so non-ASCII paths are safe. `open_path` with no app first checks that the path exists and returns an IO error if not, which maps neatly to **Missing**.
- `reveal_item_in_dir` uses `SHOpenFolderAndSelectItems` on the parent after `dunce::simplified` plus an existence check.
- The simplest fallback is `Command::new("explorer.exe").arg(dir)`. The `open` crate guards against a path being read as an Explorer switch (`/select,`, `/root,`); our paths come from the Catalog, so this is not a concern.

## 4. Opening a terminal in the folder

Primary path is Windows Terminal:

```rust
let wt_path = std::env::var_os("LOCALAPPDATA")
    .map(|d| std::path::PathBuf::from(d).join(r"Microsoft\WindowsApps\wt.exe"))
    .filter(|p| p.exists());               // None -> PowerShell fallback below
std::process::Command::new(wt_path.unwrap())
    .args(["-w", "new", "new-tab", "-d", "."])   // or "-w", "0" to add a tab to the last window
    .current_dir(&project_dir)
    .spawn()?;
```

- **Resolve `wt.exe` by its full alias path, not by PATH.** On this PC, `where wt` finds nothing: the user's `%LOCALAPPDATA%\Microsoft\WindowsApps` is **not** on PATH (the machine PATH lists other profiles' WindowsApps folders). The alias file itself exists. Microsoft's docs say to make sure PATH contains `%LOCALAPPDATA%\Microsoft\WindowsApps` and "don't attempt to make changes to `C:\Program Files\WindowsApps`". HKCU `App Paths\wt.exe` also exists, but it points at a **versioned** `C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_1.25.3131.0_...\wt.exe` that changes with every update, so do not use it.
- **Use `-d .` with `current_dir`, or pass the absolute path to `-d`.** `wt` uses `;` as its command delimiter, so a folder name containing `;` would split the command line. Passing `-d .` and setting the working directory keeps the path off wt's command line entirely. **Verify in the prototype** that wt resolves `-d .` against the caller's working directory. If it does not, pass the absolute path and escape `;` as `\;`. Rust's `arg()` quoting already handles spaces and trailing backslashes (`C:\x\` becomes `"C:\x\\"`).
- `-w new` always opens a new window, `-w 0` reuses the most recent window, and `-p "<profile>"` picks a profile. The owner's `windowingBehavior` setting also affects new-window vs. new-tab behaviour.
- Windows Terminal was installed here as Store package `Microsoft.WindowsTerminal 1.25.3131.0`. Detect it with `Path::exists` on the alias, or with `Get-AppxPackage`-equivalent logic.

Fallback is plain PowerShell in its own console:

```rust
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
std::process::Command::new("powershell.exe")      // System32; pwsh 7 is not installed here
    .arg("-NoExit")
    .current_dir(&project_dir)
    .creation_flags(CREATE_NEW_CONSOLE)
    .spawn()?;
```

- Pass the folder **only via `current_dir`**, never inside `-Command`. That way no path is ever parsed as PowerShell code. The machine's own Explorer verb does the less safe `Set-Location -literalPath '%V'`, which breaks on a `'` in a folder name.
- If `pwsh.exe` (PowerShell 7) is found later, prefer it. It was not present on this PC.

## 5. Tauri v2 capability config

Launching runs inside our own Rust commands, so the webview needs **no** opener or shell permissions:

- App commands registered with `invoke_handler` are allowed for all windows by default. To restrict which ones the frontend may call, list them with `tauri_build::AppManifest::new().commands(&["open_in_editor", "open_in_explorer", "open_in_terminal", ...])` in `build.rs` and grant them in a capability.
- Calling the opener plugin **from Rust** (`app.opener()...`) is not gated by capabilities. Capabilities gate the IPC commands the webview invokes.
- Minimal `src-tauri/capabilities/default.json`:

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "main-capability",
  "windows": ["main"],
  "permissions": ["core:default"]
}
```

If we ever do call the opener from JS instead, the default set (`opener:default` = `allow-open-url`, `allow-reveal-item-in-dir`, `allow-default-urls`) does **not** include `open_path`. That would need a scoped entry such as:

```json
{ "identifier": "opener:allow-open-path", "allow": [{ "path": "D:/**" }, { "path": "$HOME/**" }] }
```

A scope entry can also carry an `app` field (`true`, `false` or a program name) to control the `with` argument. The JS scope can only be as narrow as a glob, which is weaker than "only Catalog folders". That is why the Rust-command design is recommended.

- **Shell plugin is unnecessary.** Its `Command.create` needs a named, arg-validated scope per program (`shell:allow-execute` / `allow-spawn`), and its `open` is superseded by the opener plugin. We would have to whitelist dynamic editor paths found at runtime, which its static scopes model poorly.

## 6. Spaces and non-ASCII paths

- **Use `PathBuf` / `OsString` end to end.** Rust's `Command` uses `CreateProcessW` (UTF-16). The opener uses `ShellExecuteExW`, `ILCreateFromPathW` and `SHOpenFolderAndSelectItems` (UTF-16). `ş`, `ı` and `ç` survive as long as the path is never round-tripped through a narrow string.
- **Do not convert paths to `String` for launching.** The opener's `open_path` takes `impl Into<String>`, so call `to_string_lossy()` there. That is only lossy for unpaired surrogates, which real folder names do not contain. Prefer `reveal_item_in_dir(&Path)` where it fits.
- **The system ANSI code page here is 1254 (Turkish), with console output code page 65001.** Anything that goes through a narrow-character path (`cmd.exe` batch files, `%1` expansion in legacy tools, `-A` Win32 APIs) can mangle `ı` and `ş`. This is one more reason to avoid `.cmd` shims and `cmd /c start`.
- **Let `Command::arg` quote.** It applies the MSVC argv rules, which the Electron editors and `wt` follow. Never build a single command string, and never use `raw_arg` with a path.
- **Strip `\\?\` prefixes before launching.** Use `dunce::simplified`, as the opener does. Some apps, including Explorer and Electron, mishandle verbatim paths, and `std::fs::canonicalize` returns them.
- **Prototype test set:** the folder `bilişim sistemleri analizi ve tasarımı`, a path with spaces on `D:`, a path ending in `\`, a folder name containing `;` and `'`, and a Missing folder (should produce a clear error, not a launch).

## Local install facts (this PC, 2026-12-01)

| Item | Found |
|---|---|
| Cursor | `D:\cursor\Cursor.exe`; shim `D:\cursor\resources\app\bin\cursor.cmd` (on user PATH); Uninstall `Cursor (User)` (HKCU); **no** App Paths entry |
| Antigravity | `D:\Antigravity\Antigravity.exe`; shim `D:\Antigravity\bin\antigravity.cmd` (on user PATH); Uninstall `Antigravity (User)` (HKCU); no App Paths entry |
| VS Code | `C:\Users\<user>\AppData\Local\Programs\Microsoft VS Code\Code.exe`; `bin\code.cmd` on user PATH; HKCU App Paths `code.exe`; Uninstall `Microsoft Visual Studio Code (User)` |
| Visual Studio | Community 2026 at `D:\Microsoft Visual Studio 2026\Common7\IDE\devenv.exe` (vswhere and HKLM App Paths `devenv.exe` agree); Explorer verb `AnyCode` uses `VSLauncher.exe "%1"` |
| Windows Terminal | Store package 1.25.3131.0; alias `%LOCALAPPDATA%\Microsoft\WindowsApps\wt.exe` exists but **that folder is not on PATH** (`where wt` fails); HKCU App Paths `wt.exe` points to a versioned package path |
| PowerShell | Windows PowerShell 5.1 at `C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe`; PowerShell 7 not installed |
| Code pages | ACP 1254 (Turkish); console output 65001 |
| Folder context menus | None registered for VS Code or Cursor; `Powershell`, `cmd`, `git_shell`, `WSL` and `AnyCode` are registered |

## Open questions for the owner

1. Should editor actions open a **new window** each time, or reuse the last window (`-n` vs `-r` for the VS Code family)?
2. Should the terminal open a **new window** or a **new tab** in the last Windows Terminal window (`-w new` vs `-w 0`)? Should it use a specific wt profile, such as Git Bash?
3. Should "Explorer" open the folder itself, or open the parent with the folder selected?
4. Should each Project remember a **preferred editor**, or is there one global default plus a menu?

## Sources

- Tauri v2 Opener plugin: https://v2.tauri.app/plugin/opener/
- Tauri v2 Shell plugin: https://v2.tauri.app/plugin/shell/
- Tauri v2 Capabilities: https://v2.tauri.app/security/capabilities/
- `tauri_plugin_opener::Opener` API (2.7.3): https://docs.rs/tauri-plugin-opener/latest/tauri_plugin_opener/struct.Opener.html
- Opener source (`open.rs`, `reveal_item_in_dir.rs`, `scope_entry.rs`, `commands.rs`, `permissions/default.toml`, `Cargo.toml`): https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/opener
- `open` crate Windows implementation: https://github.com/Byron/open-rs/blob/main/src/windows.rs
- Rust `std::process::Command` (Windows arg handling, program lookup): https://doc.rust-lang.org/std/process/struct.Command.html
- Rust CVE-2024-24576 (BatBadBut) advisory: https://blog.rust-lang.org/2024/04/09/cve-2024-24576/
- VS Code command line interface: https://code.visualstudio.com/docs/configure/command-line
- VS Code installer script (folder context-menu and App Paths registration): https://github.com/microsoft/vscode/blob/main/build/win32/code.iss
- Cursor shell command: https://docs.cursor.com/configuration/shell
- Windows Terminal command-line arguments: https://learn.microsoft.com/en-us/windows/terminal/command-line-arguments
- devenv command-line switches: https://learn.microsoft.com/en-us/visualstudio/ide/reference/devenv-command-line-switches
- vswhere: https://github.com/microsoft/vswhere
