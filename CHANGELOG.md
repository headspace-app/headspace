# Changelog

All notable changes to Headspace are documented in this file.

Format based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versioning follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Layout

- A cleaner window: one toolbar replaces the title bar, toolbar and view tabs, and the sidebar is as tall as the window. Every view (Changes, History, Pull Requests, Branches, Files, Contributors) is an item at the top of the sidebar.
- Commit details show on the right of the commit list, which then has two lines per commit, or below a wide list with one line per commit. Choose in the toolbar's ⋯ menu, the View menu or Preferences → Appearance.
- The toolbar has the repository and branch, Fetch, Pull and Push with the number of commits waiting, Stash, New Branch and the commit search. Sync, Git flow, Terminal, workspaces, Quick Launch and Preferences are in its ⋯ menu.
- Tabs are a slim row under the toolbar, shown only when two or more are open.
- In the sidebar, only Branches starts open, and open sections are remembered.
- The workspace switcher moved from the tab bar to the bottom of the sidebar, next to Preferences.
- Changed files start as a list, with added and removed line counts in commit details. Switching to a tree is remembered.
- Local Changes and diffs keep their less used options in ⋯ menus, and a hunk's Stage and Discard buttons stay in view when lines are long.
- ⌘2 / Ctrl+2 always opens the commit list.
- Preferences match the new layout: a sidebar with icons, and settings in groups with switches. Import, Export and Restore Defaults for shortcuts stay in view at the top.
- Blame, file history and the conflict resolver have the same header as diffs: file name, folder, then buttons. Blame leaves room for the code in narrow windows, and file history no longer repeats the path in a row of its own.
- "Show in Commits" is now "Show in History", the view's name.

### Fixes

- Text boxes for longer text (messages in dialogs, rewording in an interactive rebase) open at their full height instead of one line.
- The selected pull request in the list is readable (it was dark text on blue).
- In the conflict resolver, the lines of a conflict line up with the code around them.

## [0.2.1] - 2026-12-25

### Tabs

- Drag a tab to reorder it: a marker shows where it lands, and Esc cancels. Alt+Shift+Left/Right moves the focused tab, and a tab's right-click menu has Move Left, Move Right and Close Tab. The order is saved with the workspace.

### Layout

- The branch switcher moved to the top of the sidebar, in one header row with the toolbar; the line between the sidebar and the content starts below it. With the sidebar hidden, a compact switcher sits at the start of the toolbar, and Repository Manager tabs show "No repository".
- Local Changes takes the whole area: the view tabs and the commit search are hidden there. A new **History** item under Changes in the sidebar goes back to the view you were on. ⌘1 / Ctrl+1 opens Local Changes and ⌘2 / Ctrl+2 goes back to History (both in the View menu).
- Tags, stashes, submodules, worktrees and Git LFS items show the same ⋯ button on hover as branches, opening their menu; the button is now centered on its row.
- Discard All, Stage All and Unstage All stay visible in narrow columns: they turn into icon buttons when there isn't room for their labels.

### Fixes

- Account rows in the Repository Manager's Services section no longer run past the sidebar's edge; a long server name is shortened instead.

### Search

- The commit search moved from the toolbar to the end of the view tabs row (Commits, Branches, …). It now searches commits only: it no longer hides branches, tags and other items in the sidebar or the Branches view.

### Look

- Branch and tag labels in the commit list look the same as in the commit details: a light tint with an outline in the label's color.

## [0.2.0] - 2026-12-22

### Branches

- Branches in the sidebar are in alphabetical order, folders and branches together.
- Hovering a branch shows a ⋯ button with its actions. Local branches: check out (also in a new worktree), fast-forward to the upstream, pull, push, create a pull request, new branch or tag, rename, pin, hide, copy the name, delete. Remote branches have the same set, adapted (pull into the current branch, delete on the remote).
- Pin branches to keep them at the top of their list.
- Hide a branch from the commit list: commits only it reaches leave the list until you show it again.
- Fast-forward a branch to its upstream without checking it out.
- Drag a branch onto another: onto the current branch to merge or rebase, onto another local branch to fast-forward it, onto a remote branch to push.

### History

- Select several commits with Cmd-click (Ctrl-click on Windows and Linux) or Shift-click, then cherry-pick or revert them together.
- Rebase can keep merge commits instead of flattening them.
- Blame: the button on a commit's label shows the file as it was before that commit, in the same window and through renames. Back and Forward retrace the steps.
- Conflicts in images and other binary files show both versions with their sizes (and the pictures), and can be resolved by keeping both versions or with another file.

