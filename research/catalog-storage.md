# Catalog storage: SQLite or a JSON file?

Resolves issue #6. Researched 2026-12-01 against current primary docs and source code (see Sources).

## Question

The Catalog (Projects, paths, Project Status, Tags, descriptions, Scan Roots, settings) lives under `%APPDATA%`. Should it be stored in SQLite (`tauri-plugin-sql` or `rusqlite`) or in a single JSON file (`tauri-plugin-store` or `serde_json` written from Rust)? There will be a few hundred Projects. The criteria are simplicity, safe writes (no corruption on crash), schema changes over time, and how easily the owner can inspect and back up the data.

## Recommendation

**Use a single JSON file, `catalog.json`, owned by the Rust side. Read and write it with `serde` / `serde_json` and save it atomically: write a temp file, call `sync_all`, then `rename` it over the old file. Do not use `tauri-plugin-store`.**

Reasons:

1. **The data is small and shaped like a document.** A few hundred Projects come to roughly 100-300 KB of JSON. Loading the whole Catalog into memory at startup and rewriting the whole file on each change costs a few milliseconds. Every query the app needs (filter by Project Status or Tag, sort by Last Activity, text search) is a simple loop over that many items. SQLite's main strengths, indexed queries and partial updates, don't pay off at this size.
2. **The owner can read and back it up.** The Catalog is a single readable text file. The owner can open it in any editor, diff it, keep it in git, or copy it to a backup drive. An SQLite file needs a separate tool to inspect. In WAL mode it also has `-wal`/`-shm` companion files that a plain file copy can miss.
3. **Crash safety comes from one small, well-understood pattern.** Writing to `catalog.json.tmp`, calling `File::sync_all`, then calling `std::fs::rename` onto `catalog.json` means that after a crash the file is either the complete old version or the complete new one. On Windows 10 1607+, `rename` replaces the target file in the same way as POSIX `rename`. This is about 15 lines of Rust and can be covered by unit tests.
4. **Schema changes are handled with a version number.** A top-level `schemaVersion` field records the format. Additive changes, which will be most of them, need only `#[serde(default)]` on the new field, with no migration code. Renames and restructures get a small step function `vN -> vN+1` that runs on the parsed `serde_json::Value` before typed deserialization. This is the same idea as SQLite's `PRAGMA user_version` plus migration scripts, written in Rust instead of SQL.
5. **It is the simpler dependency choice.** `serde` and `serde_json` are already part of every Tauri app, so this adds no SQL engine or plugin and no extra capability permissions. The frontend calls typed Tauri commands such as `list_projects` and `set_project_status` and never reads or writes the file directly. The scanner, which runs in Rust, therefore shares a single in-memory `Catalog` (behind a `Mutex` in Tauri state) with the UI commands.

**Why not `tauri-plugin-store`:** its `save()` calls `fs::write(&self.path, bytes)` directly, with no temp file and no rename. A crash or power loss mid-write can leave a truncated store. It also offers no schema versioning, and it is designed as a flat key-value store written from JS. That is fine for UI preferences but wrong for the Catalog.

**When to revisit:** switch to SQLite (`rusqlite` with the `bundled` feature, owned in Rust, using `PRAGMA user_version` migrations) if the Catalog grows by orders of magnitude (tens of thousands of Projects) or starts storing large per-Project history, such as an activity log. Keep the Catalog behind a small `CatalogStore` trait (`load() -> Catalog`, `save(&Catalog)`) so a later switch is local to one module.

## Options compared

| Criterion | SQLite via `tauri-plugin-sql` | SQLite via `rusqlite` (Rust-owned) | JSON via `tauri-plugin-store` | JSON via `serde_json` + atomic write (recommended) |
|---|---|---|---|---|
| **Simplicity** | Medium. sqlx-based plugin, SQL strings in the frontend, and capability permissions (`sql:default` and `sql:allow-execute` for writes). The scanner lives in Rust, so writes would come from two places. | Medium. Needs a schema, SQL, row mapping, and a join table for Tags. Everything stays in Rust. | High. Simple get/set from JS. | High. One struct tree with `#[derive(Serialize, Deserialize)]`, load once, save the whole thing. |
| **Safe writes** | Excellent. SQLite's atomic commit uses a journal and survives crashes and power loss. | Excellent, for the same reason. | **Weak.** `save()` is a plain `fs::write` with no temp file and no rename, so a crash mid-write can corrupt the file. | Good. Temp file, `sync_all`, then `rename` gives an all-or-nothing replacement. Keeping one `catalog.json.bak` from the previous save adds cheap insurance. |
| **Schema changes** | Good. Built-in `Migration { version, description, sql, kind }`, run in a transaction on `load()`. | Good. `PRAGMA user_version` plus hand-written migrations, or a crate such as `rusqlite_migration`. | **None.** No data versioning; you would write it yourself. | Good. `schemaVersion` field, `#[serde(default)]` for additive changes, Rust step functions for the rest. |
| **Owner inspection and backup** | Poor to fair. Binary file that needs DB Browser for SQLite or similar. In WAL mode, copying the file alone can miss committed data. | Same as `tauri-plugin-sql`. | Good. Pretty-printed JSON. | **Best.** Pretty-printed, stable-ordered JSON. Copy-paste backup, readable diffs, works with git. |
| **Fit at a few hundred Projects** | Over-built. | Over-built but harmless. | Fits in size, not in safety. | Fits. |

