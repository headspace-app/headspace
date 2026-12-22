//! Branch, remote, merge/rebase, conflict and tag commands. Network operations stream git's
//! progress over a channel, can be cancelled, and forward credential prompts to the UI.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use headspace_git::cli::{Git, Outcome};
use headspace_git::{
    ConflictSides, MergeMode, Operation, Progress, PullMode, PullSource, PushOptions,
};
use headspace_hosting::Service;
use tauri::State;
use tauri::ipc::Channel;

use crate::accounts::{Hosting, hosted_remotes};
use crate::askpass::{self, Askpass};
use crate::commands::{CmdResult, CommandError, blocking};
use crate::config::AppConfig;
use crate::repo::{Repos, Session};
use crate::working::context;

/// Fetch all remotes in the background (automatic fetch): no progress, no prompts (only
/// signed-in accounts answer), and not cancellable from the toolbar.
#[tauri::command]
pub async fn repo_fetch_quietly(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    let session = repos.get(id)?;
    let askpass = askpass.inner().clone();
    blocking(move || {
        let prompts = askpass::Session::start(askpass, scope_of(&session, false))?;
        let git = git.with_env(prompts.env());
        git.fetch(
            &dir,
            None,
            false,
            false,
            Progress {
                line: &mut |_| {},
                started: &mut |_| {},
            },
        )?;
        Ok(())
    })
    .await
}

/// Who may answer an operation's credential prompts: the accounts of the servers the
/// repository's remotes and submodules are on.
fn scope_of(session: &Session, interactive: bool) -> askpass::Scope {
    let urls = session.repo.lock().connection_urls();
    askpass::Scope::for_urls(interactive, urls.iter().map(String::as_str))
}

/// Run a network operation: credential prompts go to the UI, progress lines to `progress`,
/// and the running git is kept on the session so `repo_cancel` can stop it.
pub(crate) async fn network<T: Send + 'static>(
    repos: &Repos,
    config: &AppConfig,
    askpass: &Arc<Askpass>,
    id: u32,
    progress: Channel<String>,
    f: impl FnOnce(&Git, &Path, Progress) -> headspace_git::Result<T> + Send + 'static,
) -> CmdResult<T> {
    let (dir, git) = context(repos, config, id)?;
    let session = repos.get(id)?;
    let askpass = askpass.clone();
    static NEXT_OPERATION: AtomicU64 = AtomicU64::new(1);
    let op = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
    blocking(move || {
        let scope = scope_of(&session, true);
        let prompts = askpass::Session::start(askpass.clone(), scope.clone())?;
        let git = git.with_env(prompts.env());
        let mut line = |l: &str| {
            let _ = progress.send(l.to_owned());
        };
        let s = session.clone();
        // An operation may run git several times (fetch, then merge): the latest is the one
        // to cancel. Other operations on the repository keep their own.
        let mut started = move |r| {
            s.running.lock().insert(op, r);
        };
        let result = f(
            &git,
            &dir,
            Progress {
                line: &mut line,
                started: &mut started,
            },
        );
        session.running.lock().remove(&op);
        drop(prompts);
        match result {
            Ok(v) => Ok(v),
            Err(e) if askpass::is_sign_in_failure(&e.to_string()) => {
                let refused = askpass.sign_in_failed(&scope);
                if refused.is_empty() {
                    return Err(e.into());
                }
                Err(CommandError::Other(format!(
                    "{e}\n\nThe token of your account for {} was refused (revoked or expired?). Sign in again in Settings → Accounts; until then you'll be asked for a password.",
                    refused.join(", ")
                )))
            }
            Err(e) => Err(e.into()),
        }
    })
    .await
}

/// Run a local operation with the repository's working directory.
pub(crate) async fn local<T: Send + 'static>(
    repos: &Repos,
    config: &AppConfig,
    id: u32,
    f: impl FnOnce(&Git, &Path) -> headspace_git::Result<T> + Send + 'static,
) -> CmdResult<T> {
    let (dir, git) = context(repos, config, id)?;
    blocking(move || Ok(f(&git, &dir)?)).await
}

/// The operation in progress (merge, rebase, …), if any.
async fn state(repos: &Repos, id: u32) -> CmdResult<String> {
    let s = repos.get(id)?;
    let op = blocking(move || Ok(s.repo.lock().operation()?)).await?;
    op.map(|o| o.state.to_owned()).ok_or_else(|| {
        CommandError::Other("No merge, rebase or cherry-pick is in progress.".into())
    })
}

// ---- Network

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn repo_fetch(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    remote: Option<String>,
    prune: bool,
    tags: bool,
    progress: Channel<String>,
) -> CmdResult {
    network(&repos, &config, &askpass, id, progress, move |g, d, p| {
        g.fetch(d, remote.as_deref(), prune, tags, p)
    })
    .await
}

