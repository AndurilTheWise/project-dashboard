# How should the Rust backend read git info?

Ticket: [#5](https://github.com/AndurilTheWise/project-dashboard/issues/5) (parent map #1, blocks #8)

Researched 2026-12-01.

## Question

For each Project that is a git repository, the backend needs five facts:

1. Is it a repo?
2. Current branch (or detached HEAD)
3. Uncommitted changes (yes/no, maybe counts)
4. Unpushed commits (ahead of upstream)
5. Latest commit time

Options: shell out to the `git` CLI, use `git2` (libgit2 bindings), or use `gix` (gitoxide, pure Rust).
Criteria: correctness for the five facts, speed across about 20 repos, Windows quirks (long paths, CRLF, safe.directory), build complexity under Tauri, and binary size.

## Recommendation

**Shell out to the `git` CLI.** Use one `git --no-optional-locks status --porcelain=v2 --branch` call and one `git log -1 --format=%cI` call per Project. Run them with `std::process::Command` and the `CREATE_NO_WINDOW` flag, across a small thread pool. Put this behind a narrow Rust trait (something like `GitInfo::read(path) -> RepoFacts`), so the app can switch to `gix` later if process spawning becomes a problem.

Why:

- **Correctness:** The CLI is the reference implementation. It reads the owner's real config (system `core.autocrlf=true`, fsmonitor, untracked cache, worktrees, includes), so the dashboard says exactly what `git status` says in a terminal. Porcelain v2 is documented as stable across Git versions and independent of user config, and its `--branch` headers return facts 2 and 4 in the same call that returns fact 3.
- **Speed is enough:** On this machine each call takes about 60–67 ms, mostly process spawn time (see Local checks). For 20 repos × 2 calls that is about 2.6 s sequential, and well under 1 s with 4–8 parallel workers. A dashboard refresh can afford that.
- **Windows quirks are already solved:** Git for Windows handles long paths (opt-in via `core.longpaths`), CRLF (`core.autocrlf=true` system-wide here), and safe.directory the way the owner already expects. libgit2 is limited to MAX_PATH for repository and `.git` paths, and gix does not implement `safe.directory` yet.
- **Build and size cost nothing:** No C dependency, no new crates, and no binary growth. The trade is a runtime dependency on `git` being installed. It is (2.46.0), and the owner is a developer whose projects are git repos.

Choose **gix** instead if the app ever has to run on machines without git, or has to refresh hundreds of repos often. It is the better library option (pure Rust, parallel status). Avoid **git2** for this app: it adds a C build, has the MAX_PATH limit on `.git` paths, and gives no correctness advantage over the CLI.

## Options compared

| Criterion | `git` CLI | `git2` 0.21.0 (libgit2) | `gix` 0.91.0 (gitoxide) |
|---|---|---|---|
| **1. Is repo** | `status` fails outside a repo, or check for `.git` first | `Repository::open` / `discover` | `gix::open` / `discover` |
| **2. Branch** | `# branch.head <name>` or `(detached)` | `repo.head()` → shorthand | `repo.head_name()` → `None` if detached |
| **3. Uncommitted** | Any non-`#` line in porcelain v2 (includes untracked `?` lines) | `repo.statuses(opts)`, include untracked via `StatusOptions` | `repo.status()` platform (feature `status`). `is_dirty()` **ignores untracked files** |
| **4. Ahead of upstream** | `# branch.ab +N -M`. The line is absent when there is no upstream | Resolve upstream with `branch_upstream_name`, then `graph_ahead_behind(local, upstream)` | Resolve upstream with `branch_remote_tracking_ref_name`, then count with a rev-walk. `gix-revision` lists ahead/behind as done, but the `gix` crate has no one-call helper |
| **5. Latest commit time** | `git log -1 --format=%cI` (second process) | `find_commit(head).time()` | `head_commit()?.time()` |
| **Correctness** | Reference behaviour by definition | Mature, but a separate reimplementation. Behaviour can differ from the installed git on newer repo features | Status works for worktree vs index and index vs HEAD. Some gaps remain (for example `branch.<name>.merge` handling in returned remote is unchecked in crate-status) |
| **Speed (~20 repos)** | ~65 ms/call measured here (spawn dominated). ~2.6 s sequential, <1 s parallel | In-process, no spawn cost. Typically faster per repo | In-process. Runs the index check and dir walk in parallel, which docs call "much faster" than git |
| **Long paths** | Git for Windows supports it via `core.longpaths=true` (**not set** on this machine, so set it if any Project has >260-char paths) | Works only for working-tree files. Repo and `.git` paths are still limited to 260 chars | Rust std uses long-path-aware APIs (not verified for gix specifically) |
| **CRLF** | Native `core.autocrlf` / `.gitattributes` handling | Supported | Supported (attributes/filters implemented) |
| **safe.directory** | Native. Refuses "dubious ownership" repos unless listed. Same as the owner's terminal | Owner validation since libgit2 1.4.3, on by default (`set_verify_owner_validation`) | Not implemented ("a way to handle `safe.directory`" is unchecked). gitoxide opens the repo but ignores untrusted config instead |
| **Build under Tauri** | Nothing new. Must set `CREATE_NO_WINDOW` (0x08000000) or a console window flashes on every call | Compiles vendored libgit2 C code via `cc`. Tauri already requires MSVC Build Tools, so it works, but builds are slower and it is one more native dependency. Use `default-features = false` to drop OpenSSL/SSH | Pure Rust, but a large dependency tree. Pick features carefully (`status`, no network) |
| **Binary size** | +0 | Adds libgit2 (estimated ~1–2 MB, **not measured**) | Adds gix with `status` (estimated several MB, **not measured**) |
| **Runtime dependency** | `git` on PATH | None | None |

## CLI implementation notes

- **Command:** `git --no-optional-locks status --porcelain=v2 --branch`. The git-status docs say that by default `status` refreshes the index and writes it out, and that the lock taken for that write "may conflict with other simultaneous processes". Background scripts should use `--no-optional-locks`. This matters because the Catalog must never change the disk, and the owner may be running git in the same repo at the same moment.
- **Parsing:** Read only `# branch.oid`, `# branch.head`, `# branch.upstream`, `# branch.ab`. Any other line means there are changes. The docs say parsers should ignore headers they don't recognise.
- **Edge cases:** `# branch.oid (initial)` means a repo with no commits, so `git log` fails and fact 5 is empty. A missing `branch.ab` means there is no upstream (or the upstream commit is missing locally). Set `LC_ALL=C` only if error text needs to be parsed. Porcelain output itself is not localised.
- **Errors:** If `git` is not found, show git facts as unavailable rather than failing the scan. Surface "dubious ownership" errors as their own state, not as "not a repo".
- **Freshness:** Ahead/behind is computed against the *last fetched* remote-tracking ref. The app should not run `git fetch`, because that writes to `.git`.

## Local checks (this machine, 2026-12-01)

- `git --version` → `git version 2.46.0.windows.1`
- `git config --show-origin --get-all core.autocrlf` → `file:C:/Program Files/Git/etc/gitconfig true`
- `core.longpaths` is not set in any scope, and there are no `safe.directory` entries.
- `git --no-optional-locks status --porcelain=v2 --branch` in this repo printed `# branch.oid …` and `# branch.head …`. There was no `branch.ab` line because the branch had no upstream at that point, which confirms the "no upstream" case.
- Timing (PowerShell `Measure-Command`, 10 runs, tiny repo): status 673 ms total (~67 ms each), `git log -1` 604 ms total (~60 ms each).
- **Rust/cargo is not installed** (`cargo: command not found`), so the binary sizes and in-process speeds of git2 and gix could not be measured. The figures in the table are estimates.

## Sources

- git-status docs, porcelain v2 and background refresh/`--no-optional-locks`: https://git-scm.com/docs/git-status
- git-config `safe.directory` (v2.46.0): https://git-scm.com/docs/git-config/2.46.0
- Git for Windows long paths: https://gitforwindows.org/git-cannot-create-a-file-or-directory-with-a-long-path.html
- git2 on crates.io (0.21.0, features incl. `vendored-libgit2`, `https`, `ssh`): https://crates.io/crates/git2
- git2 `Repository` API (`statuses`, `graph_ahead_behind`, `branch_upstream_name`, `head`): https://docs.rs/git2/latest/git2/struct.Repository.html
- git2 `set_verify_owner_validation`: https://docs.rs/git2/latest/git2/opts/fn.set_verify_owner_validation.html
- libgit2 Windows long paths design note: https://github.com/libgit2/libgit2/blob/main/docs/win32-longpaths.md
- libgit2 v1.4.3 (ownership validation for CVE-2022-24765): https://github.com/libgit2/libgit2/releases/v1.4.3
- gix on crates.io (0.91.0, `status` feature): https://crates.io/crates/gix
- gix `Repository` API (`status`, `is_dirty`, `head_name`, `branch_remote_tracking_ref_name`, `rev_walk`): https://docs.rs/gix/latest/gix/struct.Repository.html
- gitoxide feature status (status, ahead/behind, `safe.directory` unchecked): https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md
- Rust `CommandExt::creation_flags` (Windows): https://doc.rust-lang.org/std/os/windows/process/trait.CommandExt.html
- Console window flash when spawning console programs from GUI apps: https://users.rust-lang.org/t/command-without-windows/74567
- Tauri v2 Windows prerequisites (MSVC Build Tools, rustup MSVC host): https://v2.tauri.app/start/prerequisites/
