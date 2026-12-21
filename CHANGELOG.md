# Changelog

All notable changes to Headspace are documented in this file.

Format based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versioning follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Automatic updates: Headspace looks for a new version once a day (Preferences → General, or Check for Updates… in the app menu), shows an Update button in the toolbar when one is ready, and installs it on restart. Updates are verified against Headspace's signing key.
- Submodules: the sidebar shows each one's state (not cloned, new commits, changes); add, clone/update (one or all), sync URLs, remove, show in folder, and open in a tab (double-click).
- Worktrees: add a worktree for a new or existing branch (also from a branch's context menu), open, lock, unlock, remove and prune them from the sidebar.
- Git LFS: tracked patterns in the sidebar; track a pattern (also from a changed file's context menu), untrack, download LFS files and set up the LFS hooks. Diffs of LFS files describe the large file (size and object) instead of showing the pointer.
- Git flow, built in (no git-flow install needed, and compatible with its settings): set up, start features, releases and hotfixes, and finish them (merge, tag, merge back, delete the branch) from the Repository menu, the Local Branches header or a flow branch's context menu.
- Repository Manager: keep your repositories in a list with folders (Add Repository, Scan Folder for Repositories, New Repository, New Folder; rename, move and delete from the context menus). Selecting one shows its summary: branch, changed files, size, commits, first and last commit, and its remotes with links to the repository, issues and pull requests on GitHub; its README; and statistics (commits per month over the last year, files by type). Double-click to open it.
- Quick Launch (⌘P / Ctrl+P): find and run commands, open repositories, check out branches, show tags, files and commits from one field.
- Preferences (replaces Settings) in its own window (⌘, / Ctrl+,), in sections: General, Appearance, Accounts, Git, Diff, Tools and Shortcuts. Changes apply at once in every window.
- Automatic fetch for open repositories (Preferences → General), using signed-in accounts and never asking for a password.
- Text size (Preferences → Appearance) scales all of Headspace's windows.
- Your name and email for commits can be set in Preferences → Git (the global git config).
- Custom keyboard shortcuts (Preferences → Shortcuts): click a command and press the new keys.
- Pull request descriptions are shown as formatted Markdown.
- GitHub accounts (Preferences → Accounts, and the start screen): sign in with the browser (a code to enter on github.com) or with a personal access token, also for GitHub Enterprise. Tokens are kept in the macOS Keychain, Windows Credential Manager or the Linux Secret Service, never in Headspace's files. Fetch, pull, push and clone over HTTPS use the signed-in account instead of asking for a password.
- Pull Requests view: open, closed or all pull requests of the repository's GitHub remote, filterable; each with its description, checks, reviews, commits and file changes. Check one out (as its own branch, or `pr-<number>` from a fork), or open it on GitHub.
- Create Pull Request (Repository menu, a branch's context menu, or the Pull Requests view): pushes the branch first if needed, works across forks, and can create drafts.
- `#123` and web links in commit messages open in the browser; Open on GitHub for remotes and commits.
- Cherry-pick, revert (also merges, optionally without committing) and reset (soft, mixed or hard) from the commit list's context menu.
- Interactive rebase: reorder commits by dragging, and pick, reword, edit, squash, fixup or drop each; stops for editing or conflicts continue from the banner.
- Commit search in the toolbar's search field (⌘F / Ctrl+F): filters the commit list by subject, author or SHA as you type (and the sidebar's branches, tags and stashes, as before); Enter goes to the next match.
- Blame and File History windows (from the file context menus): who last changed each line, and every commit that changed a file, following renames, with its diff.
- A conflict resolver window: ours and theirs side by side with a checkbox on every conflicting line; the checked lines make the result shown below (ours first, or theirs first per conflict; "Keep neither" drops both). The result can be edited by hand, then saved and marked resolved.
- Contributors view: everyone who committed (as `.mailmap` names them), with commit counts, share and weekly activity over the last year; click one to see their commits. Authors in the commit list also follow `.mailmap`.
- Windows and Linux: a frameless window with repository tabs in the title bar, a menu button with the app's menus, window buttons, and the same keyboard shortcuts with Ctrl; installers for Windows (NSIS, MSI) and Linux (deb, rpm, AppImage).
- Credential prompts on Windows; Show in File Explorer / file manager; Open in Terminal with Windows Terminal, PowerShell, Command Prompt, Git Bash or the Linux terminals (set in Preferences, or found automatically).
- A warning when git can't be run, and a Git executable setting (Preferences → Git).

### Changed

- Settings are stored in the platform's config folder (unchanged on macOS and Windows; `~/.config/Headspace` on Linux).
- Shortcut hints follow the platform (⌘ on macOS, Ctrl elsewhere).

- Fetch, Pull and Push dialogs (and Sync: pull, then push) with live progress and Cancel; credential prompts from git and ssh (username, password, key passphrase, unknown host) appear in a dialog, also when cloning.
- Branches: create (from any branch, tag or commit), check out (offering to stash and reapply local changes that are in the way), check out remote branches as tracking branches, rename, delete (with a forced retry for unmerged branches and optional remote deletion), set upstream, delete on the remote.
- Merge (fast-forward, merge commit, fast-forward only or squash) and rebase from the sidebar, the Branches view and the commit list.
- A banner while a merge, rebase, cherry-pick or revert is in progress, with Continue, Skip and Abort; a Merge Conflict panel with Take Ours/Theirs, Open in Merge Tool and Mark as Resolved, and the file with its conflict regions marked; the merge message is prefilled in the commit box.
- Tags: create (lightweight or annotated, optionally pushed), push, delete locally and on remotes. Remotes: add, edit, remove, fetch.
- Branches view: every local and remote branch with tracking, ahead/behind, last commit, author and age; stale and gone markers; sort by recency or name.
- Context menus on branches, remote branches, tags, remotes and commits; double-click a branch to check it out.
- Repository menu with shortcuts (Fetch ⇧⌘F, Pull ⇧⌘L, Push ⇧⌘P, New Branch ⇧⌘B, Stash ⇧⌘S, Open in Terminal ⌥⌘T; Ctrl on Windows and Linux); terminal app setting.
- Redesigned layout: repository tabs in the title bar, one-row toolbar with a branch switcher, sidebar under the toolbar, view tabs, two-line commit rows and a commit pane with the diff beside it.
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
