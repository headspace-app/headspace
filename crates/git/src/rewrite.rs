//! Commands that rewrite or replay history: cherry-pick, revert, reset and interactive
//! rebase. All run the git CLI (hooks, signing and config behave as in the terminal).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cli::{Git, Outcome};
use crate::ops::arg;
use crate::{Error, Repository, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResetMode {
    /// Keep the changes staged.
    Soft,
    /// Keep the changes in the working copy (unstaged).
    Mixed,
    /// Discard the changes.
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RebaseAction {
    Pick,
    /// Pick with a new message.
    Reword,
    /// Stop after applying it, to amend it.
    Edit,
    /// Meld into the previous commit, combining the messages.
    Squash,
    /// Meld into the previous commit, keeping the previous message.
    Fixup,
    Drop,
}

/// One line of an interactive rebase, in the order the commits are applied (oldest first).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RebaseStep {
    pub oid: String,
    pub action: RebaseAction,
    /// The new message, for `Reword`.
    pub message: Option<String>,
}

/// A commit offered for interactive rebase.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCommit {
    pub oid: String,
    pub summary: String,
    pub message: String,
    pub author_name: String,
    pub author_email: String,
    pub time: i64,
}

/// The commits an interactive rebase from `base` would replay.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RebasePlan {
    /// The branch being rebased.
    pub branch: String,
    /// The commit they are replayed onto; `None` when rebasing from the first commit.
    pub onto: Option<String>,
    /// Oldest first.
    pub commits: Vec<PlanCommit>,
}

/// Most commits an interactive rebase may list.
const MAX_PLAN: usize = 1_000;

impl Repository {
    /// The commits after `base` (exclusive) up to HEAD on the current branch; `base: None`
    /// means every commit (`git rebase -i --root`).
    pub fn rebase_plan(&self, base: Option<&str>) -> Result<RebasePlan> {
        let head = self.repo.head()?;
        if !head.is_branch() {
            return Err(Error::Cli(
                "Check out a branch first: interactive rebase rewrites the current branch.".into(),
            ));
        }
        let branch = head.shorthand().unwrap_or("HEAD").to_owned();
        let head_oid = head.peel_to_commit()?.id();
        let mut walk = self.repo.revwalk()?;
        walk.push(head_oid)?;
        walk.set_sorting(git2::Sort::TOPOLOGICAL)?;
        let onto = match base {
            Some(b) => {
                let oid = self.repo.revparse_single(b)?.peel_to_commit()?.id();
                if oid != head_oid && !self.repo.graph_descendant_of(head_oid, oid)? {
                    return Err(Error::Cli(format!(
                        "{} is not part of “{branch}”.",
                        &oid.to_string()[..7]
                    )));
                }
                walk.hide(oid)?;
                Some(oid.to_string())
            }
            None => None,
        };
        let mut commits = Vec::new();
        for oid in walk {
            let c = self.repo.find_commit(oid?)?;
            if c.parent_count() > 1 {
                return Err(Error::Cli(format!(
                    "The commits include the merge {} (“{}”); interactive rebase here works on \
                     commits without merges. Start after the merge.",
                    &c.id().to_string()[..7],
                    c.summary().ok().flatten().unwrap_or_default()
                )));
            }
            if commits.len() == MAX_PLAN {
                return Err(Error::Cli(format!(
                    "More than {MAX_PLAN} commits: start closer to the top of “{branch}”."
                )));
            }
            let author = c.author();
            commits.push(PlanCommit {
                oid: c.id().to_string(),
                summary: c.summary().ok().flatten().unwrap_or_default().to_owned(),
                message: c.message().unwrap_or_default().trim_end().to_owned(),
                author_name: author.name().unwrap_or_default().to_owned(),
                author_email: author.email().unwrap_or_default().to_owned(),
                time: author.when().seconds(),
            });
        }
        commits.reverse();
        Ok(RebasePlan {
            branch,
            onto,
            commits,
        })
    }
}

