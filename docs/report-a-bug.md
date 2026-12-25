# Reporting a Bug & Troubleshooting

Thank you for helping make Headspace better!

> **Security issue?** Do **not** open a public issue. Follow [SECURITY.md](../SECURITY.md) to report it privately.

## Before opening an issue

1. Make sure you're on the [latest release](https://github.com/headspace-app/headspace/releases/latest) (**Check for Updates…** in the app menu).
2. Search [existing issues](https://github.com/headspace-app/headspace/issues) to see whether it has already been reported.
3. Look at [common problems](#common-problems) below.

## What to include

When opening a [bug report](https://github.com/headspace-app/headspace/issues/new/choose), please include:

- **Headspace version** (in **Preferences → General**)
- **Operating system and version** (for example macOS 15.2, Windows 11 24H2, Ubuntu 24.04), and on macOS whether it's Apple silicon or Intel
- **git version** (`git --version`)
- **Hosting service**, if it's about accounts or pull requests (GitHub, GitHub Enterprise, GitLab, self-managed GitLab, Bitbucket)
- **Steps to reproduce**, what you expected, and what happened
- **Screenshots or error messages**, if they help

If it only happens in one repository, say what's special about it (very large, submodules, Git LFS, worktrees, unusual file names) if you can.

## Capturing debug logs

Headspace logs with the `HEADSPACE_LOG` environment variable (default `info`). Start it from a terminal with `HEADSPACE_LOG=debug` while you reproduce the problem, then copy what it prints:

- **macOS:**
  ```sh
  HEADSPACE_LOG=debug /Applications/Headspace.app/Contents/MacOS/headspace
  ```
- **Windows (PowerShell):**
  ```powershell
  $env:HEADSPACE_LOG = "debug"; & "$env:LOCALAPPDATA\Headspace\headspace.exe"
  ```
- **Linux:**
  ```sh
  HEADSPACE_LOG=debug headspace                       # .deb or .rpm
  HEADSPACE_LOG=debug ./Headspace_<version>_amd64.AppImage
  ```

`HEADSPACE_LOG` takes `tracing` filters too, for example `HEADSPACE_LOG=info,headspace=debug`.

## Remove private details first

Logs, screenshots and error messages can show more than you mean to share. Before posting, remove or replace:

- access tokens and passwords (Headspace never logs tokens, but a remote URL can contain one, like `https://user:token@host/...`)
- private repository names, server names and internal URLs
- your name, email and folder paths, if you'd rather not share them
- file names or code from private projects

## Common problems

### "git not found" or git commands fail

Headspace runs your installed `git`. Install it (Git for Windows on Windows, `xcode-select --install` on macOS), or set **Git executable** in **Preferences → Git** if it isn't on your `PATH`. Apps started from the macOS Dock don't see your shell's `PATH`, so a git installed only for your shell may need its full path there.

### Asked for a password on every fetch or push

Sign in to the server in **Preferences → Accounts**: Headspace then answers git's HTTPS password questions with that account's token. For ssh remotes, git uses your ssh agent and keys as in the terminal. If a token was revoked or expired, Headspace says so; sign in again.

### Pull requests don't show

Check that the remote points to GitHub, GitLab or Bitbucket, and that you're signed in to that server. A token needs access to the repository (for GitHub, the `repo` scope; for GitLab, `api`). For a self-hosted server under a path, include the path when signing in (`example.com/gitlab`).

### The window is blank on Linux

On Wayland with NVIDIA's driver, start Headspace with `WEBKIT_DISABLE_COMPOSITING_MODE=1`, or under X11 with `GDK_BACKEND=x11`. See the [Install Guide](./install.md#linux).

### macOS or Windows won't open the app

The installers aren't code-signed yet. See the [Install Guide](./install.md) for how to allow them once.

### Settings look wrong after a crash

Headspace keeps a damaged settings file beside the original with `.invalid` added, and starts from the last good copy. See [where Headspace keeps its files](./guide.md#where-headspace-keeps-its-files).
