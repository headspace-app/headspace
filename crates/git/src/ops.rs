//! Branches, tags, remotes, network operations, merge/rebase and conflict resolution through
//! the user's `git`, plus the repository state the UI needs while an operation is in progress.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cli::{Git, Outcome, Running};
use crate::{Error, Repository, Result};

/// Names and revisions passed to git as arguments must not look like options.
pub(crate) fn arg<'a>(value: &'a str, what: &str) -> Result<&'a str> {
    if value.trim().is_empty() || value.starts_with('-') || value.contains(['\n', '\0']) {
        Err(Error::Cli(format!("Not a valid {what}: {value:?}")))
    } else {
        Ok(value)
    }
}

/// Where a pull request's commits are fetched from when checking it out.
#[derive(Debug, Clone, Copy)]
pub enum PullSource<'a> {
    /// A branch of `remote` (the pull request is from the same repository).
    Branch { remote: &'a str, head: &'a str },
    /// A ref from a remote name or URL: `refs/pull/7/head` (GitHub),
    /// `refs/merge-requests/7/head` (GitLab), or a fork's branch (Bitbucket).
    Ref { from: &'a str, refname: &'a str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PullMode {
    Merge,
    Rebase,
    FastForwardOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergeMode {
    /// Fast-forward when possible, otherwise a merge commit.
    Default,
    NoFastForward,
    FastForwardOnly,
    /// Stage the combined changes without committing.
    Squash,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PushOptions {
    pub remote: String,
    /// Local branch to push.
    pub branch: String,
    /// Branch name on the remote.
    pub remote_branch: String,
    pub set_upstream: bool,
    /// `--force-with-lease`: overwrite only if the remote is where we last saw it.
    pub force: bool,
    /// Also push annotated tags reachable from the pushed commits.
    pub tags: bool,
}

/// Progress callbacks for network operations.
pub struct Progress<'a> {
    pub line: &'a mut dyn FnMut(&str),
    pub started: &'a mut dyn FnMut(Running),
}

impl Git {
    /// After a failed merge, rebase or pull: conflicts are an outcome, anything else an error.
    pub(crate) fn outcome(&self, dir: &Path, result: Result<String>) -> Result<Outcome> {
        match result {
            Ok(_) => Ok(Outcome::Done),
            Err(e) => {
                let conflicted = self
                    .run(dir, &["diff", "--name-only", "--diff-filter=U"], None)
                    .unwrap_or_default();
                if conflicted.trim().is_empty() {
                    Err(e)
                } else {
                    Ok(Outcome::Conflicts)
                }
            }
        }
    }

    // ---- Network

    /// Fetch one remote, or all of them when `remote` is `None`.
    pub fn fetch(
        &self,
        dir: &Path,
        remote: Option<&str>,
        prune: bool,
        tags: bool,
        p: Progress,
    ) -> Result<()> {
        let mut args = vec!["fetch", "--progress"];
        if prune {
            args.push("--prune");
        }
        if tags {
            args.push("--tags");
        }
        match remote {
            Some(r) => args.push(arg(r, "remote")?),
            None => args.push("--all"),
        }
        self.run_progress(Some(dir), &args, p.line, p.started)
            .map(drop)
    }

    /// Pull into the current branch from `remote`/`branch` (or its upstream when `None`).
    pub fn pull(
        &self,
        dir: &Path,
        source: Option<(&str, &str)>,
        mode: PullMode,
        autostash: bool,
        p: Progress,
    ) -> Result<Outcome> {
        let mut args = vec!["pull", "--progress"];
        args.push(match mode {
            PullMode::Merge => "--no-rebase",
            PullMode::Rebase => "--rebase",
            PullMode::FastForwardOnly => "--ff-only",
        });
        if autostash {
            args.push("--autostash");
        }
        if let Some((remote, branch)) = source {
            args.push(arg(remote, "remote")?);
            args.push(arg(branch, "branch")?);
        }
        let r = self.run_progress(Some(dir), &args, p.line, p.started);
        self.outcome(dir, r)
    }

    pub fn push(&self, dir: &Path, o: &PushOptions, p: Progress) -> Result<()> {
        let spec = format!(
            "refs/heads/{}:refs/heads/{}",
            arg(&o.branch, "branch")?,
            arg(&o.remote_branch, "branch")?
        );
        // With a force push, also refuse when the remote branch has commits that were
        // fetched (automatic fetch included) but never merged here: the lease alone only
        // checks that the remote didn't move since the last fetch. Git before 2.30 ignores it.
        let mut args = if o.force {
            vec!["-c", "push.useForceIfIncludes=true", "push", "--progress"]
        } else {
            vec!["push", "--progress"]
        };
        if o.set_upstream {
            args.push("--set-upstream");
        }
        if o.force {
            args.push("--force-with-lease");
        }
        if o.tags {
            args.push("--follow-tags");
        }
        args.push(arg(&o.remote, "remote")?);
        args.push(&spec);
        self.run_progress(Some(dir), &args, p.line, p.started)
            .map(drop)
    }

    /// Push full ref names (`refs/tags/v1`) to a remote, or delete them there.
    pub fn push_refs(
        &self,
        dir: &Path,
        remote: &str,
        refs: &[String],
        delete: bool,
        p: Progress,
    ) -> Result<()> {
        let mut args = vec!["push", "--progress", arg(remote, "remote")?];
        if delete {
            args.push("--delete");
        }
        for r in refs {
            args.push(arg(r, "ref")?);
        }
        self.run_progress(Some(dir), &args, p.line, p.started)
            .map(drop)
    }

    /// Check out a pull request as the local branch `branch`: a branch of the same repository
    /// (the local branch then tracks it), or a ref fetched from elsewhere (a fork's pull
    /// request). An existing local branch is switched to and fast-forwarded; returns false
    /// when it has commits of its own and was left as it was.
    pub fn checkout_pull(
        &self,
        dir: &Path,
        source: PullSource,
        branch: &str,
        p: Progress,
    ) -> Result<bool> {
        let branch = arg(branch, "branch name")?;
        let (from, refspec) = match source {
            PullSource::Branch { remote, head } => {
                let (remote, h) = (arg(remote, "remote")?, arg(head, "branch")?);
                (remote, format!("+refs/heads/{h}:refs/remotes/{remote}/{h}"))
            }
            PullSource::Ref { from, refname } => {
                (arg(from, "remote")?, arg(refname, "ref")?.to_owned())
            }
        };
        self.run_progress(
            Some(dir),
            &["fetch", "--progress", from, &refspec],
            p.line,
            p.started,
        )?;
        let local = format!("refs/heads/{branch}");
        if self
            .run(dir, &["rev-parse", "-q", "--verify", &local], None)
            .is_ok()
        {
            self.run(dir, &["switch", branch], None)?;
            return Ok(self
                .run(dir, &["merge", "--ff-only", "-q", "FETCH_HEAD"], None)
                .is_ok());
        }
        let start = match source {
            PullSource::Branch { remote, head } => format!("{remote}/{head}"),
            PullSource::Ref { .. } => "FETCH_HEAD".into(),
        };
        let mut args = vec!["switch", "-c", branch];
        if matches!(source, PullSource::Branch { .. }) {
            args.push("--track");
        }
        args.push(&start);
        self.run(dir, &args, None)?;
        Ok(true)
    }

    // ---- Branches

    /// Create `name` at `start` (HEAD when `None`); from a remote branch it tracks it.
    pub fn create_branch(
        &self,
        dir: &Path,
        name: &str,
        start: Option<&str>,
        checkout: bool,
    ) -> Result<()> {
        let mut args = if checkout {
            vec!["switch", "-c"]
        } else {
            vec!["branch"]
        };
        args.push(arg(name, "branch name")?);
        if let Some(s) = start {
            args.push(arg(s, "start point")?);
        }
        self.run(dir, &args, None).map(drop)
    }

    /// Delete a local branch; without `force` git refuses unmerged branches.
    /// Move `branch` forward to `onto` (a remote branch, usually its upstream), only if that
    /// is a fast-forward. The checked-out branch is fast-forwarded with `merge --ff-only`
    /// (which updates the files); any other branch just has its ref moved, without a checkout.
    pub fn fast_forward_branch(&self, dir: &Path, branch: &str, onto: &str) -> Result<()> {
        let branch = arg(branch, "branch")?;
        let onto = arg(onto, "revision")?;
        let current = self
            .run(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"], None)
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        if current == branch {
            return self.run(dir, &["merge", "--ff-only", onto], None).map(drop);
        }
        // The full name: a tag with the branch's name would otherwise win.
        let full = format!("refs/heads/{branch}");
        let base = self.run(dir, &["merge-base", &full, onto], None)?;
        let tip = self.run(dir, &["rev-parse", &format!("refs/heads/{branch}")], None)?;
        if base.trim() != tip.trim() {
            return Err(Error::Cli(format!(
                "“{branch}” has commits that “{onto}” doesn't have, so it can't be fast-forwarded. Check it out and pull or merge instead."
            )));
        }
        let target = self.run(dir, &["rev-parse", &format!("{onto}^{{commit}}")], None)?;
        // Moves the ref only if it still points at `tip` (nothing changed it meanwhile).
        self.run(
            dir,
            &[
                "update-ref",
                "-m",
                &format!("fast-forward to {onto}"),
                &format!("refs/heads/{branch}"),
                target.trim(),
                tip.trim(),
            ],
            None,
        )
        .map(drop)
    }

    pub fn delete_branch(&self, dir: &Path, name: &str, force: bool) -> Result<()> {
        let flag = if force { "-D" } else { "-d" };
        self.run(dir, &["branch", flag, arg(name, "branch")?], None)
            .map(drop)
    }

    pub fn rename_branch(&self, dir: &Path, old: &str, new: &str) -> Result<()> {
        self.run(
            dir,
            &[
                "branch",
                "-m",
                arg(old, "branch")?,
                arg(new, "branch name")?,
            ],
            None,
        )
        .map(drop)
    }

    /// Track `upstream` (e.g. `origin/main`), or nothing.
    pub fn set_upstream(&self, dir: &Path, branch: &str, upstream: Option<&str>) -> Result<()> {
        let branch = arg(branch, "branch")?;
        match upstream {
            Some(u) => {
                let flag = format!("--set-upstream-to={}", arg(u, "upstream")?);
                self.run(dir, &["branch", &flag, branch], None)
            }
            None => self.run(dir, &["branch", "--unset-upstream", branch], None),
        }
        .map(drop)
    }

    /// Check out a commit, tag or remote branch without a branch.
    pub fn switch_detached(&self, dir: &Path, rev: &str) -> Result<()> {
        self.run(dir, &["switch", "--detach", arg(rev, "revision")?], None)
            .map(drop)
    }

    /// Stash local changes, switch, and reapply them. If the switch fails the changes are
    /// restored; if reapplying conflicts, they stay in the stash list too.
    pub fn switch_stashing(&self, dir: &Path, branch: &str) -> Result<()> {
        let branch = arg(branch, "branch")?;
        let stash_top = |g: &Git| {
            g.run(dir, &["rev-parse", "-q", "--verify", "refs/stash"], None)
                .ok()
        };
        let before = stash_top(self);
        let message = format!("Headspace: local changes before switching to {branch}");
        self.run(
            dir,
            &["stash", "push", "--include-untracked", "-m", &message],
            None,
        )?;
        let stashed = stash_top(self) != before;
        if let Err(e) = self.run(dir, &["switch", branch], None) {
            if stashed {
                self.run(dir, &["stash", "pop", "--index"], None)?;
            }
            return Err(e);
        }
        if stashed && let Err(e) = self.run(dir, &["stash", "pop"], None) {
            return Err(Error::Cli(format!(
                "Switched to {branch}, but your changes conflict with it. Resolve the conflicts; \
                 the changes also stay in the stash list.\n\n{e}"
            )));
        }
        Ok(())
    }

    // ---- Merge and rebase

    /// Merge `rev` into the current branch.
    pub fn merge(&self, dir: &Path, rev: &str, mode: MergeMode) -> Result<Outcome> {
        let mut args = vec!["merge", "--no-edit"];
        match mode {
            MergeMode::Default => {}
            MergeMode::NoFastForward => args.push("--no-ff"),
            MergeMode::FastForwardOnly => args.push("--ff-only"),
            MergeMode::Squash => args.push("--squash"),
        }
        args.push(arg(rev, "revision")?);
        let r = self.run(dir, &args, None);
        self.outcome(dir, r)
    }

    /// Rebase the current branch onto `onto`. With `keep_merges`, merge commits on the branch
    /// are recreated (`--rebase-merges`) instead of flattened away.
    pub fn rebase(
        &self,
        dir: &Path,
        onto: &str,
        autostash: bool,
        keep_merges: bool,
    ) -> Result<Outcome> {
        let mut args = vec!["rebase"];
        if autostash {
            args.push("--autostash");
        }
        if keep_merges {
            args.push("--rebase-merges");
        }
        args.push(arg(onto, "revision")?);
        let r = self.run(dir, &args, None);
        self.outcome(dir, r)
    }

    /// Continue a rebase, cherry-pick or revert after conflicts were resolved (a merge is
    /// finished by committing).
    pub fn continue_operation(&self, dir: &Path, state: &str) -> Result<Outcome> {
        let cmd = match state {
            "rebase" => "rebase",
            "cherry-pick" => "cherry-pick",
            "revert" => "revert",
            "am" => "am",
            _ => return Err(Error::Cli(format!("Nothing to continue ({state})."))),
        };
        let r = self.run(dir, &[cmd, "--continue"], None);
        self.outcome(dir, r)
    }

    /// Skip the commit a rebase stopped at.
    pub fn skip_rebase_commit(&self, dir: &Path) -> Result<Outcome> {
        let r = self.run(dir, &["rebase", "--skip"], None);
        self.outcome(dir, r)
    }

    /// Abort the operation in progress and go back to where it started.
    pub fn abort_operation(&self, dir: &Path, state: &str) -> Result<()> {
        let cmd = match state {
            "merge" => "merge",
            "rebase" => "rebase",
            "cherry-pick" => "cherry-pick",
            "revert" => "revert",
            "am" => "am",
            _ => return Err(Error::Cli(format!("Nothing to abort ({state})."))),
        };
        self.run(dir, &[cmd, "--abort"], None).map(drop)
    }

    // ---- Conflicts

    /// Resolve conflicted files by taking one side. A file the side deleted is removed.
    pub fn take_side(&self, dir: &Path, path: &str, ours: bool, side_has_file: bool) -> Result<()> {
        let paths = [path.to_owned()];
        if side_has_file {
            let flag = if ours { "--ours" } else { "--theirs" };
            self.run(dir, &Self::with_paths(&["checkout", flag], &paths), None)?;
            self.run(dir, &Self::with_paths(&["add"], &paths), None)
                .map(drop)
        } else {
            self.run(dir, &Self::with_paths(&["rm", "-q"], &paths), None)
                .map(drop)
        }
    }

    /// Resolve a conflict keeping both versions: ours stays at `path`, theirs is written
    /// next to it as `name (theirs).ext` (see `both_path`). Both are staged. Returns the
    /// second file's path.
    ///
    /// Git writes theirs out (`checkout-index --temp`), so it goes through the same filters
    /// as a checkout: Git LFS files are the real files, line endings as configured.
    pub fn keep_both(&self, dir: &Path, path: &str) -> Result<String> {
        let other = both_path(path, "theirs", |p| dir.join(p).exists());
        let paths = [path.to_owned()];
        let out = self.run(
            dir,
            &Self::with_paths(&["checkout-index", "--stage=3", "--temp"], &paths),
            None,
        )?;
        let temp = out
            .lines()
            .find_map(|l| l.split_once('\t').map(|(t, _)| t.to_owned()))
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                Error::Cli(format!(
                    "Their side deleted {path}: there's only one version to keep."
                ))
            })?;
        std::fs::rename(dir.join(&temp), dir.join(&other)).map_err(|e| {
            let _ = std::fs::remove_file(dir.join(&temp));
            Error::Cli(format!("Could not write {other}: {e}"))
        })?;
        self.take_side(dir, path, true, true)?;
        self.stage(dir, std::slice::from_ref(&other))?;
        Ok(other)
    }

    /// Resolve a conflict with the contents of another file (e.g. merged in another app).
    pub fn resolve_with_file(&self, dir: &Path, path: &str, source: &Path) -> Result<()> {
        let bytes = std::fs::read(source)
            .map_err(|e| Error::Cli(format!("Could not read {}: {e}", source.display())))?;
        std::fs::write(dir.join(path), bytes)
            .map_err(|e| Error::Cli(format!("Could not write {path}: {e}")))?;
        self.stage(dir, &[path.to_owned()])
    }

    /// Open the configured merge tool (`merge.tool`) for one file; returns when it closes.
    pub fn merge_tool(&self, dir: &Path, path: &str) -> Result<()> {
        let tool = self
            .run(dir, &["config", "merge.tool"], None)
            .unwrap_or_default();
        if tool.trim().is_empty() {
            return Err(Error::Cli(
                "No merge tool is configured. Set one with `git config --global merge.tool <tool>` \
                 (for example opendiff, kdiff3 or vscode)."
                    .into(),
            ));
        }
        let paths = [path.to_owned()];
        self.run(
            dir,
            &Self::with_paths(&["mergetool", "--no-prompt"], &paths),
            None,
        )
        .map(drop)
    }

    // ---- Tags

    /// Create a tag at `target`; annotated when there is a message.
    pub fn create_tag(
        &self,
        dir: &Path,
        name: &str,
        target: &str,
        message: Option<&str>,
    ) -> Result<()> {
        let name = arg(name, "tag name")?;
        let target = arg(target, "revision")?;
        match message.map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => self.run(
                dir,
                &["tag", "-a", "--cleanup=whitespace", "-F", "-", name, target],
                Some(m),
            ),
            None => self.run(dir, &["tag", name, target], None),
        }
        .map(drop)
    }

    pub fn delete_tag(&self, dir: &Path, name: &str) -> Result<()> {
        self.run(dir, &["tag", "-d", arg(name, "tag")?], None)
            .map(drop)
    }

    // ---- Remotes

    pub fn add_remote(&self, dir: &Path, name: &str, url: &str) -> Result<()> {
        self.run(
            dir,
            &["remote", "add", arg(name, "remote name")?, arg(url, "URL")?],
            None,
        )
        .map(drop)
    }

    /// Rename and/or change the URL of a remote.
    pub fn edit_remote(&self, dir: &Path, name: &str, new_name: &str, url: &str) -> Result<()> {
        let name = arg(name, "remote")?;
        self.run(dir, &["remote", "set-url", name, arg(url, "URL")?], None)?;
        if new_name != name {
            self.run(
                dir,
                &["remote", "rename", name, arg(new_name, "remote name")?],
                None,
            )?;
        }
        Ok(())
    }

    pub fn remove_remote(&self, dir: &Path, name: &str) -> Result<()> {
        self.run(dir, &["remote", "remove", arg(name, "remote")?], None)
            .map(drop)
    }
}