/// Quote for `sh` (git runs editors and `exec` lines through it, Git for Windows too).
fn sh_quote(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The todo list git will follow. Reworded messages are written to files in `dir` and
/// applied by an `exec` line after the pick.
pub fn rebase_todo(steps: &[RebaseStep], dir: &Path) -> Result<(String, Vec<(String, String)>)> {
    let mut todo = String::new();
    let mut files = Vec::new();
    let mut picked = false;
    for (n, s) in steps.iter().enumerate() {
        if s.oid.len() < 7 || !s.oid.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Cli(format!("Not a commit id: {}", s.oid)));
        }
        let word = match s.action {
            RebaseAction::Pick | RebaseAction::Reword => "pick",
            RebaseAction::Edit => "edit",
            RebaseAction::Squash => "squash",
            RebaseAction::Fixup => "fixup",
            RebaseAction::Drop => "drop",
        };
        if matches!(s.action, RebaseAction::Squash | RebaseAction::Fixup) && !picked {
            return Err(Error::Cli(
                "The first commit can't be squashed or fixed up: there is no earlier commit to \
                 meld it into."
                    .into(),
            ));
        }
        if s.action != RebaseAction::Drop {
            picked = true;
        }
        todo.push_str(&format!("{word} {}\n", s.oid));
        if s.action == RebaseAction::Reword {
            let message = s.message.as_deref().unwrap_or_default().trim();
            if message.is_empty() {
                return Err(Error::Cli("A reworded commit needs a message.".into()));
            }
            let file = dir.join(format!("message-{n}"));
            files.push((file.to_string_lossy().into_owned(), format!("{message}\n")));
            todo.push_str(&format!(
                "exec git commit --amend --allow-empty --no-verify --cleanup=whitespace -F {}\n",
                sh_quote(&file)
            ));
        }
    }
    Ok((todo, files))
}

impl Git {
    /// Apply the changes of `oids` on top of HEAD, in the order given (oldest first).
    /// `mainline` picks the first parent of merges (and is harmless for other commits).
    pub fn cherry_pick(
        &self,
        dir: &Path,
        oids: &[String],
        no_commit: bool,
        mainline: bool,
    ) -> Result<Outcome> {
        let mut args = vec!["cherry-pick"];
        if no_commit {
            args.push("--no-commit");
        }
        if mainline {
            args.extend(["-m", "1"]);
        }
        for oid in oids {
            args.push(arg(oid, "commit")?);
        }
        if oids.is_empty() {
            return Err(Error::Cli("No commits to cherry-pick.".into()));
        }
        let r = self.run(dir, &args, None);
        self.outcome(dir, r)
    }

    /// Create commits that undo `oids`, in the order given (newest first).
    pub fn revert(
        &self,
        dir: &Path,
        oids: &[String],
        no_commit: bool,
        mainline: bool,
    ) -> Result<Outcome> {
        let mut args = vec!["revert", "--no-edit"];
        if no_commit {
            args.push("--no-commit");
        }
        if mainline {
            args.extend(["-m", "1"]);
        }
        for oid in oids {
            args.push(arg(oid, "commit")?);
        }
        if oids.is_empty() {
            return Err(Error::Cli("No commits to revert.".into()));
        }
        let r = self.run(dir, &args, None);
        self.outcome(dir, r)
    }

    /// Move the current branch (or detached HEAD) to `rev`.
    pub fn reset(&self, dir: &Path, rev: &str, mode: ResetMode) -> Result<()> {
        let flag = match mode {
            ResetMode::Soft => "--soft",
            ResetMode::Mixed => "--mixed",
            ResetMode::Hard => "--hard",
        };
        // `--`: a revision, even when a file or folder has the same name.
        self.run(
            dir,
            &["reset", "-q", flag, arg(rev, "revision")?, "--"],
            None,
        )
        .map(drop)
    }

