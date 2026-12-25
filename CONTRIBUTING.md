# Contributing to Headspace

Thanks for helping improve Headspace. Bug reports, feature ideas, documentation fixes, and code
changes are all useful.

## Report a problem or suggest a change

Search [existing issues](https://github.com/headspace-app/headspace/issues) before opening a new
one. For a bug, include your OS version, Headspace version, steps to reproduce, what you expected,
and what happened. For a larger change, open an issue first so the approach can be discussed.

## Set up for development

Install the platform's build tools (macOS: the Xcode command-line tools; Windows: the Visual
Studio C++ build tools and WebView2, which Windows 11 has; Linux: see the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), e.g. `libwebkit2gtk-4.1-dev`),
git, [Rust](https://rustup.rs) 1.85 or later, and Node.js 20 or
later with Corepack enabled (`corepack enable`), which provides the pnpm version pinned in
`package.json`. Then run `pnpm install --frozen-lockfile` and `pnpm dev`.

Useful environment variables:

- `HEADSPACE_CONFIG_DIR=…` uses another folder for settings (keeps yours safe).
- `HEADSPACE_LOG=debug` logs more (`tracing` env-filter syntax).

## Checks

Run these before opening a pull request (CI runs the same):

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm check
pnpm test
```

## Project layout

- `src-tauri/`: the app (Tauri commands, menu, window).
- `crates/`: Rust libraries the app uses:
  - `config`: paths, settings and remembered state.
  - `git`: reading repositories with libgit2 and running `git` for changes.
  - `graph`: the commit graph layout.
  - `hosting`: GitHub, GitLab and Bitbucket clients (pull requests, reviews, checks).
  - `secrets`: the system password store for account tokens.
- `scripts/make-big-repo.py <dir>` builds a 100,000-commit repository for performance checks;
  time it with `cargo run --release -p headspace-git --example bench_history -- <dir>`.
- `ui/`: the Svelte interface (`ui/src/lib/` holds stores, components and tests).
- `scripts/`: release helpers (`set-version.mjs`, `release-notes.mjs`, `latest-json.mjs`,
  `release-files.mjs`); see [RELEASING.md](RELEASING.md).
- `docs/`: the [User Guide](docs/guide.md), [Install Guide](docs/install.md),
  [Report a Bug](docs/report-a-bug.md) and [architecture decisions](docs/adr/README.md).

## Pull requests

Keep a pull request to one change, describe what it does and why, and fill in the checklist in
the template. Add a line under **Unreleased** in [CHANGELOG.md](CHANGELOG.md) for anything users
will notice, and update the docs when behavior changes. Please follow the
[Code of Conduct](CODE_OF_CONDUCT.md). Report security problems privately, as described in
[SECURITY.md](SECURITY.md).

## License

By contributing you agree that your contributions are licensed under [GPL-3.0-only](LICENSE).
