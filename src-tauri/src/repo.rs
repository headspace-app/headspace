//! Open repositories and the commands that read them. Each open repository has a session
//! holding the libgit2 handle, the commit list (built once per refresh and served in pages)
//! and a file watcher.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use headspace_git::{
    Blob, CommitDetails, CommitSummary, DiffOptions, FileDiff, History, RefLabel, Refs, RepoInfo,
    Repository, cli,
};
use headspace_graph::Row;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, State};

use crate::commands::{CmdResult, CommandError, blocking};
use crate::config::AppConfig;
use crate::state::StateStore;
use crate::watcher::{self, RepoWatcher};
use headspace_config::BranchPrefs;

/// Most rows one page request may ask for.
const MAX_PAGE: usize = 2_000;

pub struct Session {
    pub(crate) repo: Mutex<Repository>,
    /// The working directory (`.git` folder when bare), fixed while open: read without
    /// waiting for `repo`.
    pub(crate) path: PathBuf,
    pub(crate) bare: bool,
    history: RwLock<Option<Arc<History>>>,
    _watcher: Mutex<Option<RepoWatcher>>,
    /// The network operation in progress, for cancelling.
    /// Network operations in progress (by operation), for cancelling.
    pub(crate) running: Mutex<HashMap<u64, cli::Running>>,
    /// Branches left out of the commit list (full ref names).
    hidden: RwLock<HashSet<String>>,
    /// Commits shown lately (a commit never changes): going back to one is instant, and a
    /// file's diff compares only that file.
    commits: Mutex<Recent<CommitDetails>>,
}

/// The last few values by key, the oldest dropped first.
pub(crate) struct Recent<T> {
    entries: std::collections::VecDeque<(String, Arc<T>)>,
    size: usize,
}

impl<T> Recent<T> {
    pub(crate) fn new(size: usize) -> Self {
        Self {
            entries: Default::default(),
            size,
        }
    }

    pub(crate) fn get(&mut self, key: &str) -> Option<Arc<T>> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let e = self.entries.remove(i)?;
        let v = e.1.clone();
        self.entries.push_back(e);
        Some(v)
    }

    pub(crate) fn put(&mut self, key: String, value: Arc<T>) {
        self.entries.retain(|(k, _)| *k != key);
        if self.entries.len() >= self.size {
            self.entries.pop_front();
        }
        self.entries.push_back((key, value));
    }
}

#[derive(Default)]
pub struct Repos {
    sessions: RwLock<HashMap<u32, Arc<Session>>>,
    next_id: AtomicU32,
}

impl Repos {
    pub(crate) fn get(&self, id: u32) -> CmdResult<Arc<Session>> {
        self.sessions
            .read()
            .get(&id)
            .cloned()
            .ok_or_else(|| CommandError::Other("the repository is no longer open".into()))
    }
}

impl Session {
    pub(crate) fn history(&self) -> CmdResult<Arc<History>> {
        if let Some(h) = self.history.read().clone() {
            return Ok(h);
        }
        self.reload_history()
    }

