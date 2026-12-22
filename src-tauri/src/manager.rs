//! The Repository Manager: a repository's summary (with its README as HTML) and statistics
//! without opening it in a tab, finding repositories in a folder, the status badges of the
//! repository list, and git identities (the global one in Preferences, and a repository's
//! own).

use std::path::PathBuf;

use headspace_git::{Repository, Statistics, cli::Git};
use headspace_hosting::{Service, parse_remote};
use serde::Serialize;
use tauri::State;

use crate::commands::{CmdResult, CommandError, blocking};
use crate::config::AppConfig;
use crate::markdown;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteLink {
    pub name: String,
    pub url: String,
    /// The repository's web page, when the remote is on a known kind of host.
    pub web_url: Option<String>,
    /// The Issues and Pull Requests pages, on GitHub, GitLab and Bitbucket.
    pub issues_url: Option<String>,
    pub pulls_url: Option<String>,
    /// Where files at HEAD are shown, for links in the README.
    #[serde(skip)]
    files_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoSummary {
    pub path: PathBuf,
    pub name: String,
    pub branch: Option<String>,
    pub detached: bool,
    pub changed_files: usize,
    pub size: u64,
    pub commits: usize,
    pub first_commit: Option<i64>,
    pub last_commit: Option<i64>,
    pub remotes: Vec<RemoteLink>,
    pub readme_name: Option<String>,
    /// The README as safe HTML (see `markdown`); plain text files are shown preformatted.
    pub readme_html: Option<String>,
}

#[tauri::command]
pub async fn repo_summary(config: State<'_, AppConfig>, path: String) -> CmdResult<RepoSummary> {
    let git = config.git();
    blocking(move || {
        let s = Repository::open(std::path::Path::new(&path))?.summary(&git)?;
        let remotes: Vec<RemoteLink> = s
            .remotes
            .into_iter()
            .map(|(name, url)| {
                let hosted = parse_remote(&url);
                let web_url = hosted.as_ref().map(|r| r.web_url());
                let paths = hosted
                    .as_ref()
                    .and_then(|r| Service::for_host(&r.host))
                    .zip(web_url.as_ref())
                    .map(|(s, w)| {
                        let (i, p, f) = s.web_paths();
                        (format!("{w}{i}"), format!("{w}{p}"), format!("{w}{f}"))
                    });
                let (issues_url, pulls_url, files_url) = match paths {
                    Some((i, p, f)) => (Some(i), Some(p), Some(f)),
                    None => (None, None, None),
                };
                RemoteLink {
                    web_url,
                    issues_url,
                    pulls_url,
                    files_url,
                    name,
                    url,
                }
            })
            .collect();
        // Relative links in the README point at files on the web page of `origin`.
        let base = remotes.iter().find_map(|r| r.files_url.clone());
        let readme_html = s.readme.as_ref().map(|(name, text)| {
            let lower = name.to_lowercase();
            if lower.ends_with(".md") || lower.ends_with(".markdown") {
                markdown::render(text, base.as_deref())
            } else {
                format!("<pre>{}</pre>", markdown::escape(text))
            }
        });
        Ok(RepoSummary {
            path: s.path,
            name: s.name,
            branch: s.branch,
            detached: s.detached,
            changed_files: s.changed_files,
            size: s.size,
            commits: s.commits,
            first_commit: s.first_commit,
            last_commit: s.last_commit,
            remotes,
            readme_name: s.readme.map(|(n, _)| n),
            readme_html,
        })
    })
    .await
}

#[tauri::command]
pub async fn repo_statistics(path: String) -> CmdResult<Statistics> {
    blocking(move || {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Ok(Repository::open(std::path::Path::new(&path))?.statistics(now)?)
    })
    .await
}

/// Repositories under `dir` (four folders deep).
#[tauri::command]
pub async fn repos_scan(dir: String) -> CmdResult<Vec<String>> {
    blocking(move || {
        let dir = PathBuf::from(dir);
        if !dir.is_dir() {
            return Err(CommandError::Other(format!(
                "{} is not a folder.",
                dir.display()
            )));
        }
        Ok(headspace_git::find_repositories(&dir, 4)
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect())
    })
    .await
}

#[derive(Serialize)]
pub struct Identity {
    pub name: String,
    pub email: String,
}

fn git(config: &AppConfig) -> (Git, PathBuf) {
    // --global doesn't depend on the folder; any existing one will do.
    (
        Git::new(config.settings().git.executable.as_deref()),
        std::env::temp_dir(),
    )
}

/// `user.name` and `user.email` from the global git config (empty when unset).
#[tauri::command]
pub async fn git_identity(config: State<'_, AppConfig>) -> CmdResult<Identity> {
    let (g, dir) = git(&config);
    blocking(move || {
        let get = |key: &str| {
            g.run(&dir, &["config", "--global", "--get", key], None)
                .map(|v| v.trim().to_owned())
                .unwrap_or_default()
        };
        Ok(Identity {
            name: get("user.name"),
            email: get("user.email"),
        })
    })
    .await
}

/// Set (or, when empty, remove) `user.name` and `user.email` in the global git config.
#[tauri::command]
pub async fn git_set_identity(
    config: State<'_, AppConfig>,
    name: String,
    email: String,
) -> CmdResult {
    let (g, dir) = git(&config);
    blocking(move || {
        for (key, value) in [("user.name", name.trim()), ("user.email", email.trim())] {
            if value.is_empty() {
                // Exit status 5: it wasn't set.
                let _ = g.run(&dir, &["config", "--global", "--unset", key], None);
            } else {
                g.run(&dir, &["config", "--global", key, value], None)?;
            }
        }
        Ok(())
    })
    .await
}

/// A repository's own `user.name` and `user.email` (its local config; empty when unset), and
/// the global ones it otherwise uses.
#[derive(Serialize)]
pub struct RepoIdentity {
    pub name: String,
    pub email: String,
    pub global: Identity,
}

#[tauri::command]
pub async fn repo_identity(config: State<'_, AppConfig>, path: String) -> CmdResult<RepoIdentity> {
    let (g, tmp) = git(&config);
    blocking(move || {
        let dir = PathBuf::from(&path);
        let get = |scope: &str, key: &str, at: &std::path::Path| {
            g.run(at, &["config", scope, "--get", key], None)
                .map(|v| v.trim().to_owned())
                .unwrap_or_default()
        };
        Ok(RepoIdentity {
            name: get("--local", "user.name", &dir),
            email: get("--local", "user.email", &dir),
            global: Identity {
                name: get("--global", "user.name", &tmp),
                email: get("--global", "user.email", &tmp),
            },
        })
    })
    .await
}

/// Set (or, when empty, remove) a repository's own `user.name` and `user.email`.
#[tauri::command]
pub async fn repo_set_identity(
    config: State<'_, AppConfig>,
    path: String,
    name: String,
    email: String,
) -> CmdResult {
    let (g, _) = git(&config);
    blocking(move || {
        let dir = PathBuf::from(&path);
        for (key, value) in [("user.name", name.trim()), ("user.email", email.trim())] {
            if value.is_empty() {
                let _ = g.run(&dir, &["config", "--local", "--unset", key], None);
            } else {
                g.run(&dir, &["config", "--local", key, value], None)?;
            }
        }
        Ok(())
    })
    .await
}

/// A repository's state for the badges in the repository list.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoBadge {
    pub path: String,
    /// The folder is gone or no longer a repository.
    pub missing: bool,
    pub branch: Option<String>,
    pub detached: bool,
    pub ahead: usize,
    pub behind: usize,
    /// Changed files in the working copy and index.
    pub changes: usize,
    /// A merge, rebase or the like is in progress.
    pub busy: bool,
}

