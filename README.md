<p align="center">
  <img src="./src-tauri/icons/128x128@2x.png" alt="Headspace app icon" width="96" height="96" />
</p>

<h1 align="center">Headspace</h1>
<h3 align="center">A fast, friendly Git client for the desktop.<br />See your history, shape your commits, and work with your team's pull requests.</h3>

<p align="center">
  <a href="#download">Install</a> ·
  <a href="#highlights">Highlights</a> ·
  <a href="#how-to-contribute">Contribute</a> ·
  <a href="#documentation">Docs</a>
</p>

<p align="center">
  <a href="https://github.com/headspace-app/headspace/releases"><img src="https://img.shields.io/github/v/release/headspace-app/headspace?style=flat-square&color=2563eb" alt="Latest release" /></a>
  <a href="https://github.com/headspace-app/headspace/releases"><img src="https://img.shields.io/github/downloads/headspace-app/headspace/total?style=flat-square&color=2563eb" alt="Total downloads" /></a>
  <a href="https://github.com/headspace-app/headspace/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/headspace-app/headspace/ci.yml?branch=main&style=flat-square&label=CI" alt="CI status" /></a>
  <a href="https://github.com/headspace-app/headspace/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/headspace-app/headspace/release.yml?style=flat-square&label=release%20build" alt="Release build status" /></a>
  <a href="https://github.com/headspace-app/headspace/stargazers"><img src="https://img.shields.io/github/stars/headspace-app/headspace?style=flat-square&color=2563eb" alt="GitHub stars" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--only-2563eb?style=flat-square" alt="License: GPL-3.0-only" /></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-2563eb?style=flat-square" alt="Platform: macOS, Windows and Linux" />
  <img src="https://img.shields.io/badge/Rust-2024-2563eb?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024 edition" />
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./docs/screenshots/history-dark.png" />
    <img src="./docs/screenshots/history.png" alt="Headspace showing a repository's history: the commit list, and the selected commit's details and diff" width="960" />
  </picture>
</p>

## About

Headspace is a free, open-source Git client for macOS, Windows and Linux, built with Rust, Tauri and Svelte.

Repository work runs in Rust. Headspace reads with libgit2 and makes changes with your own `git`, so hooks, credential helpers and commit signing behave exactly as in the terminal. The commit graph is computed in Rust and loaded in pages, so histories of 100,000 commits stay smooth. Settings and repository lists are stored locally in plain files. Account tokens never go in them: they're kept in the macOS Keychain, Windows Credential Manager or the Linux Secret Service.

## Highlights

- **Read your history:** A commit list with a colored graph, branch and tag labels, and search as you type. Commit details with diffs (inline or side by side, changed words highlighted, image diffs). Blame, File History and a Contributors view.
- **Commit with care:** Stage files, hunks or single lines, or drag files between Unstaged and Staged. Write the message with a subject counter and your recent messages a click away. Amend, stash, and discard with confirmation.
- **Rewrite with confidence:** Interactive rebase by dragging (pick, reword, edit, squash, fixup, drop). Cherry-pick or revert several commits at once, and reset. Resolve conflicts in the built-in resolver, line by line, including images and other binary files.
- **Manage branches:** Branches in a sidebar with pins, hiding and ahead/behind counts. Drag a branch onto another to merge, rebase, fast-forward or push. Tags, remotes, worktrees and submodules, plus built-in Git flow (features, bugfixes, releases, hotfixes, support branches).
- **Work with pull requests:** Sign in to GitHub (also Enterprise), GitLab or Bitbucket. List, review, comment on, merge and check out pull requests, and create new ones, also across forks and as drafts.
- **Handle big files:** Git LFS patterns, downloads and file locking, with LFS files described in diffs.
- **Organize repositories:** A Repository Manager with folders, status badges and drag and drop, workspaces for sets of open tabs, and Quick Launch (`⌘P` on macOS, `Ctrl+P` elsewhere) for commands, branches, files and commits.
- **Make it yours:** Light, dark or system theme, text size, diff options, your terminal app, and any keyboard shortcut. Export and import shortcuts.
- **Stay up to date:** Headspace checks for new versions once a day and installs them on restart.

## Screenshots

| | |
| :---: | :---: |
| <img src="./docs/screenshots/changes.png" alt="Changes: unstaged and staged files, a commit message, and the diff of a staged file" /><br />Stage files, hunks or lines, and commit | <img src="./docs/screenshots/conflicts.png" alt="Conflict resolver: both sides of each conflict, with the result below" /><br />Resolve conflicts line by line |
| <img src="./docs/screenshots/interactive-rebase.png" alt="Interactive rebase: a list of commits to pick, reword or squash" /><br />Reorder, reword and squash commits | <img src="./docs/screenshots/quick-launch.png" alt="Quick Launch, in dark mode: matching branches, files and commits" /><br />Find anything with Quick Launch |
| <img src="./docs/screenshots/pull-requests.png" alt="Pull Requests, with example entries: the list, and the selected one's description and checks" /><br />Review and merge pull requests | <img src="./docs/screenshots/file-history.png" alt="File History: every commit that changed a file, with the selected commit's diff" /><br />Follow a file through its history |

## Supported platforms