    fn reload_history(&self) -> CmdResult<Arc<History>> {
        let started = std::time::Instant::now();
        let hidden = self.hidden.read().clone();
        let h = Arc::new(self.repo.lock().history_hiding(&hidden)?);
        tracing::debug!(commits = h.len(), elapsed = ?started.elapsed(), "history loaded");
        *self.history.write() = Some(h.clone());
        Ok(h)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    id: u32,
    info: RepoInfo,
    branch_prefs: BranchPrefs,
}

#[tauri::command]
pub async fn repo_open(
    app: AppHandle,
    repos: State<'_, Repos>,
    store: State<'_, StateStore>,
    path: String,
) -> CmdResult<Opened> {
    let id = repos.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    // Opening and setting up the watcher read the disk (a big working copy has many
    // folders to watch): off the async runtime.
    let (repo, info, watcher) = blocking(move || {
        let repo = Repository::open(Path::new(&path))?;
        let info = repo.info()?;
        let watcher = watcher::watch(app, id, &info.path, &info.git_dir);
        Ok((repo, info, watcher))
    })
    .await?;
    let branch_prefs = store.branch_prefs(&info.path.to_string_lossy());
    repos.sessions.write().insert(
        id,
        Arc::new(Session {
            repo: Mutex::new(repo),
            path: info.path.clone(),
            bare: info.bare,
            history: RwLock::new(None),
            _watcher: Mutex::new(watcher),
            running: Mutex::new(HashMap::new()),
            hidden: RwLock::new(branch_prefs.hidden.iter().cloned().collect()),
            commits: Mutex::new(Recent::new(32)),
        }),
    );
    store.touch_recent(&info.path.to_string_lossy());
    Ok(Opened {
        id,
        info,
        branch_prefs,
    })
}

/// Save the repository's pinned and hidden branches. The commit list is rebuilt on the
/// next `repo_history` with `reload`.
#[tauri::command]
pub fn repo_save_branch_prefs(
    repos: State<'_, Repos>,
    store: State<'_, StateStore>,
    id: u32,
    prefs: BranchPrefs,
) -> CmdResult<()> {
    let s = repos.get(id)?;
    store.save_branch_prefs(&s.path.to_string_lossy(), prefs.clone())?;
    *s.hidden.write() = prefs.hidden.into_iter().collect();
    Ok(())
}

#[tauri::command]
pub fn repo_close(repos: State<'_, Repos>, id: u32) {
    repos.sessions.write().remove(&id);
}

#[tauri::command]
pub async fn repo_info(repos: State<'_, Repos>, id: u32) -> CmdResult<RepoInfo> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().info()?)).await
}

#[tauri::command]
pub async fn repo_change_count(repos: State<'_, Repos>, id: u32) -> CmdResult<usize> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().change_count()?)).await
}

#[tauri::command]
pub async fn repo_refs(repos: State<'_, Repos>, id: u32) -> CmdResult<Refs> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().refs()?)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryInfo {
    count: usize,
    /// Widest graph row, in lanes (sizes the graph column).
    max_width: u16,
}

/// Build (or rebuild, with `reload`) the commit list; pages are then read with
/// `repo_history_page`.
#[tauri::command]
pub async fn repo_history(
    repos: State<'_, Repos>,
    id: u32,
    reload: bool,
) -> CmdResult<HistoryInfo> {
    let s = repos.get(id)?;
    blocking(move || {
        let h = if reload {
            s.reload_history()?
        } else {
            s.history()?
        };
        Ok(HistoryInfo {
            count: h.len(),
            max_width: h.rows.iter().map(|r| r.width).max().unwrap_or(0),
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    #[serde(flatten)]
    commit: CommitSummary,
    graph: Row,
    refs: Vec<RefLabel>,
}

#[tauri::command]
pub async fn repo_history_page(
    repos: State<'_, Repos>,
    id: u32,
    start: usize,
    count: usize,
) -> CmdResult<Vec<HistoryRow>> {
    let s = repos.get(id)?;
    blocking(move || {
        let h = s.history()?;
        let end = start.saturating_add(count.min(MAX_PAGE)).min(h.len());
        Ok((start.min(end)..end)
            .map(|i| {
                let c = &h.commits[i];
                HistoryRow {
                    refs: h.labels.get(&c.oid).cloned().unwrap_or_default(),
                    commit: c.clone(),
                    graph: h.rows[i].clone(),
                }
            })
            .collect())
    })
    .await
}

/// Row index of a commit in the list.
#[tauri::command]
pub async fn repo_find_commit(
    repos: State<'_, Repos>,
    id: u32,
    oid: String,
) -> CmdResult<Option<usize>> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.history()?.find(&oid))).await
}

#[tauri::command]
pub async fn repo_commit(
    repos: State<'_, Repos>,
    id: u32,
    oid: String,
) -> CmdResult<CommitDetails> {
    let s = repos.get(id)?;
    blocking(move || {
        let labels = s.history()?.labels.get(&oid).cloned().unwrap_or_default();
        // Not `match s.commits.lock()…`: the lock would be held through the match, and
        // taking it again to store the commit would wait forever.
        let cached = s.commits.lock().get(&oid);
        let details = match cached {
            Some(d) => d,
            None => {
                let d = Arc::new(s.repo.lock().commit_details(&oid, Vec::new())?);
                s.commits.lock().put(oid.clone(), d.clone());
                d
            }
        };
        // Labels change as branches move: always the current ones.
        Ok(CommitDetails {
            refs: labels,
            ..(*details).clone()
        })
    })
    .await
}

#[tauri::command]
pub async fn repo_file_diff(
    repos: State<'_, Repos>,
    id: u32,
    oid: String,
    path: String,
    options: Option<DiffOptions>,
) -> CmdResult<FileDiff> {
    let s = repos.get(id)?;
    blocking(move || {
        let options = options.unwrap_or_default();
        // The commit's file list says the file's old name: then only it is compared.
        let known = s.commits.lock().get(&oid).and_then(|d| {
            d.files
                .iter()
                .find(|f| f.path == path)
                .map(|f| f.old_path.clone())
        });
        let repo = s.repo.lock();
        Ok(match known {
            Some(old) => repo.file_diff_of(&oid, &path, old.as_deref(), options)?,
            None => repo.file_diff(&oid, &path, options)?,
        })
    })
    .await
}

#[tauri::command]
pub async fn repo_tree(repos: State<'_, Repos>, id: u32, oid: String) -> CmdResult<Vec<String>> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().tree_files(&oid)?)).await
}

#[tauri::command]
pub async fn repo_blob(
    repos: State<'_, Repos>,
    id: u32,
    oid: String,
    path: String,
) -> CmdResult<Blob> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().blob(&oid, &path)?)).await
}

