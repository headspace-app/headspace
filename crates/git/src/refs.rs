//! Branches, remotes, tags, stashes, submodules and worktrees for the sidebar.

use serde::Serialize;

use crate::{Repository, Result};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refs {
    pub branches: Vec<BranchRef>,
    pub remotes: Vec<RemoteRefs>,
    pub tags: Vec<Tag>,
    pub stashes: Vec<Stash>,
    pub submodules: Vec<Submodule>,
    pub worktrees: Vec<Worktree>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchRef {
    /// Short name, e.g. `feature/login`.
    pub name: String,
    pub oid: String,
    pub is_head: bool,
    /// Upstream short name, e.g. `origin/main`.
    pub upstream: Option<String>,
    /// The upstream is configured but its remote branch no longer exists.
    pub upstream_gone: bool,
    pub ahead: usize,
    pub behind: usize,
    pub last: Option<LastCommit>,
}

/// The commit a branch points to, for the Branches view.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastCommit {
    pub summary: String,
    pub author: String,
    /// Commit time, seconds since the epoch.
    pub time: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRefs {
    pub name: String,
    pub url: Option<String>,
    pub branches: Vec<RemoteBranch>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteBranch {
    /// Name without the remote, e.g. `main`.
    pub name: String,
    /// Full short name, e.g. `origin/main`.
    pub full_name: String,
    pub oid: String,
    pub last: Option<LastCommit>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub name: String,
    /// The commit the tag points to (annotated tags are peeled).
    pub oid: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stash {
    pub index: usize,
    pub message: String,
    pub oid: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Submodule {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    pub name: String,
    pub path: String,
}

impl Repository {
    pub fn refs(&mut self) -> Result<Refs> {
        Ok(Refs {
            branches: self.branches()?,
            remotes: self.remote_refs()?,
            tags: self.tags()?,
            stashes: self.stashes()?,
            // Optional sections: a broken submodule/worktree config shouldn't hide the rest.
            submodules: self.submodules().unwrap_or_default(),
            worktrees: self.worktrees().unwrap_or_default(),
        })
    }

    fn branches(&self) -> Result<Vec<BranchRef>> {
        let mut out = Vec::new();
        for b in self.repo.branches(Some(git2::BranchType::Local))? {
            let (branch, _) = b?;
            let (Some(name), Some(oid)) =
                (branch.name()?.map(str::to_owned), branch.get().target())
            else {
                continue;
            };
            let mut r = BranchRef {
                name,
                oid: oid.to_string(),
                is_head: branch.is_head(),
                upstream: None,
                upstream_gone: false,
                ahead: 0,
                behind: 0,
                last: self.last_commit(oid),
            };
            match branch.upstream() {
                Ok(up) => {
                    r.upstream = up.name().ok().flatten().map(str::to_owned);
                    if let Some(u) = up.get().target() {
                        (r.ahead, r.behind) = self.repo.graph_ahead_behind(oid, u)?;
                    }
                }
                Err(e) if e.code() == git2::ErrorCode::NotFound => {
                    // Configured upstream whose remote branch was deleted.
                    let key = format!("branch.{}.merge", r.name);
                    r.upstream_gone = self.repo.config()?.get_string(&key).is_ok();
                }
                Err(_) => {}
            }
            out.push(r);
        }
        out.sort_by_cached_key(|b| natural_key(&b.name));
        Ok(out)
    }

    /// Each remote's name and fetch URL.
    pub fn remote_urls(&self) -> Result<Vec<(String, String)>> {
        Ok(self
            .repo
            .remotes()?
            .iter()
            .filter_map(|n| n.ok().flatten())
            .filter_map(|name| {
                let url = self.repo.find_remote(name).ok()?.url().ok()?.to_owned();
                Some((name.to_owned(), url))
            })
            .collect())
    }

    /// The branch a remote's HEAD points to (its default branch), as last fetched.
    pub fn remote_default_branch(&self, remote: &str) -> Option<String> {
        let r = self
            .repo
            .find_reference(&format!("refs/remotes/{remote}/HEAD"))
            .ok()?;
        let target = r.symbolic_target().ok()??;
        target
            .strip_prefix(&format!("refs/remotes/{remote}/"))
            .map(str::to_owned)
    }

    /// Local branch names.
    pub fn local_branch_names(&self) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for b in self.repo.branches(Some(git2::BranchType::Local))? {
            if let Some(n) = b?.0.name()? {
                out.push(n.to_owned());
            }
        }
        Ok(out)
    }

    fn remote_refs(&self) -> Result<Vec<RemoteRefs>> {
        let mut remotes: Vec<RemoteRefs> = self
            .repo
            .remotes()?
            .iter()
            .filter_map(|n| n.ok().flatten())
            .map(|name| RemoteRefs {
                name: name.to_owned(),
                url: self
                    .repo
                    .find_remote(name)
                    .ok()
                    .and_then(|r| r.url().ok().map(str::to_owned)),
                branches: Vec::new(),
            })
            .collect();
        for b in self.repo.branches(Some(git2::BranchType::Remote))? {
            let (branch, _) = b?;
            // `origin/HEAD` is symbolic: no direct target.
            let (Some(full), Some(oid)) =
                (branch.name()?.map(str::to_owned), branch.get().target())
            else {
                continue;
            };
            // Longest matching remote name (remote names may contain `/`).
            let Some(remote) = remotes
                .iter_mut()
                .filter(|r| full.starts_with(&format!("{}/", r.name)))
                .max_by_key(|r| r.name.len())
            else {
                continue;
            };
            remote.branches.push(RemoteBranch {
                name: full[remote.name.len() + 1..].to_owned(),
                full_name: full,
                oid: oid.to_string(),
                last: self.last_commit(oid),
            });
        }
        for r in &mut remotes {
            r.branches.sort_by_cached_key(|b| natural_key(&b.name));
        }
        Ok(remotes)
    }

    fn last_commit(&self, oid: git2::Oid) -> Option<LastCommit> {
        let c = self.repo.find_commit(oid).ok()?;
        Some(LastCommit {
            summary: c.summary().ok().flatten().unwrap_or_default().to_owned(),
            author: c.author().name().unwrap_or_default().to_owned(),
            time: c.time().seconds(),
        })
    }

    fn tags(&self) -> Result<Vec<Tag>> {
        let mut out = Vec::new();
        for r in self.repo.references_glob("refs/tags/*")? {
            let r = r?;
            let Ok(name) = r.shorthand().map(str::to_owned) else {
                continue;
            };
            // Tags of trees or blobs have no place in the commit list.
            if let Ok(c) = r.peel_to_commit() {
                out.push(Tag {
                    name,
                    oid: c.id().to_string(),
                });
            }
        }
        // Newest versions first reads best for release tags.
        out.sort_by_cached_key(|t| std::cmp::Reverse(natural_key(&t.name)));
        Ok(out)
    }

    fn stashes(&mut self) -> Result<Vec<Stash>> {
        let mut out = Vec::new();
        self.repo.stash_foreach(|index, message, oid| {
            out.push(Stash {
                index,
                message: message.to_owned(),
                oid: oid.to_string(),
            });
            true
        })?;
        Ok(out)
    }

    fn submodules(&self) -> Result<Vec<Submodule>> {
        Ok(self
            .repo
            .submodules()?
            .iter()
            .map(|s| Submodule {
                name: s.name().unwrap_or_default().to_owned(),
                path: s.path().to_string_lossy().into_owned(),
            })
            .collect())
    }

    fn worktrees(&self) -> Result<Vec<Worktree>> {
        let mut out = Vec::new();
        for name in self
            .repo
            .worktrees()?
            .iter()
            .filter_map(|n| n.ok().flatten())
        {
            if let Ok(w) = self.repo.find_worktree(name) {
                out.push(Worktree {
                    name: name.to_owned(),
                    path: w.path().to_string_lossy().into_owned(),
                });
            }
        }
        Ok(out)
    }
}

/// Sort key comparing digit runs by value: `v2` < `v10`, `release-9` < `release-10`.
pub(crate) fn natural_key(s: &str) -> Vec<(u8, u64, String)> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut n = String::new();
            while let Some(&d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                n.push(d);
                chars.next();
            }
            out.push((0, n.parse().unwrap_or(u64::MAX), String::new()));
        } else {
            let mut t = String::new();
            while let Some(&d) = chars.peek().filter(|d| !d.is_ascii_digit()) {
                t.extend(d.to_lowercase());
                chars.next();
            }
            out.push((1, 0, t));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::natural_key;

    #[test]
    fn natural_order() {
        let mut v = vec!["v10", "v2", "V1", "release-10", "release-9"];
        v.sort_by_key(|s| natural_key(s));
        assert_eq!(v, ["release-9", "release-10", "V1", "v2", "v10"]);
    }
}
