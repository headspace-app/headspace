//! Running the user's `git` for operations that change repositories or use the network.

use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{Error, Result};

/// The `git` to run: the configured executable or `git` from `PATH`.
#[derive(Debug, Clone)]
pub struct Git {
    pub executable: PathBuf,
}

impl Default for Git {
    fn default() -> Self {
        Self {
            executable: "git".into(),
        }
    }
}

impl Git {
    pub fn new(executable: Option<&str>) -> Self {
        executable
            .map(|e| Self {
                executable: e.into(),
            })
            .unwrap_or_default()
    }

    fn command(&self) -> Command {
        let mut c = Command::new(&self.executable);
        // Never wait for input on a terminal nobody sees; credential helpers still work.
        c.env("GIT_TERMINAL_PROMPT", "0")
            // Hooks and editors must not open an editor nobody can see.
            .env("GIT_EDITOR", "true")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    }

    /// `git clone --progress <url> <dest>`, reporting each progress line (git rewrites
    /// progress in place with `\r`; every update is reported).
    pub fn clone_repo(&self, url: &str, dest: &Path, mut progress: impl FnMut(&str)) -> Result<()> {
        let mut child = self
            .command()
            .arg("clone")
            .arg("--progress")
            .arg("--")
            .arg(url)
            .arg(dest)
            .spawn()
            .map_err(|e| Error::Cli(format!("could not run {}: {e}", self.executable.display())))?;
        let mut stderr = BufReader::new(child.stderr.take().expect("piped"));
        let mut all = String::new();
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        while stderr.read(&mut byte)? == 1 {
            if byte[0] == b'\r' || byte[0] == b'\n' {
                if !line.is_empty() {
                    let text = String::from_utf8_lossy(&line).into_owned();
                    progress(&text);
                    all.push_str(&text);
                    all.push('\n');
                    line.clear();
                }
            } else {
                line.push(byte[0]);
            }
        }
        let status = child.wait()?;
        if status.success() {
            Ok(())
        } else {
            // The useful part of git's output is its last few lines ("fatal: …").
            let tail: Vec<&str> = all
                .lines()
                .filter(|l| !l.contains('%'))
                .rev()
                .take(4)
                .collect();
            let msg: Vec<&str> = tail.into_iter().rev().collect();
            Err(Error::Cli(msg.join("\n")))
        }
    }
}

impl Git {
    /// Run `git <args>` in `dir`, optionally writing `stdin`; returns stdout. On failure the
    /// error carries git's message (stderr, or stdout when stderr is empty, as hooks print
    /// there).
    pub fn run(&self, dir: &Path, args: &[&str], stdin: Option<&str>) -> Result<String> {
        let mut cmd = self.command();
        cmd.current_dir(dir).args(args);
        if stdin.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Cli(format!("could not run {}: {e}", self.executable.display())))?;
        if let Some(input) = stdin {
            // Dropping the handle closes the pipe so git sees the end of input.
            child
                .stdin
                .take()
                .expect("piped")
                .write_all(input.as_bytes())?;
        }
        let out = child.wait_with_output()?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        if out.status.success() {
            return Ok(stdout);
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        Err(Error::Cli(if msg.is_empty() {
            format!("git {} failed", args.first().unwrap_or(&""))
        } else {
            msg.to_owned()
        }))
    }

    /// `args -- paths`, with paths taken as typed, never as glob patterns. (Only for commands
    /// given paths: set globally, literal pathspecs break `git stash -u`.)
    fn with_paths<'a>(args: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
        let mut v: Vec<&str> = vec!["--literal-pathspecs"];
        v.extend_from_slice(args);
        v.push("--");
        v.extend(paths.iter().map(String::as_str));
        v
    }

    /// Stage whole files (new, changed or deleted).
    pub fn stage(&self, dir: &Path, paths: &[String]) -> Result<()> {
        self.run(dir, &Self::with_paths(&["add", "-A"], paths), None)
            .map(drop)
    }

    /// Unstage whole files. Without commits yet, removes them from the index.
    pub fn unstage(&self, dir: &Path, paths: &[String], has_head: bool) -> Result<()> {
        let args: &[&str] = if has_head {
            &["restore", "--staged"]
        } else {
            &["rm", "--cached", "-r", "-q"]
        };
        self.run(dir, &Self::with_paths(args, paths), None)
            .map(drop)
    }

    /// Throw away unstaged changes to tracked files.
    pub fn restore_worktree(&self, dir: &Path, paths: &[String]) -> Result<()> {
        self.run(
            dir,
            &Self::with_paths(&["restore", "--worktree"], paths),
            None,
        )
        .map(drop)
    }

    /// Apply a patch to the index (`cached`) or the working copy, possibly in reverse.
    pub fn apply(&self, dir: &Path, patch: &str, cached: bool, reverse: bool) -> Result<()> {
        let mut args = vec!["apply", "--recount", "--whitespace=nowarn"];
        if cached {
            args.push("--cached");
        }
        if reverse {
            args.push("--reverse");
        }
        args.push("-");
        self.run(dir, &args, Some(patch)).map(drop)
    }

    /// Commit the index (hooks run as usual). Returns git's summary output.
    pub fn commit(&self, dir: &Path, message: &str, amend: bool) -> Result<String> {
        let mut args = vec!["commit", "-F", "-", "--cleanup=strip"];
        if amend {
            args.push("--amend");
        }
        self.run(dir, &args, Some(message))
    }

    pub fn stash_push(
        &self,
        dir: &Path,
        message: &str,
        include_untracked: bool,
        keep_index: bool,
    ) -> Result<()> {
        let mut args = vec!["stash", "push"];
        if !message.trim().is_empty() {
            args.extend(["-m", message.trim()]);
        }
        if include_untracked {
            args.push("--include-untracked");
        }
        if keep_index {
            args.push("--keep-index");
        }
        self.run(dir, &args, None).map(drop)
    }

    /// Apply a stash, removing it afterwards with `pop`.
    pub fn stash_apply(&self, dir: &Path, index: usize, pop: bool) -> Result<()> {
        let r = format!("stash@{{{index}}}");
        self.run(dir, &["stash", if pop { "pop" } else { "apply" }, &r], None)
            .map(drop)
    }

    pub fn stash_drop(&self, dir: &Path, index: usize) -> Result<()> {
        let r = format!("stash@{{{index}}}");
        self.run(dir, &["stash", "drop", &r], None).map(drop)
    }

    /// `git switch <branch>`: check out a local branch. Git refuses when local changes
    /// would be overwritten, and its message says which files.
    pub fn switch_branch(&self, dir: &Path, branch: &str) -> Result<()> {
        if branch.is_empty() || branch.starts_with('-') {
            return Err(Error::Cli(format!("not a branch name: {branch:?}")));
        }
        self.run(dir, &["switch", branch], None).map(drop)
    }
}

/// The folder name `git clone` would pick for a URL.
pub fn clone_dir_name(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    let last = trimmed.rsplit(['/', ':', '\\']).next().unwrap_or(trimmed);
    let name = last.strip_suffix(".git").unwrap_or(last);
    if name.is_empty() {
        "repository".into()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::clone_dir_name;

    #[test]
    fn names_from_urls() {
        assert_eq!(
            clone_dir_name("https://github.com/headspace-app/headspace.git"),
            "headspace"
        );
        assert_eq!(clone_dir_name("git@github.com:org/repo.git"), "repo");
        assert_eq!(clone_dir_name("https://example.com/repo/"), "repo");
        assert_eq!(clone_dir_name("/local/path/project"), "project");
        assert_eq!(clone_dir_name(""), "repository");
    }
}
