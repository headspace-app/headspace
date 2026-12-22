//! Git flow, built in: the branching model with a production branch (main), an integration
//! branch (develop), and feature/, bugfix/, release/, hotfix/ and support/ branches. Settings use the same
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
    /// Fixes for the next release (like features, from and into develop).
    #[serde(default = "default_bugfix")]
    pub bugfix: String,
    /// Long-lived branches that maintain an old release (started from its tag).
    #[serde(default = "default_support")]
    pub support: String,
    /// Prefix of release and hotfix tags (`v` makes `v1.2.0`), often empty.
    pub version_tag: String,
}

fn default_bugfix() -> String {
    "bugfix/".into()
}

fn default_support() -> String {
    "support/".into()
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
            bugfix: default_bugfix(),
            support: default_support(),
            version_tag: String::new(),
        }
    }

    pub fn prefix(&self, kind: FlowKind) -> &str {
        match kind {
            FlowKind::Feature => &self.feature,
            FlowKind::Release => &self.release,
            FlowKind::Hotfix => &self.hotfix,
            FlowKind::Bugfix => &self.bugfix,
            FlowKind::Support => &self.support,
        }
    }

    /// The kind and name of a flow branch (`feature/login` → Feature, `login`).
    pub fn classify<'a>(&self, branch: &'a str) -> Option<(FlowKind, &'a str)> {
        FlowKind::ALL.into_iter().find_map(|k| {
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
    Bugfix,
    Support,
}

impl FlowKind {
    pub const ALL: [FlowKind; 5] = [
        Self::Feature,
        Self::Bugfix,
        Self::Release,
        Self::Hotfix,
        Self::Support,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Feature => "feature",
            Self::Release => "release",
            Self::Hotfix => "hotfix",
            Self::Bugfix => "bugfix",
            Self::Support => "support",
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
            bugfix: get("prefix.bugfix").unwrap_or_else(default_bugfix),
            support: get("prefix.support").unwrap_or_else(default_support),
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
            ("prefix.bugfix", c.bugfix.trim()),
            ("prefix.support", c.support.trim()),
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

    /// Start a feature, bugfix or release (from develop), a hotfix (from main), or a support
    /// branch (from `base`, usually a release's tag), and check it out.
    pub fn flow_start(
        &self,
        dir: &Path,
        c: &FlowConfig,
        kind: FlowKind,
        name: &str,
        base: Option<&str>,
    ) -> Result<String> {
        let name = arg(name.trim(), &format!("{} name", kind.label()))?;
        let branch = format!("{}{name}", c.prefix(kind));
        let base = match kind {
            FlowKind::Feature | FlowKind::Bugfix | FlowKind::Release => c.develop.as_str(),
            FlowKind::Hotfix => c.main.as_str(),
            FlowKind::Support => {
                base.map(str::trim)
                    .filter(|b| !b.is_empty())
                    .ok_or_else(|| {
                        Error::Cli(
                            "A support branch starts from a tag or commit: choose one.".into(),
                        )
                    })?
            }
        };
        self.run(
            dir,
            &["switch", "-c", &branch, arg(base, "start point")?],
            None,
        )?;
        Ok(branch)
    }

    /// The release branch in progress (the most recently changed one, if there are several).
    pub fn flow_open_release(&self, dir: &Path, c: &FlowConfig) -> Option<String> {
        if c.release.is_empty() {
            return None;
        }
        let out = self
            .run(
                dir,
                &[
                    "for-each-ref",
                    "--sort=-committerdate",
                    "--format=%(refname:short)",
                    &format!("refs/heads/{}", c.release),
                ],
                None,
            )
            .ok()?;
        out.lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(str::to_owned)
    }

    /// Finish a flow branch:
    /// - feature and bugfix: merge into develop;
    /// - release: merge into main, tag it (`tag_message` is the tag's message), then merge
    ///   into develop;
    /// - hotfix: the same, except that while a release is in progress it goes into the
    ///   release branch instead of develop (as the git-flow tools do: the release brings it
    ///   to develop when it is finished);
    /// - support branches are not finished.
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
        if kind == FlowKind::Support {
            return Err(Error::Cli(
                "Support branches aren't finished: they stay to maintain an old release.".into(),
            ));
        }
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
        // Check everything the merges need first, so a missing branch or a taken tag
        // doesn't stop the finish halfway (merged into main, not into develop).
        let targets = match kind {
            FlowKind::Feature | FlowKind::Bugfix => vec![c.develop.clone()],
            FlowKind::Hotfix => vec![
                c.main.clone(),
                self.flow_open_release(dir, c)
                    .unwrap_or_else(|| c.develop.clone()),
            ],
            _ => vec![c.main.clone(), c.develop.clone()],
        };
        for t in &targets {
            if !self.branch_exists(dir, t) {
                return Err(Error::Cli(format!(
                    "There is no branch {t:?} to merge {branch} into."
                )));
            }
        }
        if matches!(kind, FlowKind::Release | FlowKind::Hotfix) {
            let tag = format!("{}{name}", c.version_tag);
            let taken = self
                .run(
                    dir,
                    &[
                        "rev-parse",
                        "--verify",
                        "--quiet",
                        &format!("refs/tags/{}", arg(&tag, "tag")?),
                    ],
                    None,
                )
                .is_ok();
            if taken {
                return Err(Error::Cli(format!(
                    "The tag {tag} already exists: delete it or finish with another name."
                )));
            }
        }
        let delete = |then: &str| {
            if keep {
                then.to_owned()
            } else {
                format!("{then}, then delete {branch}")
            }
        };
        match kind {
            FlowKind::Feature | FlowKind::Bugfix => {
                if self.merge_into(dir, &c.develop, &branch)? == Outcome::Conflicts {
                    return Ok(FlowOutcome::Conflicts {
                        remaining: delete("Commit the merge"),
                    });
                }
            }
            FlowKind::Support => unreachable!("refused above"),
            FlowKind::Release | FlowKind::Hotfix => {
                let tag = format!("{}{name}", c.version_tag);
                // A hotfix goes back into the release in progress, if any, else develop.
                let back = match kind {
                    FlowKind::Hotfix => self
                        .flow_open_release(dir, c)
                        .unwrap_or_else(|| c.develop.clone()),
                    _ => c.develop.clone(),
                };
                if self.merge_into(dir, &c.main, &branch)? == Outcome::Conflicts {
                    return Ok(FlowOutcome::Conflicts {
                        remaining: delete(&format!(
                            "Commit the merge, tag it {tag}, merge {branch} into {back}"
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
                    &[
                        "tag",
                        "-a",
                        "--cleanup=whitespace",
                        "-F",
                        "-",
                        arg(&tag, "tag")?,
                    ],
                    Some(&message),
                )?;
                if self.merge_into(dir, &back, &branch)? == Outcome::Conflicts {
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
        assert_eq!(
            c.classify("bugfix/crash"),
            Some((FlowKind::Bugfix, "crash"))
        );
        assert_eq!(c.classify("support/1.x"), Some((FlowKind::Support, "1.x")));
        assert_eq!(c.classify("feature/"), None);
        assert_eq!(c.classify("main"), None);
    }
}
