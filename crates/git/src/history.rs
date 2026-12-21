//! The commit list: every commit reachable from branches, remote branches, tags and HEAD, in
//! topological order, with its graph row and ref labels. Built once per refresh and served to
//! the UI in pages.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use headspace_graph::{Node, Row};
use serde::Serialize;

use crate::refs::natural_key;
use crate::{Repository, Result};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitSummary {
    pub oid: String,
    pub summary: String,
    pub author_name: String,
    pub author_email: String,
    /// Author time, seconds since the epoch.
    pub time: i64,
    pub parents: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RefLabelKind {
    /// Detached HEAD.
    Head,
    Branch,
    Remote,
    Tag,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefLabel {
    pub name: String,
    pub kind: RefLabelKind,
    /// The checked-out branch (or detached HEAD).
    pub current: bool,
}

/// The full commit list of a repository.
pub struct History {
    pub commits: Vec<CommitSummary>,
    pub rows: Vec<Row>,
    pub labels: HashMap<String, Vec<RefLabel>>,
    index: HashMap<git2::Oid, usize>,
}

impl History {
    pub fn len(&self) -> usize {
        self.commits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commits.is_empty()
    }

    /// Row of a commit, by full or abbreviated (at least 4 characters) id.
    pub fn find(&self, oid: &str) -> Option<usize> {
        if let Ok(o) = git2::Oid::from_str(oid)
            && oid.len() == 40
        {
            return self.index.get(&o).copied();
        }
        if oid.len() < 4 {
            return None;
        }
        self.commits.iter().position(|c| c.oid.starts_with(oid))
    }
}

/// One author's commits.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Contributor {
    pub name: String,
    pub email: String,
    pub commits: usize,
    pub first: i64,
    pub last: i64,
    /// Commits per week over the last [`WEEKS`] weeks, oldest first.
    pub weeks: Vec<u32>,
}

pub const WEEKS: usize = 52;
const WEEK: i64 = 7 * 24 * 3600;

impl History {
    /// Rows whose subject, author name or email contains `query` (case-insensitive), or
    /// whose SHA starts with it (4+ characters), in list order.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.commits
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                (q.len() >= 4 && c.oid.starts_with(&q))
                    || c.summary.to_lowercase().contains(&q)
                    || c.author_name.to_lowercase().contains(&q)
                    || c.author_email.to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Authors by number of commits (most first), grouped by email; `now` ends the weekly
    /// activity.
    pub fn contributors(&self, now: i64) -> Vec<Contributor> {
        let mut by_email: HashMap<String, Contributor> = HashMap::new();
        // Commits are newest first, so the first name seen is the latest one used.
        for c in &self.commits {
            let e = by_email
                .entry(c.author_email.to_lowercase())
                .or_insert_with(|| Contributor {
                    name: c.author_name.clone(),
                    email: c.author_email.clone(),
                    commits: 0,
                    first: c.time,
                    last: c.time,
                    weeks: vec![0; WEEKS],
                });
            e.commits += 1;
            e.first = e.first.min(c.time);
            e.last = e.last.max(c.time);
            let ago = (now - c.time).max(0) / WEEK;
            if (ago as usize) < WEEKS {
                e.weeks[WEEKS - 1 - ago as usize] += 1;
            }
        }
        let mut out: Vec<Contributor> = by_email.into_values().collect();
        out.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.name.cmp(&b.name)));
        out
    }
}

/// A commit as read during the walk, before ordering.
struct Raw {
    oid: git2::Oid,
    parents: Vec<git2::Oid>,
    commit_time: i64,
    summary: String,
    author_name: String,
    author_email: String,
    author_time: i64,
}

impl Repository {
    /// Every commit reachable from branches, remote branches, tags and HEAD, newest first
    /// with children always before parents ("date order").
    ///
    /// The walk and ordering are our own rather than libgit2's revwalk: reading each commit
    /// once and sorting in memory is markedly faster on large histories.
    pub fn history(&self) -> Result<History> {
        self.history_hiding(&HashSet::new())
    }

    /// The history without the branches in `hidden` (full ref names, `refs/heads/x`,
    /// `refs/remotes/origin/y`): their commits are left out unless another branch, a tag or
    /// HEAD reaches them, and their labels are not shown. HEAD always counts.
    pub fn history_hiding(&self, hidden: &HashSet<String>) -> Result<History> {
        let raws = self.read_commits(hidden)?;
        let order = date_order(&raws);

        let mut position = vec![0usize; raws.len()];
        for (row, &i) in order.iter().enumerate() {
            position[i] = row;
        }
        let local: HashMap<git2::Oid, usize> =
            raws.iter().enumerate().map(|(i, r)| (r.oid, i)).collect();

        let mut commits = Vec::with_capacity(raws.len());
        let mut nodes = Vec::with_capacity(raws.len());
        let mut index = HashMap::with_capacity(raws.len());
        let mut raws: Vec<Option<Raw>> = raws.into_iter().map(Some).collect();
        for (row, &i) in order.iter().enumerate() {
            let r = raws[i].take().expect("each commit ordered once");
            nodes.push(Node {
                parents: r
                    .parents
                    .iter()
                    .filter_map(|p| local.get(p).map(|&pi| position[pi] as u32))
                    .collect(),
            });
            index.insert(r.oid, row);
            commits.push(CommitSummary {
                oid: r.oid.to_string(),
                summary: r.summary,
                author_name: r.author_name,
                author_email: r.author_email,
                time: r.author_time,
                parents: r.parents.iter().map(|p| p.to_string()).collect(),
            });
        }
        let rows = headspace_graph::layout(&nodes);
        Ok(History {
            commits,
            rows,
            labels: self.labels(hidden)?,
            index,
        })
    }

