# Project Dashboard

A Windows desktop app for developers whose project folders are scattered across their PC. It keeps a **Catalog** of every Project, shows each one's status and git health on one board, and opens any of them in your editor or terminal in one click.

![The Status board: four columns (Active, Paused, Done, Abandoned) of project cards with tags, git branch, uncommitted and unpushed badges, a 90-day "Pause?" nudge and a Missing card](docs/screenshots/board.png)

<details>
<summary>Project details drawer</summary>

![The drawer for one project: Status picker, editable description, tags, git health rows, folder path, and Open in VS Code / Explorer / terminal buttons](docs/screenshots/project-drawer.png)

</details>

_Screenshots use made-up demo projects._

## Features

- **Finds your projects.** It scans Desktop, Desktop\Coding and Documents\GitHub (or any Scan Roots you choose) up to 3 levels deep for git repos. You can also add any folder by hand, git or not.
- **Status board.** It has four columns: Active, Paused, Done and Abandoned. Projects are sorted by Last Activity, and each column scrolls on its own.
- **Git health on every card.** It shows the branch, uncommitted changes, unpushed commits, branches that were never pushed, detached HEAD, and merges or rebases in progress. Projects that need attention are highlighted.
- **Last Activity** for each Project:
  - For a repo, it's the later of the last commit and the newest changed file.
  - For a plain folder, it's the newest file. Build folders like `node_modules` are skipped, and the walk is capped.
- **90-day nudge.** An Active project you haven't touched in 90 days asks "Pause?".
- **Project drawer.** Change the Status, edit the description (it starts from the README), add Tags, and see the full git details.
- **Quick actions.** Open a Project in VS Code, Cursor, Antigravity or Visual Studio (all detected automatically), in Explorer, or in Windows Terminal with any profile, Git Bash included.
- **Search** by name, description or Tag. It ignores case and handles Turkish letters.
- **Missing folders.** When a folder moves, its card turns red. **Locate…** points it at the new place and keeps its Status, Tags and description.
- **Explains git problems** instead of failing silently: git not installed, a folder owned by another user ("Trust this folder"), and Windows' path-length limit.
- **Settings.** Choose Scan Roots, the default editor and the Terminal profile, and open the Catalog folder.
- **Read-only.** The app never changes your project folders. It only keeps its own Catalog file, with daily backups.

## Tech stack

