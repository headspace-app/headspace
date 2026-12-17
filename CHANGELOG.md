# Changelog

All notable changes to Headspace are documented in this file.

Format based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versioning follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Local Changes: unstaged (including untracked) and staged files side by side with the diff; stage or unstage by double-click, Enter, Stage All / Unstage All, or the context menu.
- Stage, unstage and discard single hunks or selected lines from the diff (click or drag line numbers; Shift extends, ⌘ toggles); discards ask for confirmation.
- Commit box with subject counter, description, Amend (loads the last message) and ⌘Enter; hook and git errors are shown in full.
- Discard changes to whole files (untracked files are deleted after confirmation), ignore files by name, extension or folder, reveal in Finder, copy paths.
- Stashes: save with a message (optionally including untracked files or keeping staged changes); view, apply, pop or delete from the sidebar.
- Repository browsing: open a folder or clone a URL (with progress), repositories in tabs that reopen on launch, and a Recent list in the Repository Manager.
- Sidebar with Local Changes count, All Commits, branches (in folders, with ahead/behind counts), remotes, tags, stashes, submodules and worktrees; a filter; clicking a ref selects its commit.
- Commit list with a colored graph, branch and tag labels, author, SHA and date; loaded in pages so 100,000-commit histories stay responsive.
- Commit details with Commit, Changes and File Tree tabs: author and committer, refs, parents, message, changed files with inline diffs.
- Diff viewer: inline or side by side, changed words highlighted, context size, entire file, ignore whitespace, wrapped lines, a change overview strip and a full-window mode; image diffs show old and new versions with sizes.
- The app updates by itself when branches or files change on disk.
- Project scaffold: Tauri 2 + Svelte 5 app shell with toolbar, repository tabs, sidebar and welcome screen; light and dark themes (follow the system or choose in Settings); settings stored in `settings.toml`; native macOS menu.