/// Raw bytes of a file at a commit (`side: "new"`) or in its first parent (`"old"`), sent as
/// binary (an `ArrayBuffer` in the UI).
#[tauri::command]
pub async fn repo_blob_bytes(
    repos: State<'_, Repos>,
    id: u32,
    oid: String,
    path: String,
    side: String,
) -> CmdResult<Response> {
    let s = repos.get(id)?;
    blocking(move || {
        let repo = s.repo.lock();
        let bytes = if side == "old" {
            repo.parent_blob_bytes(&oid, &path)?
        } else {
            repo.blob_bytes(&oid, &path)?
        };
        Ok(Response::new(bytes))
    })
    .await
}

#[tauri::command]
pub fn clone_default_name(url: String) -> String {
    cli::clone_dir_name(&url)
}

/// Clone `url` into `parent/name`, sending git's progress lines; returns the new path.
#[tauri::command]
pub async fn repo_clone(
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<crate::askpass::Askpass>>,
    url: String,
    parent: String,
    name: String,
    progress: Channel<String>,
) -> CmdResult<String> {
    let name = name.trim().to_owned();
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
        return Err(CommandError::Other(
            "Enter a folder name without slashes.".into(),
        ));
    }
    let dest: PathBuf = Path::new(&parent).join(&name);
    if dest.exists() {
        return Err(CommandError::Other(format!(
            "{} already exists.",
            dest.display()
        )));
    }
    let git = config.git();
    let subs = &config.settings().git.submodules;
    let submodules = subs.follow.then_some(subs.recursive);
    let askpass = askpass.inner().clone();
    blocking(move || {
        // Private repositories may ask for credentials.
        let scope = crate::askpass::Scope::for_urls(true, [url.trim()]);
        let prompts = crate::askpass::Session::start(askpass, scope)?;
        let git = git.with_env(prompts.env());
        git.clone_repo(url.trim(), &dest, submodules, |line| {
            let _ = progress.send(line.to_owned());
        })?;
        Ok(dest.to_string_lossy().into_owned())
    })
    .await
}
