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

## Build

```sh
npm run tauri build                      # release build + installers in src-tauri/target/release/bundle
npm run tauri build -- --debug --no-bundle  # quick debug .exe only, in src-tauri/target/debug
```

Packaging details (per-user NSIS installer) are tracked in the "Package as a Windows installer" ticket.

## Layout

```text
src/                 React UI
  board/             Status board (columns, later cards)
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