    fn read_commits(&self, hidden: &HashSet<String>) -> Result<Vec<Raw>> {
        let mut stack: Vec<git2::Oid> = Vec::new();
        for r in self.repo.references()? {
            let r = r?;
            let Ok(name) = r.name() else { continue };
            let wanted = ["refs/heads/", "refs/remotes/", "refs/tags/"]
                .iter()
                .any(|p| name.starts_with(p))
                && !hidden.contains(name);
            if wanted && let Ok(c) = r.peel_to_commit() {
                stack.push(c.id());
            }
        }
        // Detached HEAD (and an unborn branch has none).
        if let Ok(h) = self.repo.head()
            && let Ok(c) = h.peel_to_commit()
        {
            stack.push(c.id());
        }

        // Authors as .mailmap names them (as `git log` shows them).
        let mailmap = self.repo.mailmap().ok();
        let mut seen: HashMap<git2::Oid, ()> = HashMap::new();
        let mut out = Vec::new();
        while let Some(oid) = stack.pop() {
            if seen.insert(oid, ()).is_some() {
                continue;
            }
            let c = match self.repo.find_commit(oid) {
                Ok(c) => c,
                // Shallow clones and missing objects end the line there.
                Err(e) if e.code() == git2::ErrorCode::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            let parents: Vec<git2::Oid> = c.parent_ids().collect();
            stack.extend(parents.iter().filter(|p| !seen.contains_key(p)));
            let author = c.author();
            let author = mailmap
                .as_ref()
                .and_then(|m| m.resolve_signature(&author).ok())
                .unwrap_or_else(|| author.to_owned());
            out.push(Raw {
                oid,
                commit_time: c.time().seconds(),
                summary: c.summary().ok().flatten().unwrap_or_default().to_owned(),
                author_name: author.name().unwrap_or_default().to_owned(),
                author_email: author.email().unwrap_or_default().to_owned(),
                author_time: author.when().seconds(),
                parents,
            });
        }
        Ok(out)
    }

    fn labels(&self, hidden: &HashSet<String>) -> Result<HashMap<String, Vec<RefLabel>>> {
        let mut labels: HashMap<String, Vec<RefLabel>> = HashMap::new();
        let head = self.repo.head().ok();
        let detached = self.repo.head_detached().unwrap_or(false);
        let head_name = head.as_ref().and_then(|h| h.name().ok().map(str::to_owned));
        if detached && let Some(oid) = head.as_ref().and_then(|h| h.target()) {
            labels.entry(oid.to_string()).or_default().push(RefLabel {
                name: "HEAD".into(),
                kind: RefLabelKind::Head,
                current: true,
            });
        }
        for r in self.repo.references()? {
            let r = r?;
            let Ok(full) = r.name() else { continue };
            let current = !detached && head_name.as_deref() == Some(full);
            if hidden.contains(full) && !current {
                continue;
            }
            let kind = if full.starts_with("refs/heads/") {
                RefLabelKind::Branch
            } else if full.starts_with("refs/remotes/") {
                if full.ends_with("/HEAD") {
                    continue;
                }
                RefLabelKind::Remote
            } else if full.starts_with("refs/tags/") {
                RefLabelKind::Tag
            } else {
                continue;
            };
            let Ok(commit) = r.peel_to_commit() else {
                continue;
            };
            labels
                .entry(commit.id().to_string())
                .or_default()
                .push(RefLabel {
                    name: r.shorthand().unwrap_or(full).to_owned(),
                    kind,
                    current,
                });
        }
        for l in labels.values_mut() {
            // Current branch first, then branches, remotes, tags.
            l.sort_by(|a, b| {
                (!a.current, a.kind, natural_key(&a.name)).cmp(&(
                    !b.current,
                    b.kind,
                    natural_key(&b.name),
                ))
            });
        }
        Ok(labels)
    }
}

/// Order commits so every commit comes before its parents, newest (by commit time) first
/// among those that are ready. Returns indices into `raws`.
fn date_order(raws: &[Raw]) -> Vec<usize> {
    let index: HashMap<git2::Oid, usize> =
        raws.iter().enumerate().map(|(i, r)| (r.oid, i)).collect();
    let parents: Vec<Vec<usize>> = raws
        .iter()
        .map(|r| {
            r.parents
                .iter()
                .filter_map(|p| index.get(p).copied())
                .collect()
        })
        .collect();
    let mut waiting_children = vec![0u32; raws.len()];
    for ps in &parents {
        for &p in ps {
            waiting_children[p] += 1;
        }
    }
    // Ties broken by walk order (lower index first) so the result is stable.
    let mut ready: BinaryHeap<(i64, Reverse<usize>)> = (0..raws.len())
        .filter(|&i| waiting_children[i] == 0)
        .map(|i| (raws[i].commit_time, Reverse(i)))
        .collect();
    let mut order = Vec::with_capacity(raws.len());
    while let Some((_, Reverse(i))) = ready.pop() {
        order.push(i);
        for &p in &parents[i] {
            waiting_children[p] -= 1;
            if waiting_children[p] == 0 {
                ready.push((raws[p].commit_time, Reverse(p)));
            }
        }
    }
    order
}
