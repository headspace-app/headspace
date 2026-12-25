# 0001. Rust Workspace with Tauri and Svelte; libgit2 for Reading, the git CLI for Changes

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Headspace is a desktop Git client for macOS, Windows and Linux. It has to stay fast on large repositories (hundreds of thousands of commits, tens of thousands of changed files), start quickly, and stay small. It also has to behave exactly like git in the terminal: hooks, credential helpers, commit signing, `.gitattributes`, LFS filters and the user's own config must all apply. Reimplementing git's write paths would get these details wrong.

## Decision

Build Headspace as a Rust workspace in a thin Tauri 2 shell, with a Svelte 5 interface:

- **Core crates (`crates/`):**
  - `git`: reading with libgit2 (`git2`): history, refs, status, diffs, blame, summaries. Every change runs the user's `git` executable (`cli.rs`): commit, stage, checkout, merge, rebase, fetch, push, stash, and the rest. Patches for staging lines go through `git apply` on stdin, paths through `--literal-pathspecs`.
  - `graph`: the commit graph layout, computed once per history load in linear time and sent to the UI in pages.
  - `hosting`: GitHub, GitLab and Bitbucket REST clients (pull requests, reviews, comments, checks) over `reqwest`, with redirects kept to the same server.
  - `config`: settings (`settings.toml`), state and accounts, written atomically.
  - `secrets`: the system password store.
- **App shell (`src-tauri/`):** Tauri commands, one session per open repository (a libgit2 handle, the loaded history, a file watcher), the askpass bridge, menus and the signed updater. Slow work runs on blocking threads, never on the main thread.
- **UI (`ui/`):** Svelte 5 with runes. Long lists (commits, files) are virtual: only the rows in view are drawn.
- **Watching:** the working copy and git directory are watched with debounced events. Paths git ignores are skipped, and when the system can't watch that many folders, only the git directory is watched.

## Consequences

- **Benefits:** reads are fast and don't spawn processes; changes behave exactly as in the terminal, including hooks, signing and credential helpers; a small download and quick start; Rust logic is tested apart from the UI, with integration tests against real temporary repositories.
- **Trade-offs:** Headspace needs `git` installed. libgit2 reads what the git CLI wrote, so the UI reloads after each change (merged into one reload at a time). The UI relies on the platform webview (WebKit on macOS, WebView2 on Windows, WebKitGTK on Linux), so CSS and DOM features are checked against all three.