## Data shape sketch

File: `%APPDATA%\<app identifier>\catalog.json`, resolved in Rust with `app.path().app_data_dir()`, which is `BaseDirectory::AppData`, the same base `tauri-plugin-store` uses. On Windows this is `%APPDATA%\<identifier>`.

```jsonc
{
  "schemaVersion": 1,
  "settings": {
    "theme": "system",
    "rescanOnStartup": true
  },
  "scanRoots": [
    { "id": "sr_01", "path": "C:\\Users\\owner\\code", "addedAt": "2026-12-01T10:00:00Z" }
  ],
  "projects": [
    {
      "id": "p_01",                        // stable id; the path can change on relocate
      "path": "C:\\Users\\owner\\code\\project-dashboard",
      "name": "project-dashboard",         // defaults to the folder name; owner may rename
      "origin": "discovered",              // "discovered" (via a Scan Root) | "manual"
      "scanRootId": "sr_01",               // null when origin = "manual"
      "isGitRepo": true,
      "status": "active",                  // Project Status: active | paused | done | abandoned
      "tags": ["tauri", "personal"],       // Tags: free-form, many per Project
      "description": "Catalog of my project folders.",
      "lastActivity": "2026-11-30T21:14:00Z", // Last Activity (how it is derived is a separate question)
      "missing": false,                    // Missing: folder not found at last check; Project is kept
      "missingSince": null,
      "addedAt": "2026-12-01T10:00:05Z"
    }
  ]
}
```

Rust side (sketch):

```rust
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Catalog {
    schema_version: u32,
    #[serde(default)] settings: Settings,
    #[serde(default)] scan_roots: Vec<ScanRoot>,
    #[serde(default)] projects: Vec<Project>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ProjectStatus { Active, Paused, Done, Abandoned }
```

Notes on the shape:

- **Tags are stored inline as strings on each Project.** There is no separate Tag table. The list of all Tags is derived by taking the union across Projects. That matches the glossary ("free-form label") and avoids orphan bookkeeping.
- **Each Project has a stable `id` separate from its `path`.** Without it, relocating a Missing Project would break references to it.
- **Write in a stable order (`projects` sorted by `id`) and pretty-print.** This keeps diffs and backups readable.
- **The file holds only owner-stated facts plus scan results.** The Catalog never changes the disk, per the glossary.

## Atomic save sketch

```rust
fn save(path: &Path, catalog: &Catalog) -> io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(catalog)?;
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;               // flush to disk before the swap
    }
    if path.exists() { fs::copy(path, path.with_extension("json.bak"))?; } // optional one-deep backup
    fs::rename(&tmp, path)           // replaces catalog.json in one step
}
```

On load, if `catalog.json` fails to parse, fall back to `catalog.json.bak` and tell the owner. Never silently start with an empty Catalog over an existing file.

## Sources

- Tauri v2 SQL plugin: https://v2.tauri.app/plugin/sql/ (sqlx-based; SQLite paths relative to `BaseDirectory::AppConfig`; `Migration` struct; "All migrations are executed within a transaction"; `sql:allow-execute` permission needed for writes)
- Tauri v2 Store plugin: https://v2.tauri.app/plugin/store/ (autoSave debounce of 100 ms by default; `save()`; no data versioning described)
- Store plugin source, `save()` and path resolution: https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/store/src/store.rs (`fs::write(&self.path, bytes)` with no temp file or rename; `resolve_store_path` uses `BaseDirectory::AppData`)
- SQLite atomic commit: https://www.sqlite.org/atomiccommit.html
- SQLite `PRAGMA user_version` and `journal_mode`: https://www.sqlite.org/pragma.html
- rusqlite: https://docs.rs/rusqlite/latest/rusqlite/
- serde_json: https://docs.rs/serde_json/latest/serde_json/
- serde field attributes (`default`, `rename_all`): https://serde.rs/field-attrs.html
- Rust `std::fs::rename` (replaces the target; Windows uses `MoveFileExW`, and on Windows 10 1607+ behaves like POSIX rename): https://doc.rust-lang.org/std/fs/fn.rename.html
- Rust `File::sync_all`: https://doc.rust-lang.org/std/fs/struct.File.html#method.sync_all

## Open questions surfaced

- **Where settings live.** Keep them in `catalog.json` for a single backup unit (recommended), or split UI preferences into a separate file?
- **Backup or export UX.** Is the readable file in `%APPDATA%` enough, or does the owner want an in-app "Export Catalog…" or a configurable Catalog location (for example, in a synced folder)?
- **How Last Activity is derived** (git log, file mtimes, or app usage). That decides how often the scanner writes, which this design handles either way.
