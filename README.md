# Project Dashboard

A personal Windows desktop app that keeps a **Catalog** of project folders scattered across the PC, so any Project can be found, understood, and resumed. Built with Tauri 2 (Rust) and React + TypeScript.

- What it does and why: [`docs/spec.md`](docs/spec.md)
- Vocabulary (Project, Catalog, Project Status, …): [`GLOSSARY.md`](GLOSSARY.md)
- Work in progress: GitHub issue #12 (Build v1) and its sub-issues

## Prerequisites (Windows)

- Node.js 22+ and npm
- Rust stable, MSVC toolchain (`rustup default stable-msvc`)
- Visual Studio Build Tools with the **Desktop development with C++** workload
- WebView2 (already part of Windows 11)

## Run

```sh
npm install
npm run tauri dev
```

This starts the Vite dev server on port 1420 and opens the app window, with hot reload for the UI. Rust changes trigger a rebuild.

## Test

```sh
npm test            # UI tests (Vitest + Testing Library, jsdom)
npm run test:rust   # Rust tests (cargo test)
npm run typecheck   # TypeScript
```

## Build the installer

```sh
npm run package
```

This makes a release build and the installer:
`src-tauri/target/release/bundle/nsis/Project Dashboard_<version>_x64-setup.exe` (about 2–3 MB).
The first run downloads Tauri's NSIS tools. A release build takes a few minutes.

For a quick debug `.exe` with no installer: `npm run tauri build -- --debug --no-bundle` (in `src-tauri/target/debug`).

## Install, update, uninstall

- **Install:** run the `-setup.exe`. It installs **for your user only**: no admin prompt, into `%LOCALAPPDATA%\Project Dashboard`, with a Start menu entry and a desktop shortcut. It doesn't start with Windows.
- **SmartScreen warning:** the installer isn't code-signed, so on first run Windows may say "Windows protected your PC". Click **More info** → **Run anyway**. That's expected for a personal build.
- **Update:** there is no auto-updater. Build a new installer (bump `version` in `src-tauri/tauri.conf.json` and `package.json` if you like) and run it over the installed app. Close the app first.
- **Your data:** the Catalog lives in `%APPDATA%\com.projectdashboard.app` (`catalog.json` plus daily backups). Reinstalling or uninstalling never touches it. Settings → **Open Catalog folder** opens it. Don't change `identifier` in `tauri.conf.json`: the folder is named after it.
- **Uninstall:** Windows Settings → Apps → Installed apps → Project Dashboard → Uninstall. The Catalog folder stays. Delete it by hand if you want a clean slate.
- **Icon:** the source is `app-icon.png` (1024×1024). After changing it, run `npx tauri icon app-icon.png` and delete the generated `android/` and `ios/` folders.

## Layout

```text
src/                 React UI
  board/             Status board (columns, cards)
  components/        Shared UI (top bar, …)
  styles/            Design tokens and global styles
src-tauri/           Rust backend
  src/               Commands and domain code (Catalog, scanning, git)
  capabilities/      Webview permissions: core only, no shell/opener
docs/                Spec and agent docs
```

## Design rules worth knowing

- **The app only reads.** It never writes into Project folders (spec §1).
- **The webview gets no shell or opener permissions.** All launching goes through Rust commands that take a Project id.
- **Fonts are bundled** (`@fontsource`), so nothing is fetched from the network.