- **App shell:** [Tauri 2](https://tauri.app) (Rust backend, system WebView2)
- **UI:** React 19, TypeScript, Vite, plain CSS with design tokens, bundled IBM Plex Sans and JetBrains Mono
- **Backend:** Rust (serde, chrono, thiserror, winreg, json5). It reads git through the `git` CLI.
- **Tests:** Vitest and Testing Library for the UI, `cargo test` for Rust
- **Packaging:** Tauri's NSIS installer, per user

## Getting started

### Prerequisites (Windows 10/11)

- [Node.js](https://nodejs.org) 22 or newer, with npm
- [Rust](https://rustup.rs) 1.88 or newer, stable, MSVC toolchain (`rustup default stable-msvc`)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload
- WebView2 Runtime (built into Windows 11)
- [Git for Windows](https://git-scm.com/downloads/win) to see git health. The app still runs without it.

### Install

```sh
git clone https://github.com/AndurilTheWise/project-dashboard.git
cd project-dashboard
npm install
```

### Environment variables

None. The app needs no API keys or `.env` file. Everything is local. Its data lives in `%APPDATA%\com.projectdashboard.app`.

### Run

```sh
npm run tauri dev
```

This starts Vite on port 1420 and opens the app window. UI changes hot-reload, and Rust changes trigger a rebuild. The first run compiles the Rust side, which takes a few minutes.

### Test

```sh
npm test            # UI and config tests (Vitest)
npm run test:rust   # Rust tests
npm run typecheck   # TypeScript
```

### Build the installer

```sh
npm run package
```

This produces `src-tauri/target/release/bundle/nsis/Project Dashboard_<version>_x64-setup.exe` (about 2–3 MB). The first run downloads Tauri's NSIS tools.

For a quick debug `.exe` with no installer, run `npm run tauri build -- --debug --no-bundle` (output in `src-tauri/target/debug`).

## Usage

1. **Install:** run the `-setup.exe`. It installs for your user only, with no admin prompt, and adds a Start menu entry and a desktop shortcut.
   - The installer isn't code-signed, so Windows SmartScreen may say "Windows protected your PC". Click **More info**, then **Run anyway**.
2. **First launch:** the app scans the default Scan Roots and fills the board. Repos you haven't touched in 90 days start as Paused.
3. **Day to day:**
   - Hover over a card for quick actions (editor, Explorer, terminal).
   - Click a card to open its drawer, where you set the Status, Tags and description.
   - Use **Refresh** to rescan.
4. **More projects:**
   - **+ Add folder** adds any folder, even one that isn't a git repo.
   - Settings (the slider icon) adds whole Scan Roots.
5. **Update:** there's no auto-updater. Build a new installer and run it over the installed app (close the app first). Your Catalog is kept.
6. **Uninstall:** Windows Settings → Apps → Project Dashboard. The Catalog folder stays. Delete `%APPDATA%\com.projectdashboard.app` yourself for a clean slate.

## Project structure

```text
src/                    React UI, organised by feature
  board/                Status board, cards, columns, Last Activity text
  drawer/               Project details drawer and the shared drawer frame
  settings/             Settings drawer (Scan Roots, editor, terminal)
  actions/              Quick actions (editor, Explorer, terminal)
  missing/  git/  nudge/  search/  addFolder/
                        One folder per feature, with its own test
  api/                  Typed wrappers around the Rust commands
  styles/               Design tokens and global styles
src-tauri/src/          Rust backend
  catalog/              Catalog model, JSON store with backups, pure edits
  scan/                 Discovery, reconciling with the Catalog, health, Last Activity
  git/                  git CLI reader and porcelain parser
  launch/               Editor detection, Terminal profiles, launching
  service.rs            Holds the Catalog and serialises scans and edits
  commands.rs           Thin Tauri commands the UI calls
docs/spec.md            Full product spec (behaviour, edge cases, screens)
GLOSSARY.md             Shared vocabulary: Project, Catalog, Scan Root, …
app-icon.png            Source for the app icons (`npx tauri icon app-icon.png`)
```

## Architecture and design decisions

- **Tauri instead of Electron.** It uses the WebView2 that comes with Windows, so the installer is about 2 MB instead of over 100 MB. The Rust side gives fast, parallel folder scanning and git reads: about 0.8 s for 13 repos.
- **The app only reads.** It never writes into a Project folder. Everything you say about a Project lives in the Catalog (`catalog.json`), and git health and Last Activity are worked out on every scan. A broken scan can't damage your work, and the Catalog keeps a daily backup.
- **A JSON file, not a database.** One person, about a hundred Projects. A versioned (`schemaVersion`), human-readable file with backups is simpler to inspect and recover than SQLite.
- **The `git` CLI, not a git library.** It sees repos exactly the way your own git does, including your config, `safe.directory` and long-path settings. The Rust code shows git's own errors instead of guessing. Reads run 8 at a time, with a timeout.
- **The webview gets no shell permissions.** The UI only sends a Project id. Rust looks up the path in the Catalog and launches the editor or terminal directly, never through `cmd.exe`. Folder names with spaces, `;` or Turkish letters are safe that way, and the page can't run arbitrary commands.
- **Pure core, thin edges.** Scanning, reconciling and every edit are pure functions (Catalog in, Catalog out) with unit tests. `service.rs` adds locking and saving, and `commands.rs` adds Tauri. UI tests drive the whole `App` against an in-memory fake backend.
- **The spec comes first.** Behaviour was settled in [`docs/spec.md`](docs/spec.md) and a shared [glossary](GLOSSARY.md) before any code. Each feature was built test-first as its own GitHub issue and PR.

## Known limitations

- **Windows only.** Editor detection, Windows Terminal and the installer are Windows-specific.
- **Unsigned installer.** Expect the SmartScreen warning described under Usage.
- **No auto-update.** Updating means building a new installer and running it over the old one.
- **Unpushed counts are as of your last `git fetch`.** The app never fetches or touches the network.
- **Nested repos and submodules** aren't shown as separate Projects.
- **"Edited" history starts with v0.1.0.** Removing a Scan Root keeps Projects you edited. A Status you changed to Paused before Settings existed isn't recorded as an edit, but Done, Abandoned, Tags and descriptions always are.

Ideas that are out of scope for v1 are listed in [`docs/spec.md`](docs/spec.md) (§10).

## Contributing

This is a personal project, but issues and pull requests are welcome. Please:

1. Open an issue first for anything larger than a small fix.
2. Write or update tests with the change.
3. Make sure `npm test`, `npm run test:rust`, `npm run typecheck`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` (both in `src-tauri/`) pass.
4. Use [Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`, `docs:`, …).

## License

[MIT](LICENSE) © 2026 Umut Erdem

## Contact

GitHub: [@AndurilTheWise](https://github.com/AndurilTheWise)