### Local Changes and diffs

- Drag files, or whole folders in the tree view, between Unstaged and Staged to stage or unstage them.
- The clock button in the commit subject offers the messages of your recent commits on the branch.
- The eye button over Unstaged Files hides or shows untracked files (Stage All and Discard All follow what is shown).
- Image diffs can also be compared with a swipe divider or as an onion skin, besides side by side.

### Repository Manager and Preferences

- Workspaces: named sets of open tabs. The workspace button at the right of the tab bar (or Quick Launch) switches between them, creates, renames and deletes them. The repository list is shared.
- Drag repositories and folders in the repository list onto folders, or onto the Repositories heading for the top level; drag a recent repository there to add it. Folders dropped from Finder or File Explorer are added (a folder holding several repositories is scanned).
- Repositories in the list show commits to push and pull and their number of changed files; the tooltip names the branch. Moved or deleted repositories are crossed out.
- A name and email for one repository's commits: Repository → Name and Email…, the repository's menu in the Repository Manager, or its summary.
- Export your shortcut changes to a file and import them on another computer (Preferences → Shortcuts).

### Fixes from a review

- Staging single lines no longer joins lines when the committed file has no newline at the end, keeps the bytes of files that aren't UTF-8, and works for file names with tabs or quotes.
- Commit, reword and tag messages keep lines that start with `#`.
- Hunk and line actions can't act on the previous file while the next file's diff loads.
- Applying, popping and deleting a stash finds it by its commit, so a stash added meanwhile (an autostash, or from a terminal) can't be hit instead.
- Force push also refuses when the remote branch has commits that were fetched (automatic fetch included) but never merged here.
- Signed-in accounts answer git's credential prompts only for the servers the repository's remotes and submodules are on; the prompt socket folder is private, random and removed on quit.
- GitLab tokens are sent as a standard Authorization header, and redirects are followed only on the same server, so a token can't reach another server.
- Deleting a pull request's branch on GitHub encodes its name (a `#` in it no longer deletes another branch). A merge whose branch couldn't be deleted is reported as merged, with a note.
- A damaged state.json or accounts file is kept as `.invalid` and the previous version is used, instead of starting over.
- Keep Both in a conflict writes their version through git's filters (Git LFS files are the real files, line endings as configured). Saving a resolved conflict refuses a path that is a symbolic link.
- Shortcuts go by the letter the keyboard layout types (Ctrl+Z on AZERTY), and AltGr characters no longer trigger commands. macOS menu shortcuts wait while a dialog is open.
- Prerelease tags build Windows with the setup.exe alone (the MSI needs numeric versions), so their release is created.
- The rebase dialog reorders by dragging the handles, also on Windows.
- Accounts and remotes on another port than 443 match each other.
- GitLab merge requests blocked by approvals, pipelines, threads or drafts no longer show as mergeable.
- Commit list: a reload doesn't undo a click made meanwhile, Shift+Arrow extends a selection step by step, and Ctrl-clicking a commit out of the selection shows one that is still selected.
- File lists scroll with the arrow keys; a file and a folder with the same name, or an LFS pattern in two .gitattributes files, no longer confuse the list.
- Blame and File History follow files with non-ASCII names.
- A merge's prepared message isn't put back after you delete it, and a slow amend message doesn't overwrite what you typed.
- Reset and fast-forward work when a branch shares its name with a folder or a tag; ignore patterns escape `[`, `*`, `?` and `\`.
- Many tabs shrink instead of sliding under the window buttons.

### Robustness and speed

- Saving hidden branches, listing hosted remotes and pull request defaults no longer freeze the window while the repository is busy loading history.
- Opening a repository sets up its file watcher in the background. Changes git ignores (build output, `node_modules`) no longer refresh the window. When the system can't watch that many folders (Linux), branches and commits are still followed.
- Cancel stops what git started too (ssh, credential helpers), so it takes effect at once. Two network operations in one repository can each be cancelled.
- An account token the server refuses (revoked or expired) is no longer offered again: you're asked for a password, and told to sign in again.
- Pull requests show even when reviews or comments can't be read, saying what's missing. Files, commits and comments are read up to 3,000, with a note when there are more.
- GitLab and GitHub Enterprise servers served under a path (`example.com/gitlab`) can be signed in to.
- The commit list scrolls through repositories with more than about a million commits.
- The case check is fast in big folders, and recording a case change works for file names with `*` or `?`.
- Name case is found through folders listed under another name, such as Windows short names (`RUNNER~1`).
- Error messages with a `%` in them are no longer hidden as progress.
- Automatic fetch no longer runs alongside your own operations. Closing a tab that is still working asks first.
- Reopening tabs at launch puts each repository in its own tab, even when another tab is clicked meanwhile.
- Context menus are freed after use.
- Finishing a git flow branch checks that the branches exist and the tag is free before merging anything.

### Improvements

- Long file lists (Local Changes, a commit's files) draw only the rows in view, so tens of thousands of changed files stay smooth. Pull request file lists skip drawing rows out of view.
- Reloads after changes are merged into one at a time, and operations in a repository run one after another (automatic fetches included) instead of failing on git's lock files.
- Clicking a file in a big commit compares only that file. Commits shown lately are kept, so going back to one is instant.
- The Repository Manager counts commits with git's commit-graph: fast on big histories.
- The commit graph draws fewer elements per row, and a long scroll keeps only the rows nearby loaded.
- Accessibility: faint text has more contrast, status badges are read out by screen readers, folders in file lists open and close with the keyboard, toggle buttons say whether they're on, and every control shows a focus outline when used with the keyboard.
- README headings get anchors, so a table of contents scrolls to them. Email links open the mail app.
- Reopening a workspace's tabs opens them all at once.
- Releases: the full checks and tests run before a tag is built, and only the job that creates the release can write to the repository.

### Platforms and releases

- On macOS and Windows, a repository opened with its path in another case (`~/code/app` for `~/Code/App`) is recognized as the same one, and the recent list keeps one entry for it.
- Local Changes notices files renamed on disk only in case, which git doesn't see there, and stages the new names with one click. It also explains files committed in two cases that such a disk can't hold apart.
- New branch and tag names that differ from existing ones only in case, or that spell a folder of them in another case, are refused on macOS and Windows, where git would mix them up.
- Linux: on Wayland with NVIDIA's driver, or in the AppImage, WebKitGTK's DMA-BUF renderer is turned off, which otherwise can leave the window blank (set WEBKIT_DISABLE_DMABUF_RENDERER yourself to override).
- Release descriptions and the README explain how to open the macOS and Windows builds the first time, while they aren't notarized or signed.

### Git flow, LFS and submodules

- Git flow has bugfix branches (from and into develop, like features) and support branches (started from a release's tag, to maintain it; they aren't finished).
- Finishing a hotfix while a release is in progress merges it into the release branch instead of develop, as the git-flow tools do.
- Git LFS file locking: lock and unlock files from their menu in Local Changes; locked files are listed in the sidebar's Git LFS section with who holds them. Another user's lock can be broken after confirming. Locks are read on opening when the remote has a signed-in account, otherwise with Show Locked Files in the Git LFS menu.
- Preferences → Git → Submodules: keep submodules in step (cloning, pulling and switching branches update them), and whether nested submodules are included.

### Pull requests

- GitLab (gitlab.com and your own server) and Bitbucket Cloud: sign in with a token in Settings → Accounts (Bitbucket also wants your Atlassian account's email). Their merge requests and pull requests show in the Pull Requests view with everything below, and pushing and fetching over HTTPS use the account. GitLab can't request changes through its API, and Bitbucket can't reopen a declined pull request.
- Merge a pull request from the app (merge commit, squash or rebase, as the repository allows), optionally deleting its branch there. Close and reopen pull requests.
- Submit a review (approve, request changes or comment), and read and write the pull request's conversation.
- Review comments appear under their lines in the Files diff, with replies; the + on a line starts a new comment. Comments on code that changed since are listed as outdated.
- Branches with an open pull request show its number in the sidebar and the Branches view; their menu opens it.

## [0.1.0] - 2026-12-21

The first release of Headspace, a desktop Git client for macOS, Windows and Linux.

### Repositories

- Repository Manager: keep your repositories in a list with folders (add, scan a folder for repositories, create a new one; rename, move and delete from the context menus). Selecting one shows its summary (branch, changed files, size, commits, first and last commit, remotes with links to the repository, issues and pull requests on GitHub), its README, and statistics (commits per month over the last year, files by type). Double-click to open it.
- Open a folder or clone a URL (with progress); repositories open in tabs that come back on the next launch; a Recent list.
- Quick Launch (⌘P / Ctrl+P): find and run commands, open repositories, check out branches, show tags, files and commits from one field.
- Headspace updates by itself when branches or files change on disk, and can fetch open repositories in the background.

### History

- Commit list with a colored graph, branch and tag labels, author, SHA and date; loaded in pages so 100,000-commit histories stay responsive.
- Commit details: author and committer, refs, parents, message and changed files with their diffs; a File Tree of every file at a commit.
- Search (⌘F / Ctrl+F) filters the commit list by subject, author or SHA as you type, and the sidebar's branches, tags and stashes.
- Diff viewer: inline or side by side, changed words highlighted, context size, entire file, ignore whitespace, wrapped lines, a change overview strip and its own window; image diffs; Git LFS files described by size and object.
- Blame and File History windows: who last changed each line, and every commit that changed a file, following renames.
- Contributors view: everyone who committed (as `.mailmap` names them), with commit counts, share and weekly activity; click one to see their commits.
- Cherry-pick, revert and reset (soft, mixed or hard) from the commit list; interactive rebase (reorder by dragging; pick, reword, edit, squash, fixup or drop).

### Working copy

- Local Changes: unstaged and staged files side by side with the diff; stage or unstage files, hunks or selected lines; discard (with confirmation); ignore by name, extension or folder.
- Commit box with a subject counter, description, Amend and ⌘Enter / Ctrl+Enter; hook and git errors are shown in full.
- Stashes: save with a message (optionally with untracked files, or keeping staged changes); view, apply, pop or delete.
- Merge conflicts: a banner while a merge, rebase, cherry-pick or revert is in progress (Continue, Skip, Abort); take ours or theirs, open the merge tool, or resolve in Headspace's conflict resolver, choosing lines from each side.

### Branches and remotes

- Fetch, Pull, Push and Sync with live progress and Cancel; credential prompts from git and ssh appear in a dialog.
- Branches: create, check out (offering to stash changes in the way), check out remote branches, rename, delete, set upstream, merge and rebase; a Branches view with tracking, ahead/behind, last commit and stale markers.
- Tags (lightweight or annotated, pushed or not) and remotes (add, edit, remove, fetch).
- Submodules (state, add, clone/update, sync, remove, open) and worktrees (add for a new or existing branch, open, lock, remove, prune).
- Git LFS: tracked patterns; track, untrack, download LFS files.
- Git flow, built in and compatible with the git-flow tools' settings: start and finish features, releases and hotfixes.

### GitHub

- Sign in with the browser or a personal access token (also GitHub Enterprise). Tokens are kept in the macOS Keychain, Windows Credential Manager or the Linux Secret Service, never in Headspace's files; fetch, pull, push and clone use them instead of asking for a password.
- Pull Requests view: list, filter and read pull requests (description, checks, reviews, commits, files); check one out, or open it on GitHub. Create pull requests, also across forks and as drafts.
- `#123` and web links in commit messages open in the browser.

### App

- Native look on macOS; on Windows and Linux a frameless window with tabs in the title bar and a menu button. The same keyboard shortcuts everywhere (⌘ on macOS, Ctrl elsewhere).
- Preferences (⌘, / Ctrl+,): automatic fetch and updates, light/dark/system theme, text size, accounts, your git name and email, git executable, diff options, terminal app, and custom keyboard shortcuts.
- Open in Terminal and Show in Finder / File Explorer / file manager.
- Automatic updates: Headspace checks once a day (or with Check for Updates…), and installs updates signed with its key on restart.
- Installers: .dmg for macOS (Apple Silicon and Intel), NSIS and MSI for Windows, .deb, .rpm and AppImage for Linux.

### Installing

The apps aren't code-signed yet, so the first launch asks for confirmation:

- **macOS:** open the .dmg and drag Headspace to Applications. The first time, right-click Headspace → Open (or System Settings → Privacy & Security → Open Anyway).
- **Windows:** if SmartScreen stops the installer, click More info → Run anyway.
- **Linux:** install the .deb or .rpm with your package manager, or make the AppImage executable and run it. Each of them updates itself.

Headspace needs `git` installed (Git for Windows on Windows).