| Platform                     | Release format                  |
| ---------------------------- | ------------------------------- |
| macOS 10.15+ (Intel)         | `.dmg`                          |
| macOS 11+ (Apple silicon)    | `.dmg`                          |
| Windows 10/11 (64-bit)       | `-setup.exe`, `.msi`            |
| Linux (64-bit)               | `.deb`, `.rpm`, `.AppImage`     |

Headspace needs `git` installed: Git for Windows on Windows, and the Xcode command-line tools or another git on macOS.

## Download

Get Headspace from [GitHub Releases](https://github.com/headspace-app/headspace/releases).

### macOS

Download `Headspace_<version>_aarch64.dmg` (Apple silicon) or `Headspace_<version>_x64.dmg` (Intel), open it, and drag **Headspace** to **Applications**.

Headspace isn't signed with an Apple Developer ID yet, so macOS blocks it the first time you open it. Allow it once:

- **macOS 15 (Sequoia) or later:** Open Headspace, then go to **System Settings → Privacy & Security** and click **Open Anyway** next to *"Headspace" was blocked*.
- **macOS 14 or earlier:** Right-click Headspace in Applications, choose **Open**, then **Open** again.
- **Any version, from Terminal:** `xattr -dr com.apple.quarantine /Applications/Headspace.app`

After that Headspace opens normally, and new versions install by themselves.

### Windows

Download `Headspace_<version>_x64-setup.exe` and run it. It installs for your user account, so it doesn't need administrator rights. The `.msi` package is for managed installs. Headspace needs the Microsoft Edge WebView2 runtime: Windows 11 has it, and on Windows 10 the installer downloads it if it's missing.

Headspace isn't code-signed yet, so Microsoft Defender SmartScreen may warn that it doesn't recognize the app. Click **More info**, then **Run anyway**. New versions install by themselves.

### Linux

Install `Headspace_<version>_amd64.deb` (Debian, Ubuntu) or `Headspace-<version>-1.x86_64.rpm` (Fedora, RHEL, openSUSE) with your package manager. Or make `Headspace_<version>_amd64.AppImage` executable (`chmod +x`) and run it. Each of them updates itself.

On Wayland with NVIDIA's driver, or from the AppImage, Headspace turns off WebKitGTK's DMA-BUF renderer, which can leave the window blank there. If the window is still blank or flickers, try starting it with `WEBKIT_DISABLE_COMPOSITING_MODE=1`, or under X11 with `GDK_BACKEND=x11`.

To check a download, compare it with the `SHA256SUMS` file on the release.

## Build from source

### Prerequisites

- macOS with the Xcode command-line tools (`xcode-select --install`); Windows 10/11 with the [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) ("Desktop development with C++") and WebView2; or Linux with the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) (for example `libwebkit2gtk-4.1-dev`)
- git
- [Rust](https://rustup.rs) 1.85 or later
- Node.js 20 or later with Corepack (`corepack enable`), which provides the pnpm version pinned in `package.json`

### Run

```sh
git clone https://github.com/headspace-app/headspace.git
cd headspace
pnpm install --frozen-lockfile
pnpm dev
```

`pnpm dev` starts the app with hot reload. To create a release build, run `pnpm build`. The installers for your platform are written to `target/release/bundle/`: the `.app` and `.dmg` on macOS, the `-setup.exe` and `.msi` on Windows, and the `.deb`, `.rpm` and `.AppImage` on Linux.

### Test

```sh
cargo test --workspace                                  # Rust unit and integration tests
cargo clippy --workspace --all-targets -- -D warnings   # Rust lints
pnpm check                                              # TypeScript and Svelte checks
pnpm test                                               # front-end unit tests
```

The Git tests create temporary repositories with your installed `git`. The hosting tests run against an in-process mock server, so none of them need network access or accounts.

## Documentation

| Document | Description |
| --- | --- |
| [User Guide](./docs/guide.md) | Repositories, history, committing, branches, rebasing, conflicts, pull requests, LFS and Git flow, workspaces, preferences and shortcuts |
| [Install Guide](./docs/install.md) | macOS, Windows and Linux installation, opening an unsigned app, checksums, updates and uninstalling |
| [Report a Bug](./docs/report-a-bug.md) | What to include, debug logs (`HEADSPACE_LOG=debug`), removing private details, and common fixes |
| [Releases & Changelog](./CHANGELOG.md) | Version history and release notes ([releasing guide](./RELEASING.md)) |
| [Security Policy](./SECURITY.md) | How to report a vulnerability privately and how Headspace protects your data |
| [Contributing](./CONTRIBUTING.md) | Development setup, project layout, checks and pull request guidelines |
| [Code of Conduct](./CODE_OF_CONDUCT.md) | Community standards and reporting |
| [ADRs](./docs/adr/README.md) | Architecture decision records |

## How to contribute

Bug reports, ideas, documentation and code contributions are welcome. Search [existing issues](https://github.com/headspace-app/headspace/issues) before opening a new one, read [Report a Bug](./docs/report-a-bug.md) for logs and tips on removing private details, and see [CONTRIBUTING.md](./CONTRIBUTING.md) for setup, project layout, checks and pull request guidance.

## License

Headspace is licensed under the [GNU General Public License v3.0](./LICENSE) (`GPL-3.0-only`).
