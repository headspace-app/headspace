# User Guide

This guide walks through Headspace's main features. Shortcuts are shown for macOS (`⌘`); on Windows and Linux use `Ctrl` instead of `⌘`. Every shortcut can be changed in **Preferences → Shortcuts**.

- [Opening repositories](#opening-repositories)
- [The repository window](#the-repository-window)
- [History](#history)
- [Committing](#committing)
- [Branches, tags and remotes](#branches-tags-and-remotes)
- [Pulling, pushing and syncing](#pulling-pushing-and-syncing)
- [Rewriting history](#rewriting-history)
- [Resolving conflicts](#resolving-conflicts)
- [Pull requests and accounts](#pull-requests-and-accounts)
- [Submodules, worktrees, Git LFS and Git flow](#submodules-worktrees-git-lfs-and-git-flow)
- [Repository Manager, tabs and workspaces](#repository-manager-tabs-and-workspaces)
- [Quick Launch](#quick-launch)
- [Preferences](#preferences)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Where Headspace keeps its files](#where-headspace-keeps-its-files)

## Opening repositories

- **Open** an existing repository with **Open Repository…** (`⌘O`), from the Repository Manager, or by dragging its folder onto the Repository Manager's list.
- **Clone** with **Clone Repository…** (`⇧⌘N`). Paste the URL, choose a folder, and choose whether to clone submodules too. Progress shows as git reports it, and you can cancel.
- **Create** a new repository (`git init` in a new or empty folder) from the Repository Manager.

Headspace reads repositories with libgit2 and runs your installed `git` for every change, so your hooks, credential helpers, commit signing and git settings all apply.

## The repository window

- **Sidebar:** the views at the top: Changes (your local changes, `⌘1`), History (`⌘2`), Pull Requests, Branches, Files and Contributors. Then your branches, remotes, submodules and worktrees, and tags, stashes and Git LFS when the repository has them. Sections and folders fold away, and Headspace remembers which sections are open. The **+** on a section's header adds to it. At the bottom are the workspace switcher and the gear for Preferences. `⌥⌘S` or the button at the top hides the sidebar.
- **Toolbar:** the repository and its branch (click to switch branches or open another repository), then Fetch, Pull and Push with the number of commits waiting, Stash, New Branch, and the commit search. **⋯** has the rest: Sync, Git flow, Create Pull Request, Terminal, Git LFS, where commit details show, New Tab, workspaces, Quick Launch and Preferences.
- **Tabs:** a row under the toolbar, shown when two or more tabs are open.

## History

- **Commit list:** each commit with its graph lane, branch and tag labels, author and date (and short SHA in the wide list). It loads in pages, so even very long histories scroll smoothly.
- **Search** (`⌘F`) finds commits as you type by subject, author name or email, or SHA. Enter jumps to the next match (`⇧↩` the previous one), Escape clears. It searches commits only; the sidebar and Branches view always list every branch.
- **Details on the right or below:** commit details show beside the list, or below it, which gives the list the whole width with one line per commit. Choose in the toolbar's **⋯** menu, **View → Switch Commit Details Right/Below**, or **Preferences → Appearance**. In a narrow window they always show below.
- **Commit details:** the message, author and committer, parents (click one to go there), branches and tags, and the changed files as a tree or a list.
- **Diffs:** inline or side by side, with changed words highlighted, whitespace ignored or not, wrapped lines, and the whole file or just the changes. Images are compared side by side, by swiping, or as an onion skin. Git LFS files show what changed in the large file.
- **Select several commits** with `⌘`-click or `⇧`-click (or `⇧` and the arrow keys) to cherry-pick, revert or copy them together.
- **Hide branches** from the graph, or **pin** them to the top of the sidebar.
- **Blame** and **File History** open in their own windows from a file's right-click menu. In Blame, click a line's commit to see it, or blame the file before that commit.
- **Files** browses the files at any commit. **Contributors** lists who committed, and how much.

## Committing

Click **Changes** at the top of the sidebar.

- **Stage** whole files, folders, hunks or single lines. Select files and drag them between Unstaged and Staged, or use **Stage All** and **Unstage All**. The **⋯** menu over each list switches between a list and a folder tree; over Unstaged it also shows or hides untracked files and discards everything. In the diff, **Stage Hunk** or **Stage Lines** stages part of a file, and **Discard Hunk…** or **Discard Lines…** throws part away.
- **Discard** changes with confirmation; untracked files are deleted.
- **Write the message:** a subject line with a length counter, a description, and your recent messages one click away. Lines starting with `#` are kept.
- **Commit** with `⌘↩`. Tick **Amend** to change the last commit instead.
- **Stash** your changes (`⇧⌘S`), optionally with untracked files or keeping what's staged, and apply, pop or drop stashes from the sidebar.
- On macOS and Windows, Headspace notices files whose names differ only in case and offers to record a rename made on disk.

## Branches, tags and remotes

- **Switch** by double-clicking a branch. If you have local changes that would get in the way, Headspace offers to stash them, switch, and reapply them.
- **Hover a branch** for its actions: check out (also in a new worktree), fast-forward, pull, push, create a pull request, new branch or tag, rename, pin, hide, copy the name, delete.
- **Drag a branch onto another** to merge, rebase, fast-forward or push it.
- **Ahead and behind** counts show how far each branch is from its upstream.
- **Tags:** create lightweight or annotated tags on any commit, push them, and delete them locally or on the remote.
- **Remotes:** add, edit and remove remotes; their branches are listed under each one.

## Pulling, pushing and syncing

- **Fetch** (`⇧⌘F`) from one remote or all of them, optionally removing branches deleted on the remote and fetching all tags.
- **Pull** (`⇧⌘L`) with a merge, a rebase, or fast-forward only, stashing local changes first if you like.
- **Push** (`⇧⌘P`), optionally with tags or as a force push. A force push uses `--force-with-lease` and refuses to overwrite commits you've only fetched and never looked at.
- **Sync** pulls from the upstream, then pushes.
- **Cancel** any network operation from the progress bar.

Headspace can fetch in the background every few minutes (**Preferences → General**). It uses signed-in accounts only and never asks for a password.

## Rewriting history

- **Interactive rebase:** right-click a commit and rebase from there. Drag commits into a new order and choose pick, reword, edit, squash, fixup or drop for each one.
- **Cherry-pick** and **revert** one or several commits, as commits or only into your staged changes.
- **Reset** the current branch to a commit: soft (keep the changes staged), mixed (keep them in the working copy), or hard (discard them).
- **Reword** a commit's message.

While a merge, rebase, cherry-pick or revert is in progress, a banner shows what's happening, with **Continue**, **Skip** (for a rebase) and **Abort**.

## Resolving conflicts

Conflicted files appear at the top of Local Changes.

- **Resolve…** opens the built-in resolver: choose ours, theirs, both or neither for each conflict, or edit the result.
- **Take Ours** or **Take Theirs** for a whole file, also for images and other binary files. For a binary file you can also keep both (theirs is saved next to it), or use a file you merged elsewhere.
- **Open in Merge Tool** uses the tool set in git's `merge.tool` setting.
- **Mark as Resolved** stages the file as it is now.

## Pull requests and accounts

Sign in under **Preferences → Accounts**:

- **GitHub:** with the browser (enter the code shown on github.com), or with a personal access token. GitHub Enterprise works with a token.
- **GitLab:** gitlab.com or a self-managed server, with a personal access token. A server under a path (`example.com/gitlab`) works too.
- **Bitbucket Cloud:** with your Atlassian email and an API token.

Tokens are kept in the system password store. Git uses them for HTTPS fetches and pushes to that server, so you're not asked for a password. If a token is revoked or expires, Headspace stops offering it, asks you instead, and tells you to sign in again.

The **Pull Requests** view lists the open or the closed (and merged) pull requests for the repository's remotes. Open one to:

- read the description, checks, reviews and conversation
- browse its commits and files, with review comments under their lines
- comment, reply, approve or request changes (GitLab has no "request changes")
- merge (merge commit, squash or rebase, as the repository allows), close or reopen
- check it out as a local branch

Create a pull request from a branch's hover menu or from the view, also from a fork and as a draft.

## Submodules, worktrees, Git LFS and Git flow

- **Submodules:** add, update (recursively if you like), sync URLs and remove. **Preferences → Git** chooses whether clones and pulls include them.
- **Worktrees:** add a worktree for a branch, open it in a tab, lock, unlock, remove, and prune missing ones.
- **Git LFS:** track and untrack patterns, set up the hooks, see which files are LFS files, and lock or unlock files.
- **Git flow:** set up the branch names once, then start and finish features, bugfixes, releases and hotfixes, and start support branches. Finishing merges where Git flow says, tags releases and hotfixes, and checks first that the branches exist and the tag is free.

## Repository Manager, tabs and workspaces

- **Repository Manager** (`⌘T` opens one in a new tab): your repositories in folders you arrange by dragging, with a status badge for local changes and for commits ahead or behind. Select one for a summary: branch, changes, size, commits, the name and email it commits with, and its README.
- **Tabs:** each repository opens in its own tab. Drag a tab to reorder it, or press `⌥⇧←` / `⌥⇧→` on a focused tab, or right-click it for **Move Left** and **Move Right**. Close a tab with `⌘W` or a middle-click.
- **Workspaces** are named sets of tabs. Switch between them with the button at the bottom of the sidebar, or in the toolbar's **⋯** menu; each one remembers its tabs and their order.

## Quick Launch

`⌘P` opens Quick Launch. Type to find and run a command, switch to a branch, open a file, or jump to a commit, without the mouse.

## Preferences

Open with `⌘,`.

- **General:** automatic fetch, and the installed version and updates.
- **Appearance:** light, dark or the system's theme, text size, and where commit details show.
- **Accounts:** sign in and out of GitHub, GitLab and Bitbucket.
- **Git:** your global name and email, the git executable, and submodule options. To use another name and email in one repository, select it in the Repository Manager and click **Change…** next to its identity.
- **Diff:** inline or split, long lines, whitespace, and how many unchanged lines to show around each change.
- **Tools:** the terminal app that **Terminal** (`⌥⌘T`) opens.
- **Shortcuts:** change any shortcut, and export or import them.

## Keyboard shortcuts

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| New tab | `⌘T` | `Ctrl+T` |
| Open repository | `⌘O` | `Ctrl+O` |
| Clone repository | `⇧⌘N` | `Ctrl+Shift+N` |
| Close tab | `⌘W` | `Ctrl+W` |
| Move tab left / right | `⌥⇧←` / `⌥⇧→` | `Alt+Shift+←` / `Alt+Shift+→` |
| Quick Launch | `⌘P` | `Ctrl+P` |
| Search commits | `⌘F` | `Ctrl+F` |
| Local Changes | `⌘1` | `Ctrl+1` |
| History | `⌘2` | `Ctrl+2` |
| Toggle sidebar | `⌥⌘S` | `Ctrl+Alt+S` |
| Fetch | `⇧⌘F` | `Ctrl+Shift+F` |
| Pull | `⇧⌘L` | `Ctrl+Shift+L` |
| Push | `⇧⌘P` | `Ctrl+Shift+P` |
| New branch | `⇧⌘B` | `Ctrl+Shift+B` |
| Stash changes | `⇧⌘S` | `Ctrl+Shift+S` |
| Open in terminal | `⌥⌘T` | `Ctrl+Alt+T` |
| Commit | `⌘↩` | `Ctrl+Enter` |
| Preferences | `⌘,` | `Ctrl+,` |

## Where Headspace keeps its files

| Platform | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Headspace` |
| Windows | `%APPDATA%\Headspace` |
| Linux | `~/.config/Headspace` |

- `settings.toml`: your preferences (a plain text file you can edit while Headspace is closed)
- `state.json`: open tabs, workspaces, recent repositories and the Repository Manager's folders
- `accounts.json`: which accounts you're signed in to (never the tokens)

Every file is written in full to a temporary file first and then moved into place, so a crash never leaves half a file. A damaged file is kept beside the original with `.invalid` added, and Headspace starts from the last good copy.

Set `HEADSPACE_CONFIG_DIR` to use another folder, for example to try something without touching your own settings.
