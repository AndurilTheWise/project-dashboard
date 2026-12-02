# Project Dashboard: build spec (v1)

A personal Windows desktop app that keeps a **Catalog** of the owner's scattered project folders, so any **Project** can be found, understood, and resumed. Vocabulary follows `GLOSSARY.md`.

This spec is the destination of the wayfinder map ([#1](https://github.com/AndurilTheWise/project-dashboard/issues/1)). Each section links the ticket that settled it. Items marked were never put to the owner as a question; they are proposed defaults.

## 1. Principles

- **Catalog only.** The app never moves, renames, deletes, or writes into a Project folder. The single exception is the opt-in "Trust this folder" action (§6.4), which changes the owner's *global* git config after a confirm.
- **Local only.** There is no network, no GitHub API, and no `git fetch`. All git facts come from what is already on this PC.
- **One owner, one PC.** There is no sync, no accounts, and no other operating systems.
- **Never block the board.** Any failure (git missing, a repo erroring, a folder gone) degrades one card or adds one banner. The board always renders.
- **No background watching and no tray icon.** The app re-scans when it opens and when the owner clicks Refresh.

## 2. Tech stack

| Concern | Choice | Settled in |
|---|---|---|
| Shell | Tauri 2 (Rust backend), toolchain Rust stable-msvc + VS C++ workload | map Notes, [#2](https://github.com/AndurilTheWise/project-dashboard/issues/2) |
| UI | React + TypeScript (Vite) | map Notes |
| Catalog storage | One `catalog.json` owned by Rust, read and written with `serde_json`, saved atomically (temp file → `sync_all` → `rename`), with `schemaVersion` and `#[serde(default)]`. Not `tauri-plugin-store`. | [#6](https://github.com/AndurilTheWise/project-dashboard/issues/6) |
| Git reading | Shell out to the installed `git` behind a Rust trait, so a `gix` backend can replace it later. `git2` ruled out. | [#5](https://github.com/AndurilTheWise/project-dashboard/issues/5) |
| Launching | Rust `#[tauri::command]`s that take a **Project id**, never a raw path. The webview gets no shell or opener permissions. | [#7](https://github.com/AndurilTheWise/project-dashboard/issues/7) |
| Fonts | IBM Plex Sans (UI) and JetBrains Mono (branches, paths), **bundled with the app**, not loaded from Google Fonts | [#3](https://github.com/AndurilTheWise/project-dashboard/issues/3) |
| Tests | Rust: `cargo test` (Catalog, scanning, git parsing against temp repos). UI: Vitest + Testing Library with the Tauri `invoke` mocked. | — |

## 3. Data model: the Catalog

File: `%APPDATA%\<app identifier>\catalog.json`, resolved with `app.path().app_data_dir()`. It is pretty-printed, with `projects` sorted by `id` so diffs and backups stay readable.

```jsonc
{
  "schemaVersion": 1,
  "settings": {
    "defaultEditor": "vscode",          // id from editor detection; default VS Code (#10)
    "terminalProfile": null,            // null = Windows Terminal default profile (#10)
    "rescanOnStartup": true
  },
  "scanRoots": [
    { "id": "sr_01", "path": "C:\\Users\\owner\\Desktop", "addedAt": "…", "builtIn": true }
  ],
  "ignoredPaths": ["C:\\Users\\owner\\Desktop\\scratch-repo"],   // removed discovered Projects (§5.5)
  "projects": [
    {
      "id": "p_01",                      // stable; the path can change on relocate
      "path": "C:\\Users\\owner\\Desktop\\brainscans",
      "name": "brainscans",              // the folder name
      "origin": "discovered",            // "discovered" | "manual"
      "scanRootId": "sr_01",             // null when manual
      "status": "active",                // active | paused | done | abandoned
      "tags": ["ml", "python"],          // inline strings; the Tag list is the union across Projects
      "description": "Brain MRI Tumor Detection",
      "descriptionEdited": false,        // true once the owner edits it; then the README no longer overwrites it
      "suggestionDismissedAt": null,     // "Keep active" on the 90-day nudge
      "missing": false,
      "missingSince": null,
      "addedAt": "…"
    }
  ]
}
```

**Stored vs derived.** The Catalog stores only what the owner said plus identity (id, path, origin). Git health, `isGitRepo`, and Last Activity are **derived on every scan** and held in memory, never persisted. One exception: the last known Last Activity is cached in the Catalog so the board can render instantly before the scan finishes.

**Safety copies ([#11](https://github.com/AndurilTheWise/project-dashboard/issues/11)).** Before the first write of each day, copy `catalog.json` to `backups/catalog-YYYY-MM-DD.json` in the same folder and keep the newest 7.

**Location is fixed** in `%APPDATA%`; the app offers no way to put it in OneDrive or Google Drive. If the file is copied to a new PC, Projects whose paths don't exist show as Missing and are fixed one at a time with Locate….

## 4. Scanning

### 4.1 When
- **On startup:** render the board from `catalog.json` at once, then scan in the background and update the cards as results arrive.
- **On Refresh:** the same scan. The button shows progress while it runs, and pressing it again does nothing until the scan finishes.

### 4.2 Discovery
- **Built-in Scan Roots:** `Desktop`, `Desktop\Coding`, `Documents\GitHub`. The owner can add more and remove any (§7.4).
- **Depth:** look up to **3 levels** below each Scan Root for folders containing `.git`.
- **Stop at a repo:** once a folder is a repo, don't descend into it. Nested repos and submodules are not separate Projects. A Scan Root that is itself a repo is a Project.
- **Skip while walking:** hidden folders and `node_modules`, `.venv`, `venv`, `target`, `dist`, `build`, `__pycache__`.
- **De-duplicate by normalised path**, case-insensitive on Windows. A folder reachable from two Scan Roots, or one that is both hand-added and discovered, is one Project. Hand-added wins its `origin`.
- **Hand-added folders** are re-checked for `.git` on every scan. A folder that later becomes a repo simply starts showing git health.
- **`ignoredPaths`** are never re-added by discovery.

### 4.3 New Projects
- **Name:** the folder name.
- **Status:** **Active** if Last Activity is within 90 days, otherwise **Paused**. This keeps the first run from flooding the board with "Pause?" nudges.
- **Description:** auto-filled from the README (`README.md`, `README.txt`, `README`, case-insensitive). Take the first non-empty line, with markdown markers stripped (`#`, `*`, links). Skip lines that are just a generic heading (`Overview`, `Introduction`, `About`, or the Project's own name) and use the next line instead. Re-read on each scan until `descriptionEdited` is true. Empty if nothing fits.

### 4.4 Missing
A Catalog path that no longer exists gets `missing: true` (and `missingSince` is set the first time). The Project keeps its Status, Tags and description. If the folder reappears at the same path, the flag clears by itself.

## 5. Git and Last Activity

### 5.1 Reading ([#5](https://github.com/AndurilTheWise/project-dashboard/issues/5))
For each repo, run `git --no-optional-locks status --porcelain=v2 --branch` and `git log -1 --format=%cI`. Spawn with `CREATE_NO_WINDOW`, run Projects in parallel with a bounded pool, and give **every call a timeout**.

### 5.2 Facts shown
- **Branch:** the current branch name. A detached HEAD shows "detached at <short sha>". A merge or rebase in progress shows "merge in progress" / "rebase in progress".
- **Uncommitted:** tracked changes plus untracked files. Gitignored files never count. The card shows the total ("9 uncommitted"); the drawer splits it ("4 changed, 5 new").
- **Unpushed:** commits ahead of upstream, compared with what this PC last fetched. The drawer adds the hint "Compared with what this PC last fetched." "Behind" is never shown.
- **No remote at all:** a quiet dashed "no remote" tag, not a warning.
- **Remote exists but the branch has no upstream:** an orange "not pushed" badge.
- **Clean:** "clean" when there is an upstream and nothing is uncommitted or unpushed.

### 5.3 Needs attention
A Project **needs attention** when it has uncommitted changes, unpushed commits, "not pushed", a detached HEAD, a merge or rebase in progress, or a git error. Its card gets an orange border, and its column header counts these ("2 need attention").

### 5.4 Last Activity
- **Git repo:** the **later** of the last commit's committer date and the newest modification time among the files git reports as changed or untracked.
- **Not a git repo:** the newest file modification time in the folder, skipping the folders listed in §4.2. **Cap the walk** (e.g. 20,000 entries); if the cap is hit, use the newest time seen so far.
- **Missing:** the last cached value.

### 5.5 Edge cases ([#9](https://github.com/AndurilTheWise/project-dashboard/issues/9))
| Case | Behaviour |
|---|---|
| Git not installed | One top banner, "Git isn't installed, so git details are hidden", with a link to git-scm.com. Cards show "git unavailable"; Last Activity uses the non-git rule. |
| Dubious ownership | The card says "Git refused to read this folder (owner mismatch)". A **Trust this folder** button, after a confirm dialog, runs `git config --global --add safe.directory <path>` for that folder only, then re-reads it. |
| "Filename too long" | The card shows "git error: path too long"; the drawer explains `git config --global core.longpaths true`. The app never changes this setting itself. |
| Any other error or timeout | "git error" in orange on the card; git's stderr in the drawer. |

## 6. Screens

The visual design is the Claude Design canvas (owner-approved, private to the owner): <https://claude.ai/code/artifact/4c1c432a-eb95-46c6-8af0-f26c50b5d234>. Implement it with the project's own components. Colour, type and card details are also written into [#3](https://github.com/AndurilTheWise/project-dashboard/issues/3) and [#4](https://github.com/AndurilTheWise/project-dashboard/issues/4), so this spec doesn't depend on that link.

**Theme:** dark navy only. Base `#0A1122`, header `#0D162C`, column `#0F1A33`, card `#172647` (border `#263A66`), primary `#6E97FF`. Status colours also differ in shape: Active `#4FE09A` dot, Paused `#F4C04E` pause bars, Done `#93C0F2` rounded square, Abandoned `#9299A8` ring. Needs-attention `#FF8A5C`, Missing `#FF7A6B`. Keyboard focus is a 2 px `#8FB0FF` outline.

### 6.1 Main screen: the Status board ([#3](https://github.com/AndurilTheWise/project-dashboard/issues/3))
- **Top bar:** logo, "Project Dashboard", Project count, a search box (matches name, description and Tags, case-insensitive), **Refresh**, the primary button **+ Add folder**, and a settings button (§6.4).
- **Four columns:** Active, Paused, Done, Abandoned, each with a count and a needs-attention count. Done and Abandoned are quieter (transparent column, smaller and dimmer cards). Each column scrolls on its own. Below about 940 px wide the board scrolls sideways.
- **Order within a column:** newest Last Activity first.
- **Card:** name and Last Activity (relative: "today", "2 days ago", "7 months ago"), a one-line description (or an italic "No description"), Tag chips, and the git line (§5.2) or "not a git repo".
- **On hover or focus,** a small toolbar shows the quick actions: open in default editor, Explorer, terminal.
- **90-day nudge:** an Active, present Project with no activity for 90+ days shows "No activity in 90+ days. Pause?" with **Pause** (sets Paused) and **Keep active** (sets `suggestionDismissedAt`). A dismissed nudge comes back only after another 90 days without activity counted from the dismissal.
- **Missing card:** stays in its Status column with a **dashed red border**, a red "Missing" badge, the old path, and **Locate…** / **Remove** in place of the quick actions.
- **States:** "Nothing here" in an empty column. When search matches nothing, the board is replaced by a "No projects match '…'" screen with **Clear search**.

### 6.2 Project detail drawer ([#4](https://github.com/AndurilTheWise/project-dashboard/issues/4))
Clicking a card opens a 540 px drawer from the right over a dimmed board. Escape, the close button, or a click outside closes it. Edits save immediately to the Catalog.
- **Header:** name, Status dot and label, Last Activity.
- **Project Status:** a four-way segmented picker, with the nudge above it when it applies.
- **Description:** an editable text area. Hint: "Starts from the README. Edits are saved in the dashboard only."
- **Tags:** removable chips and an "Add tag, press Enter" input. Tags are trimmed, duplicates ignored, and case is preserved.
- **Git health:** rows for Branch, Upstream, Uncommitted (with the changed/new split) and Unpushed (with the fetch hint), plus the error or "Trust this folder" panel when relevant.
- **Folder:** the full path in monospace, selectable.
- **Footer:** **Open in editor** (primary, default editor) with an **Open with ▾** menu of the other detected editors, **Open in Explorer**, **Open terminal here**.
- **Missing panel:** "This folder is no longer where it used to be", the old path, then **Locate…** / **Remove**. Locate… opens a folder picker. The chosen folder is checked and described ("Folder found. It is a git repo on branch main."), with a note that Status, Tags and description stay. Then **Use this folder** / **Cancel**. Remove only takes the Project off the dashboard; nothing on disk changes.

### 6.3 Add folder
**+ Add folder** opens the native folder picker. The chosen folder becomes a `manual` Project (Status per §4.3), or an existing Project is focused if it's already in the Catalog. If the folder is in `ignoredPaths`, it's taken off that list.

### 6.4 Settings (not yet designed: build it in the board's visual language)
A drawer opened from the top-bar settings button:
- **Scan Roots:** a list with Add (folder picker) and Remove. Removing a root removes its discovered Projects that the owner hasn't edited (Status still the default, no Tags, no description edits, no "Keep active"); edited ones become `manual`. "Status still the default" means the owner never changed it (`statusEdited`), and Done or Abandoned always count as edited.
- **Default editor:** chosen from the detected editors.
- **Terminal profile:** "Windows Terminal default", or a profile name read from Windows Terminal's settings and fragments. **Git Bash** is offered whenever Git for Windows is installed, even if Terminal has no such profile; it then opens Git's `bash.exe --login -i` in a Terminal tab (owner decision on #23).
- **Open Catalog folder:** opens `%APPDATA%\<identifier>` in Explorer.

### 6.5 Remove
Removing a **manual** Project deletes it from the Catalog. Removing a **discovered** Project also adds its path to `ignoredPaths`, so the next scan doesn't bring it back. Adding the folder by hand later un-ignores it.

## 7. Quick actions ([#7](https://github.com/AndurilTheWise/project-dashboard/issues/7), [#10](https://github.com/AndurilTheWise/project-dashboard/issues/10))

All launching happens in Rust, keyed by Project id. On failure, a short error toast appears (e.g. "VS Code not found. Open with…?"). On success nothing is shown and the app stays open.

- **Editor detection:** look up the registry Uninstall `InstallLocation` / `DisplayIcon` and App Paths, use `vswhere` for Visual Studio, and use PATH shims only as a hint. Known editors: VS Code, Cursor, Antigravity, Visual Studio. (On the owner's PC: VS Code in `%LOCALAPPDATA%`, Cursor and Antigravity on `D:`.)
- **Open in editor:** spawn the GUI exe directly (`Code.exe`, `Cursor.exe`, `Antigravity.exe`, `devenv.exe`), never a `.cmd` shim, with `--new-window` where supported and the folder as a single argument. The default is **VS Code**.
- **Open in Explorer:** open the folder itself with `tauri_plugin_opener`'s `open_path`, called from Rust.
- **Open terminal here:** `%LOCALAPPDATA%\Microsoft\WindowsApps\wt.exe -w 0 nt -d <folder>` (a new tab in the existing window, or a new window), passing `-p <profile>` when a profile is set. If `wt.exe` is absent, fall back to `powershell.exe -NoExit` in a new console with `current_dir` set to the folder.
- **Paths** with spaces and non-ASCII characters (e.g. `bilişim sistemleri analizi ve tasarımı`) must work. Pass them as one `Command::arg`, never through `cmd.exe`.

## 8. Rust ↔ UI commands (sketch)

| Command | Purpose |
|---|---|
| `get_catalog()` | Catalog plus the last derived facts, for the instant first render |
| `rescan()` | Run §4–5; emits per-Project update events |
| `add_folder(path)` | §6.3 |
| `update_project(id, patch)` | Status, description, Tags, nudge dismissal |
| `remove_project(id)` | §6.5 |
| `locate_project(id, path)` / `check_folder(path)` | the Missing flow |
| `list_editors()`, `open_in_editor(id, editor?)`, `open_in_explorer(id)`, `open_terminal(id)` | §7 |
| `trust_folder(id)` | §5.5, after the UI's confirm |
| `get_settings()`, `update_settings(patch)`, `add_scan_root(path)`, `remove_scan_root(id)`, `open_catalog_folder()` | §6.4 |

Every command validates its input (known id, existing folder) and returns a typed error the UI can show.

## 9. Install and updates
- **Package:** Tauri's NSIS `.exe` installer, installed per user (no admin rights). It's unsigned, so Windows SmartScreen will warn on first install; acceptable for personal use.
- **Start with Windows:** no.
- **Updates:** no auto-updater. A new version is built locally and installed over the old one; the Catalog in `%APPDATA%` survives.

## 10. Not in v1
- Status suggestions beyond the 90-day rule (a "done" Tag, archived remotes).
- Filters beyond search and the Status columns (by Tag, by git health).
- Light mode, a per-Project preferred editor, Export/Import, a bulk path remap after moving PCs, and GitHub Desktop as a quick action.
- Anything in the map's Out of scope list: the GitHub website or APIs, reorganising folders, sync, background watching, a tray icon.

## 11. Open risks
- **Scan speed:** 3 levels deep across three roots plus non-git mtime walks could be slow on large folders. Mitigation: the skip list, the walk cap, rendering from the Catalog first, and parallel git.
- **Settings drawer is undesigned:** it's built from the existing tokens without a mock-up.
- **E2E tests:** Tauri E2E needs `tauri-driver` (WebDriver) on Windows. v1 relies on Rust tests plus UI tests with a mocked `invoke`; real-window E2E is deferred.
- **Editor detection** depends on registry entries that installers may change between versions.
- **Unsigned installer:** SmartScreen friction on every new version.