fn badge(path: String) -> RepoBadge {
    let mut b = RepoBadge {
        path,
        missing: true,
        branch: None,
        detached: false,
        ahead: 0,
        behind: 0,
        changes: 0,
        busy: false,
    };
    let Ok(repo) = Repository::open(std::path::Path::new(&b.path)) else {
        return b;
    };
    let Ok(info) = repo.info() else { return b };
    b.missing = false;
    b.branch = info.head.branch;
    b.detached = info.head.detached;
    b.ahead = info.head.ahead;
    b.behind = info.head.behind;
    b.busy = info.state != "clean";
    b.changes = repo.change_count().unwrap_or(0);
    b
}

/// Badges for the repositories in the list (several read at a time).
#[tauri::command]
pub async fn repos_status(paths: Vec<String>) -> CmdResult<Vec<RepoBadge>> {
    blocking(move || {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        let chunk = paths.len().div_ceil(threads).max(1);
        let out = std::thread::scope(|s| {
            let handles: Vec<_> = paths
                .chunks(chunk)
                .map(|c| s.spawn(move || c.iter().cloned().map(badge).collect::<Vec<_>>()))
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        });
        Ok(out)
    })
    .await
}

/// Create a repository (`git init`) in `path`, making the folder if needed.
#[tauri::command]
pub async fn repo_init(config: State<'_, AppConfig>, path: String) -> CmdResult {
    let g = Git::new(config.settings().git.executable.as_deref());
    blocking(move || {
        let dir = PathBuf::from(&path);
        if dir.join(".git").exists() {
            return Err(CommandError::Other(format!(
                "{} is already a Git repository.",
                dir.display()
            )));
        }
        std::fs::create_dir_all(&dir)
            .map_err(|e| CommandError::Other(format!("Could not create {}: {e}", dir.display())))?;
        g.run(&dir, &["init"], None)?;
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::badge;
    use std::process::Command;

    #[test]
    fn badges_show_changes_and_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let git = |args: &[&str]| {
            assert!(
                Command::new("git")
                    .args(args)
                    .current_dir(d)
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(d.join("a.txt"), "a\n").unwrap();
        std::fs::write(d.join("b.txt"), "b\n").unwrap();
        let b = badge(d.to_string_lossy().into_owned());
        assert!(!b.missing);
        assert_eq!(
            (b.branch.as_deref(), b.changes, b.ahead, b.busy),
            (Some("main"), 2, 0, false)
        );

        let gone = badge(d.join("nope").to_string_lossy().into_owned());
        assert!(gone.missing);
    }
}