/// Check out a pull request (see `Git::checkout_pull`): `head`, a branch of `remote`'s own
/// repository; otherwise fetched the service's way (GitHub's `refs/pull/<n>/head`, GitLab's
/// `refs/merge-requests/<n>/head`, or the fork's branch on Bitbucket: `head_repo` and
/// `head_ref`). False: the existing local branch has commits of its own and was not updated.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn repo_checkout_pull_request(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    number: u64,
    head: Option<String>,
    head_repo: Option<String>,
    head_ref: Option<String>,
    branch: String,
    progress: Channel<String>,
) -> CmdResult<bool> {
    let hosted = hosted_remotes(&repos, &hosting, id)
        .await?
        .into_iter()
        .find(|r| r.remote == remote);
    let (from, refname) = match hosted.as_ref().and_then(|r| r.service) {
        Some(Service::Bitbucket) if head.is_none() => {
            let (Some(repo), Some(r)) = (head_repo, head_ref) else {
                return Err(CommandError::Other(
                    "The pull request's fork is gone: its commits can't be fetched.".into(),
                ));
            };
            let host = hosted.map(|h| h.repo.host).unwrap_or_default();
            (
                format!("https://{host}/{repo}.git"),
                format!("refs/heads/{r}"),
            )
        }
        Some(Service::Gitlab) => (remote.clone(), format!("refs/merge-requests/{number}/head")),
        _ => (remote.clone(), format!("refs/pull/{number}/head")),
    };
    network(&repos, &config, &askpass, id, progress, move |g, d, p| {
        let source = match &head {
            Some(h) => PullSource::Branch {
                remote: &remote,
                head: h,
            },
            None => PullSource::Ref {
                from: &from,
                refname: &refname,
            },
        };
        g.checkout_pull(d, source, &branch, p)
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn repo_pull(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    remote: Option<String>,
    branch: Option<String>,
    mode: PullMode,
    autostash: bool,
    progress: Channel<String>,
) -> CmdResult<Outcome> {
    network(&repos, &config, &askpass, id, progress, move |g, d, p| {
        let source = remote.as_deref().zip(branch.as_deref());
        g.pull(d, source, mode, autostash, p)
    })
    .await
}

#[tauri::command]
pub async fn repo_push(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    options: PushOptions,
    progress: Channel<String>,
) -> CmdResult {
    network(&repos, &config, &askpass, id, progress, move |g, d, p| {
        g.push(d, &options, p)
    })
    .await
}

/// Push full ref names (tags) to a remote, or delete refs there.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn repo_push_refs(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    remote: String,
    refs: Vec<String>,
    delete: bool,
    progress: Channel<String>,
) -> CmdResult {
    network(&repos, &config, &askpass, id, progress, move |g, d, p| {
        g.push_refs(d, &remote, &refs, delete, p)
    })
    .await
}

/// Stop the repository's running network operation.
#[tauri::command]
pub fn repo_cancel(repos: State<'_, Repos>, id: u32) -> CmdResult {
    let running: Vec<_> = repos.get(id)?.running.lock().drain().collect();
    for (_, r) in running {
        r.cancel();
    }
    Ok(())
}

// ---- Branches

#[tauri::command]
pub async fn repo_create_branch(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    name: String,
    start: Option<String>,
    checkout: bool,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.create_branch(d, name.trim(), start.as_deref(), checkout)
    })
    .await
}

#[tauri::command]
pub async fn repo_delete_branch(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    name: String,
    force: bool,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.delete_branch(d, &name, force)
    })
    .await
}

/// Fast-forward `branch` to `onto` (checked out or not).
#[tauri::command]
pub async fn repo_fast_forward_branch(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    branch: String,
    onto: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.fast_forward_branch(d, &branch, &onto)
    })
    .await
}

#[tauri::command]
pub async fn repo_rename_branch(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    old: String,
    new: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.rename_branch(d, &old, new.trim())
    })
    .await
}

#[tauri::command]
pub async fn repo_set_upstream(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    branch: String,
    upstream: Option<String>,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.set_upstream(d, &branch, upstream.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn repo_switch_detached(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    rev: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| g.switch_detached(d, &rev)).await
}

/// Switch branches, carrying local changes across through the stash.
#[tauri::command]
pub async fn repo_switch_stashing(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    branch: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.switch_stashing(d, &branch)
    })
    .await
}

// ---- Merge and rebase

#[tauri::command]
pub async fn repo_merge(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    rev: String,
    mode: MergeMode,
) -> CmdResult<Outcome> {
    local(&repos, &config, id, move |g, d| g.merge(d, &rev, mode)).await
}