    /// Run an interactive rebase of the current branch from `onto` (`None`: from the first
    /// commit) with the given steps, oldest first. Work files go to `work` (in the git dir).
    pub fn rebase_interactive(
        &self,
        dir: &Path,
        work: &Path,
        onto: Option<&str>,
        steps: &[RebaseStep],
        autostash: bool,
    ) -> Result<Outcome> {
        let _ = std::fs::remove_dir_all(work);
        std::fs::create_dir_all(work)
            .map_err(|e| Error::Cli(format!("could not prepare the rebase: {e}")))?;
        let (todo, files) = rebase_todo(steps, work)?;
        let todo_file = work.join("todo");
        let write = |p: &Path, text: &str| {
            std::fs::write(p, text)
                .map_err(|e| Error::Cli(format!("could not prepare the rebase: {e}")))
        };
        write(&todo_file, &todo)?;
        for (path, text) in &files {
            write(Path::new(path), text)?;
        }
        // Git opens the todo list in the "sequence editor" with the file as its argument:
        // copying ours over it is all the editing needed.
        let git = Git {
            executable: self.executable.clone(),
            env: self
                .env
                .iter()
                .cloned()
                .chain([(
                    "GIT_SEQUENCE_EDITOR".to_owned(),
                    format!("cp {}", sh_quote(&todo_file)),
                )])
                .collect(),
        };
        let mut args = vec!["rebase", "-i"];
        if autostash {
            args.push("--autostash");
        }
        match onto {
            Some(o) => args.push(arg(o, "revision")?),
            None => args.push("--root"),
        }
        let r = git.run(dir, &args, None);
        let outcome = git.outcome(dir, r);
        // The message files are only read by the `exec` lines, which have run unless the
        // rebase stopped; keep them for a later Continue in that case.
        if matches!(outcome, Ok(Outcome::Done)) {
            let _ = std::fs::remove_dir_all(work);
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(oid: &str, action: RebaseAction, message: Option<&str>) -> RebaseStep {
        RebaseStep {
            oid: oid.into(),
            action,
            message: message.map(str::to_owned),
        }
    }

    #[test]
    fn builds_the_todo_list() {
        let dir = Path::new("/r/.git/headspace-rebase");
        let (todo, files) = rebase_todo(
            &[
                step("aaaaaaa", RebaseAction::Pick, None),
                step("bbbbbbb", RebaseAction::Reword, Some("New subject\n\nBody")),
                step("ccccccc", RebaseAction::Fixup, None),
                step("ddddddd", RebaseAction::Drop, None),
                step("eeeeeee", RebaseAction::Edit, None),
            ],
            dir,
        )
        .unwrap();
        assert_eq!(
            todo,
            "pick aaaaaaa\npick bbbbbbb\nexec git commit --amend --allow-empty --no-verify \
             --cleanup=whitespace -F '/r/.git/headspace-rebase/message-1'\nfixup ccccccc\n\
             drop ddddddd\nedit eeeeeee\n"
        );
        assert_eq!(files[0].1, "New subject\n\nBody\n");
    }

    #[test]
    fn rejects_bad_steps() {
        let d = Path::new("/x");
        assert!(rebase_todo(&[step("aaaaaaa", RebaseAction::Squash, None)], d).is_err());
        assert!(
            rebase_todo(
                &[
                    step("aaaaaaa", RebaseAction::Drop, None),
                    step("bbbbbbb", RebaseAction::Fixup, None)
                ],
                d
            )
            .is_err()
        );
        assert!(rebase_todo(&[step("aaaaaaa", RebaseAction::Reword, Some("  "))], d).is_err());
        assert!(rebase_todo(&[step("-rf", RebaseAction::Pick, None)], d).is_err());
    }

    #[test]
    fn quotes_for_sh() {
        assert_eq!(
            sh_quote(Path::new(r"C:\Users\it's\todo")),
            r"'C:/Users/it'\''s/todo'"
        );
    }
}
