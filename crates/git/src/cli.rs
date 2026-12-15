//! Running the user's `git` for operations that change repositories or use the network.

use std::io::{BufReader, Read};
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
