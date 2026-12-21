//! Git flow, built in: the branching model with a production branch (main), an integration
//! branch (develop), and feature/, release/ and hotfix/ branches. Settings use the same
//! `gitflow.*` config keys as the git-flow command-line tools, so both can be used on the
//! same repository.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cli::{Git, Outcome};
use crate::ops::{MergeMode, arg};
use crate::{Error, Repository, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowConfig {
    /// Production releases (`main` or `master`).
    pub main: String,
    /// The next release is integrated here.
    pub develop: String,
    pub feature: String,
    pub release: String,
    pub hotfix: String,
    /// Prefix of release and hotfix tags (`v` makes `v1.2.0`), often empty.
    pub version_tag: String,
}

impl FlowConfig {
    /// Defaults for a repository whose production branch is `main`.
    pub fn defaults(main: &str) -> Self {
        Self {
            main: main.to_owned(),
            develop: "develop".into(),
            feature: "feature/".into(),
            release: "release/".into(),
            hotfix: "hotfix/".into(),
            version_tag: String::new(),
        }
    }

    pub fn prefix(&self, kind: FlowKind) -> &str {
        match kind {
            FlowKind::Feature => &self.feature,
            FlowKind::Release => &self.release,
            FlowKind::Hotfix => &self.hotfix,
        }
    }

    /// The kind and name of a flow branch (`feature/login` → Feature, `login`).
    pub fn classify<'a>(&self, branch: &'a str) -> Option<(FlowKind, &'a str)> {
        [FlowKind::Feature, FlowKind::Release, FlowKind::Hotfix]
            .into_iter()
            .find_map(|k| {
                let p = self.prefix(k);
                branch
                    .strip_prefix(p)
                    .filter(|n| !p.is_empty() && !n.is_empty())
                    .map(|n| (k, n))
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FlowKind {
    Feature,
    Release,
    Hotfix,
}

impl FlowKind {
    fn label(self) -> &'static str {
        match self {
            Self::Feature => "feature",
            Self::Release => "release",
            Self::Hotfix => "hotfix",
        }
    }
}

/// How a finish went: done, or stopped at a merge with conflicts (`remaining` says what is
/// left to do after they are resolved and committed).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum FlowOutcome {
    Done,
    Conflicts { remaining: String },
}

impl Repository {
    /// The repository's git flow settings; `None` until git flow is set up.
    pub fn flow_config(&self) -> Result<Option<FlowConfig>> {
        let config = self.repo.config()?.snapshot()?;
        let get = |k: &str| config.get_string(&format!("gitflow.{k}")).ok();
        let (Some(main), Some(develop)) = (get("branch.master"), get("branch.develop")) else {
            return Ok(None);
        };
        Ok(Some(FlowConfig {
            main,
            develop,
            feature: get("prefix.feature").unwrap_or_else(|| "feature/".into()),
            release: get("prefix.release").unwrap_or_else(|| "release/".into()),
            hotfix: get("prefix.hotfix").unwrap_or_else(|| "hotfix/".into()),
            version_tag: get("prefix.versiontag").unwrap_or_default(),
        }))
    }
}

impl Git {
    /// Set up git flow: write the settings and create the develop branch from main if it
    /// doesn't exist.
    pub fn flow_init(&self, dir: &Path, c: &FlowConfig) -> Result<()> {
        let main = arg(c.main.trim(), "production branch")?;
        let develop = arg(c.develop.trim(), "development branch")?;
        if main == develop {
            return Err(Error::Cli(
                "The production and development branches must differ.".into(),
            ));
        }
        if !self.branch_exists(dir, main) {
            return Err(Error::Cli(format!("There is no branch {main:?}.")));
        }
        for (key, value) in [
            ("branch.master", main),
            ("branch.develop", develop),
            ("prefix.feature", c.feature.trim()),
            ("prefix.release", c.release.trim()),
            ("prefix.hotfix", c.hotfix.trim()),
            ("prefix.versiontag", c.version_tag.trim()),
            // git-flow (AVH) also reads these; harmless otherwise.
            ("prefix.bugfix", "bugfix/"),
            ("prefix.support", "support/"),
        ] {
            if value.starts_with('-') || value.contains(['\n', '\0']) {
                return Err(Error::Cli(format!("Not a valid setting: {value:?}")));
            }
            self.run(dir, &["config", &format!("gitflow.{key}"), value], None)?;
        }
        if !self.branch_exists(dir, develop) {
            self.run(dir, &["branch", "--no-track", develop, main], None)?;
        }
        Ok(())
    }

    /// Start a feature (from develop), release (from develop) or hotfix (from main), and
    /// check it out.
    pub fn flow_start(
        &self,
        dir: &Path,
        c: &FlowConfig,
        kind: FlowKind,
        name: &str,
    ) -> Result<String> {
        let name = arg(name.trim(), &format!("{} name", kind.label()))?;
        let branch = format!("{}{name}", c.prefix(kind));
        let base = match kind {
            FlowKind::Feature | FlowKind::Release => &c.develop,
            FlowKind::Hotfix => &c.main,
        };
        self.run(dir, &["switch", "-c", &branch, arg(base, "branch")?], None)?;
        Ok(branch)
    }

    /// Finish a flow branch:
    /// - feature: merge into develop;
    /// - release and hotfix: merge into main, tag it (`tag_message` is the tag's message),
    ///   then merge into develop.
    ///
    /// Merges are `--no-ff`; the branch is deleted at the end unless `keep`. Stops at a merge
    /// with conflicts (resolve, commit, then do `remaining`).
    pub fn flow_finish(
        &self,
        dir: &Path,
        c: &FlowConfig,
        kind: FlowKind,
        name: &str,
        tag_message: Option<&str>,
        keep: bool,
    ) -> Result<FlowOutcome> {
        let name = arg(name.trim(), "name")?;
        let branch = format!("{}{name}", c.prefix(kind));
        if !self.branch_exists(dir, &branch) {
            return Err(Error::Cli(format!("There is no branch {branch:?}.")));
        }
        let dirty = self.run(
            dir,
            &["status", "--porcelain", "--untracked-files=no"],
            None,
        )?;
        if !dirty.trim().is_empty() {
            return Err(Error::Cli(
                "Commit or stash your changes before finishing.".into(),
            ));
        }
        let delete = |then: &str| {
            if keep {
                then.to_owned()
            } else {
                format!("{then}, then delete {branch}")
            }
        };
        match kind {
            FlowKind::Feature => {
                if self.merge_into(dir, &c.develop, &branch)? == Outcome::Conflicts {
                    return Ok(FlowOutcome::Conflicts {
                        remaining: delete("Commit the merge"),
                    });
                }
            }
            FlowKind::Release | FlowKind::Hotfix => {
                let tag = format!("{}{name}", c.version_tag);
                if self.merge_into(dir, &c.main, &branch)? == Outcome::Conflicts {
                    return Ok(FlowOutcome::Conflicts {
                        remaining: delete(&format!(
                            "Commit the merge, tag it {tag}, merge {branch} into {}",
                            c.develop
                        )),
                    });
                }
                let message = tag_message
                    .map(str::trim)
                    .filter(|m| !m.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{} {name}", capitalized(kind.label())));
                self.run(
                    dir,
                    &["tag", "-a", "-F", "-", arg(&tag, "tag")?],
                    Some(&message),
                )?;
                if self.merge_into(dir, &c.develop, &branch)? == Outcome::Conflicts {
                    return Ok(FlowOutcome::Conflicts {
                        remaining: delete("Commit the merge"),
                    });
                }
            }
        }
        if !keep {
            self.run(dir, &["branch", "-d", &branch], None)?;
        }
        Ok(FlowOutcome::Done)
    }

    fn merge_into(&self, dir: &Path, target: &str, branch: &str) -> Result<Outcome> {
        self.run(dir, &["switch", arg(target, "branch")?], None)?;
        self.merge(dir, branch, MergeMode::NoFastForward)
    }

    fn branch_exists(&self, dir: &Path, name: &str) -> bool {
        self.run(
            dir,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{name}"),
            ],
            None,
        )
        .is_ok()
    }
}

fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_branches() {
        let c = FlowConfig::defaults("main");
        assert_eq!(
            c.classify("feature/login"),
            Some((FlowKind::Feature, "login"))
        );
        assert_eq!(
            c.classify("hotfix/1.0.1"),
            Some((FlowKind::Hotfix, "1.0.1"))
        );
        assert_eq!(c.classify("feature/"), None);
        assert_eq!(c.classify("main"), None);
    }
}