/// The operation a repository is in the middle of, for the banner and conflict panel.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    /// As in `RepoInfo::state`: `merge`, `rebase`, `cherry-pick`, `revert`, `am`, `bisect`.
    pub state: &'static str,
    /// What "ours" is: the current branch, or for a rebase the branch being rebased onto.
    pub ours: String,
    /// What "theirs" is: the branch being merged, the commit being applied.
    pub theirs: String,
    /// The prepared commit message (`MERGE_MSG`), comments removed.
    pub message: Option<String>,
    /// For a rebase: the step and the number of steps.
    pub step: Option<(usize, usize)>,
    /// An interactive rebase stopped at an `edit` step (not for conflicts): change the
    /// files, stage them and Continue to amend the commit.
    pub editing: bool,
}

/// Whether each side of a conflicted file has it, and how it changed it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictSides {
    pub ours: SideChange,
    pub theirs: SideChange,
    /// An image (by extension): the sides can be previewed.
    pub image: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SideChange {
    Added,
    Modified,
    Deleted,
}

impl Repository {
    /// The operation in progress, or `None` when the repository is clean.
    pub fn operation(&self) -> Result<Option<Operation>> {
        let state = crate::state_name(self.repo.state());
        if state == "clean" {
            return Ok(None);
        }
        let git_dir = self.repo.path();
        let read = |name: &str| std::fs::read_to_string(git_dir.join(name)).ok();
        let first_line = |name: &str| read(name).and_then(|t| t.lines().next().map(str::to_owned));
        let head_name = self.head_label();

        let (mut ours, mut theirs) = (head_name.clone(), String::new());
        let mut step = None;
        let mut editing = false;
        match state {
            "merge" => {
                if let Some(oid) = first_line("MERGE_HEAD") {
                    theirs = self.label_for(&oid);
                }
            }
            "rebase" | "am" => {
                let dir = if git_dir.join("rebase-merge").is_dir() {
                    "rebase-merge"
                } else {
                    "rebase-apply"
                };
                if let Some(onto) = first_line(&format!("{dir}/onto")) {
                    ours = self.label_for(&onto);
                }
                theirs = first_line(&format!("{dir}/head-name"))
                    .map(|h| h.trim_start_matches("refs/heads/").to_owned())
                    .unwrap_or_else(|| "your commits".into());
                let num =
                    |f: &str| first_line(&format!("{dir}/{f}")).and_then(|t| t.trim().parse().ok());
                step = match dir {
                    "rebase-merge" => num("msgnum").zip(num("end")),
                    _ => num("next").zip(num("last")),
                };
                editing = git_dir.join(dir).join("amend").is_file();
            }
            "cherry-pick" => {
                if let Some(oid) = first_line("CHERRY_PICK_HEAD") {
                    theirs = self.label_for(&oid);
                }
            }
            "revert" => {
                if let Some(oid) = first_line("REVERT_HEAD") {
                    theirs = format!("revert of {}", self.label_for(&oid));
                }
            }
            _ => {}
        }
        let message = read("MERGE_MSG").map(|m| {
            m.lines()
                .filter(|l| !l.starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_owned()
        });
        Ok(Some(Operation {
            state,
            ours,
            theirs,
            message: message.filter(|m| !m.is_empty()),
            step,
            editing,
        }))
    }

    /// The current branch, or the short SHA when detached.
    fn head_label(&self) -> String {
        match self.repo.head() {
            Ok(h) if h.is_branch() => h.shorthand().ok().map(str::to_owned).unwrap_or_default(),
            Ok(h) => h
                .target()
                .map(|o| o.to_string()[..7].to_owned())
                .unwrap_or_default(),
            Err(_) => String::new(),
        }
    }

    /// A branch (local first, then remote) or tag pointing at `oid`, or its short SHA.
    fn label_for(&self, oid: &str) -> String {
        let oid = oid.trim();
        let Ok(target) = git2::Oid::from_str(oid) else {
            return oid.to_owned();
        };
        let mut best: Option<(u8, String)> = None;
        if let Ok(refs) = self.repo.references() {
            for r in refs.flatten() {
                let peeled = r.peel_to_commit().ok().map(|c| c.id());
                if peeled != Some(target) {
                    continue;
                }
                let Ok(name) = r.name().map(str::to_owned) else {
                    continue;
                };
                let rank = if r.is_branch() {
                    0
                } else if r.is_remote() {
                    1
                } else if r.is_tag() {
                    2
                } else {
                    continue;
                };
                if best.as_ref().is_none_or(|(b, _)| rank < *b) {
                    let short = r.shorthand().ok().map(str::to_owned).unwrap_or(name);
                    best = Some((rank, short));
                }
            }
        }
        best.map(|(_, n)| n)
            .unwrap_or_else(|| oid.chars().take(7).collect())
    }

    /// One side's version of a conflicted file (`None`: that side deleted it).
    pub fn conflict_bytes(&self, path: &str, ours: bool) -> Result<Option<Vec<u8>>> {
        let mut index = self.repo.index()?;
        index.read(true)?;
        for c in index.conflicts()? {
            let c = c?;
            let p = [&c.our, &c.their, &c.ancestor]
                .into_iter()
                .flatten()
                .next()
                .map(|e| String::from_utf8_lossy(&e.path).into_owned());
            if p.as_deref() != Some(path) {
                continue;
            }
            let side = if ours { &c.our } else { &c.their };
            return match side {
                Some(e) => Ok(Some(self.repo.find_blob(e.id)?.content().to_vec())),
                None => Ok(None),
            };
        }
        Err(Error::NotFound(format!("{path} has no conflict")))
    }

    /// How each side changed a conflicted file (from the index's conflict stages).
    pub fn conflict_sides(&self, path: &str) -> Result<ConflictSides> {
        let mut index = self.repo.index()?;
        index.read(true)?;
        for c in index.conflicts()? {
            let c = c?;
            let p = [&c.our, &c.their, &c.ancestor]
                .into_iter()
                .flatten()
                .next()
                .map(|e| String::from_utf8_lossy(&e.path).into_owned());
            if p.as_deref() != Some(path) {
                continue;
            }
            let change = |side: &Option<git2::IndexEntry>| match (&c.ancestor, side) {
                (_, None) => SideChange::Deleted,
                (None, Some(_)) => SideChange::Added,
                (Some(_), Some(_)) => SideChange::Modified,
            };
            return Ok(ConflictSides {
                ours: change(&c.our),
                theirs: change(&c.their),
                image: crate::diff::is_image(path),
            });
        }
        Err(Error::NotFound(format!("{path} has no conflict")))
    }
}
/// A free path next to `path` for another version of it: `img/logo (theirs).png`, then
/// `img/logo (theirs 2).png`… A leading dot is part of the name (`.env (theirs)`).
pub fn both_path(path: &str, label: &str, exists: impl Fn(&str) -> bool) -> String {
    let (folder, name) = match path.rfind('/') {
        Some(i) => (&path[..=i], &path[i + 1..]),
        None => ("", path),
    };
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (1..)
        .map(|n| {
            let tag = if n == 1 {
                label.to_owned()
            } else {
                format!("{label} {n}")
            };
            format!("{folder}{stem} ({tag}){ext}")
        })
        .find(|p| !exists(p))
        .expect("some name is free")
}

#[cfg(test)]
mod tests {
    use super::both_path;

    #[test]
    fn names_for_the_other_version() {
        let none = |_: &str| false;
        assert_eq!(
            both_path("img/logo.png", "theirs", none),
            "img/logo (theirs).png"
        );
        assert_eq!(both_path("Makefile", "theirs", none), "Makefile (theirs)");
        assert_eq!(both_path(".env", "theirs", none), ".env (theirs)");
        assert_eq!(both_path("a.tar.gz", "theirs", none), "a.tar (theirs).gz");
        let taken = |p: &str| p == "logo (theirs).png" || p == "logo (theirs 2).png";
        assert_eq!(
            both_path("logo.png", "theirs", taken),
            "logo (theirs 3).png"
        );
    }
}