#[tauri::command]
pub async fn repo_rebase(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    onto: String,
    autostash: bool,
    keep_merges: bool,
) -> CmdResult<Outcome> {
    local(&repos, &config, id, move |g, d| {
        g.rebase(d, &onto, autostash, keep_merges)
    })
    .await
}

#[tauri::command]
pub async fn repo_operation(repos: State<'_, Repos>, id: u32) -> CmdResult<Option<Operation>> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().operation()?)).await
}

#[tauri::command]
pub async fn repo_continue(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
) -> CmdResult<Outcome> {
    let state = state(&repos, id).await?;
    local(&repos, &config, id, move |g, d| {
        g.continue_operation(d, &state)
    })
    .await
}

#[tauri::command]
pub async fn repo_skip(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
) -> CmdResult<Outcome> {
    local(&repos, &config, id, move |g, d| g.skip_rebase_commit(d)).await
}

#[tauri::command]
pub async fn repo_abort(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
) -> CmdResult {
    let state = state(&repos, id).await?;
    local(&repos, &config, id, move |g, d| {
        g.abort_operation(d, &state)
    })
    .await
}

// ---- Conflicts

#[tauri::command]
pub async fn repo_conflict(
    repos: State<'_, Repos>,
    id: u32,
    path: String,
) -> CmdResult<ConflictSides> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().conflict_sides(&path)?)).await
}

/// One side's version of a conflicted file, as bytes (an error if that side deleted it).
#[tauri::command]
pub async fn repo_conflict_bytes(
    repos: State<'_, Repos>,
    id: u32,
    path: String,
    ours: bool,
) -> CmdResult<tauri::ipc::Response> {
    let s = repos.get(id)?;
    blocking(move || {
        let bytes = s.repo.lock().conflict_bytes(&path, ours)?;
        let bytes =
            bytes.ok_or_else(|| CommandError::Other(format!("That side deleted {path}.")))?;
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
}

/// Resolve a conflicted file keeping both versions; returns where theirs was saved.
#[tauri::command]
pub async fn repo_keep_both(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
) -> CmdResult<String> {
    local(&repos, &config, id, move |g, d| g.keep_both(d, &path)).await
}

/// Resolve a conflicted file with the contents of a file the user picked.
#[tauri::command]
pub async fn repo_resolve_with_file(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    source: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.resolve_with_file(d, &path, std::path::Path::new(&source))
    })
    .await
}

/// Resolve a conflicted file with one side's version.
#[tauri::command]
pub async fn repo_take_side(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    ours: bool,
) -> CmdResult {
    let s = repos.get(id)?;
    let sides = {
        let p = path.clone();
        blocking(move || Ok(s.repo.lock().conflict_sides(&p)?)).await?
    };
    let side = if ours { sides.ours } else { sides.theirs };
    let has_file = side != headspace_git::SideChange::Deleted;
    local(&repos, &config, id, move |g, d| {
        g.take_side(d, &path, ours, has_file)
    })
    .await
}

#[tauri::command]
pub async fn repo_merge_tool(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| g.merge_tool(d, &path)).await
}

// ---- Tags

#[tauri::command]
pub async fn repo_create_tag(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    name: String,
    target: String,
    message: Option<String>,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.create_tag(d, name.trim(), &target, message.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn repo_delete_tag(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    name: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| g.delete_tag(d, &name)).await
}

// ---- Remotes

#[tauri::command]
pub async fn repo_add_remote(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    name: String,
    url: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.add_remote(d, name.trim(), url.trim())
    })
    .await
}

#[tauri::command]
pub async fn repo_edit_remote(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    name: String,
    new_name: String,
    url: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.edit_remote(d, &name, new_name.trim(), url.trim())
    })
    .await
}

#[tauri::command]
pub async fn repo_remove_remote(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    name: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| g.remove_remote(d, &name)).await
}

// ---- Terminal

/// Open the repository in the terminal app from Settings.
#[tauri::command]
pub async fn repo_open_terminal(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
) -> CmdResult {
    let s = repos.get(id)?;
    let dir: PathBuf = s.repo.lock().info()?.path;
    let app = config.settings().tools.terminal;
    blocking(move || {
        use crate::platform::{CURRENT, on_path, run, terminal};
        let env = std::env::var("TERMINAL").ok();
        let launch =
            terminal(CURRENT, &app, &dir, on_path, env.as_deref()).map_err(CommandError::Other)?;
        run(&[launch])
            .map_err(|e| CommandError::Other(format!("{e} Check the terminal app in Settings.")))
    })
    .await
}
