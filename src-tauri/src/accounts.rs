//! Accounts on hosting services: the list (`accounts.json`), their tokens (the system's
//! password store), signing in with the browser (GitHub's device flow) or a token, and a
//! GitHub client for a repository's remote.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use headspace_config::{Account, Accounts, Paths, Provider};
use headspace_hosting::{
    DeviceCode, GITHUB_CLIENT_ID, GitHub, HostingError, RemoteRepo, api_base, device_start,
    device_wait, parse_remote, web_base,
};
use headspace_secrets::{SecretStore, SystemStore, token_key};
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::State;

use crate::commands::{CmdResult, CommandError, blocking};
use crate::repo::Repos;

pub struct Hosting {
    paths: Option<Paths>,
    accounts: RwLock<Accounts>,
    store: Arc<dyn SecretStore>,
    /// Tokens read this session, so the password store is asked once.
    tokens: Mutex<HashMap<String, String>>,
    /// Set to stop the browser sign-in in progress.
    sign_in: Mutex<Option<Arc<AtomicBool>>>,
}

impl Hosting {
    pub fn load() -> Self {
        let paths = Paths::resolve();
        let accounts = paths
            .as_ref()
            .map(|p| Accounts::load(&p.accounts()))
            .unwrap_or_default();
        Self {
            paths,
            accounts: RwLock::new(accounts),
            store: Arc::new(SystemStore),
            tokens: Mutex::default(),
            sign_in: Mutex::default(),
        }
    }

    fn save(&self) -> CmdResult {
        if let Some(p) = &self.paths {
            self.accounts
                .read()
                .save(&p.accounts())
                .map_err(|e| CommandError::Other(e.to_string()))?;
        }
        Ok(())
    }

    async fn token(&self, account: &Account) -> CmdResult<String> {
        if let Some(t) = self.tokens.lock().get(&account.id) {
            return Ok(t.clone());
        }
        let store = self.store.clone();
        let key = token_key(&account.id);
        let token = blocking(move || {
            store
                .get(&key)
                .map_err(|e| CommandError::Other(e.to_string()))
        })
        .await?
        .ok_or_else(|| {
            CommandError::Other(format!(
                "The token for {} on {} is missing. Sign in again in Settings → Accounts.",
                account.login, account.host
            ))
        })?;
        self.tokens.lock().insert(account.id.clone(), token.clone());
        Ok(token)
    }

    /// The login and token for git over HTTPS to `host` (blocking: may read the password
    /// store). `None` without an account, or when its token can't be read.
    pub(crate) fn credentials(&self, host: &str) -> Option<(String, String)> {
        let account = self.accounts.read().for_host(host).cloned()?;
        if let Some(t) = self.tokens.lock().get(&account.id) {
            return Some((account.login, t.clone()));
        }
        let token = self.store.get(&token_key(&account.id)).ok()??;
        self.tokens.lock().insert(account.id.clone(), token.clone());
        Some((account.login, token))
    }

    /// Check the token, then remember the account and its token.
    async fn add(&self, host: &str, token: String) -> CmdResult<Account> {
        let user = GitHub::new(&api_base(host), &token)?.user().await?;
        let account = Account::new(Provider::Github, host, &user.login, user.name);
        let store = self.store.clone();
        let key = token_key(&account.id);
        let secret = token.clone();
        blocking(move || {
            store
                .set(&key, &secret)
                .map_err(|e| CommandError::Other(e.to_string()))
        })
        .await?;
        self.tokens.lock().insert(account.id.clone(), token);
        self.accounts.write().upsert(account.clone());
        self.save()?;
        Ok(account)
    }

    /// A client for the account signed in on `host`.
    pub(crate) async fn client(&self, host: &str) -> CmdResult<(GitHub, Account)> {
        let account = self
            .accounts
            .read()
            .for_host(host)
            .cloned()
            .ok_or_else(|| {
                CommandError::Other(format!(
                    "Sign in to {host} in Settings → Accounts to see pull requests."
                ))
            })?;
        let token = self.token(&account).await?;
        Ok((GitHub::new(&api_base(host), &token)?, account))
    }

    /// A 401: the token was revoked or expired. Forget the cached copy so a new sign-in is
    /// picked up.
    pub(crate) fn rejected(&self, account: &Account) {
        self.tokens.lock().remove(&account.id);
    }
}

/// `github.com`, `https://git.example.com/` → the bare, lowercase host.
fn clean_host(host: &str) -> CmdResult<String> {
    let h = host.trim();
    let h = h
        .strip_prefix("https://")
        .or_else(|| h.strip_prefix("http://"))
        .unwrap_or(h);
    let h = h.split('/').next().unwrap_or_default().to_lowercase();
    if h.is_empty()
        || !h
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c))
    {
        return Err(CommandError::Other(format!("Not a server name: {host}")));
    }
    Ok(h)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountList {
    accounts: Vec<Account>,
    /// Browser sign-in is set up in this build (github.com only).
    browser_sign_in: bool,
}

#[tauri::command]
pub fn accounts_list(hosting: State<'_, Hosting>) -> AccountList {
    AccountList {
        accounts: hosting.accounts.read().accounts.clone(),
        browser_sign_in: !GITHUB_CLIENT_ID.is_empty(),
    }
}

#[tauri::command]
pub async fn account_add_token(
    hosting: State<'_, Hosting>,
    host: String,
    token: String,
) -> CmdResult<Account> {
    let host = clean_host(&host)?;
    hosting.add(&host, token.trim().to_owned()).await
}

/// Start signing in on github.com: a code for the user to enter there.
#[tauri::command]
pub async fn account_sign_in_start() -> CmdResult<DeviceCode> {
    Ok(device_start(&web_base("github.com"), GITHUB_CLIENT_ID).await?)
}

/// Wait for the user to approve the code, then remember the account.
#[tauri::command]
pub async fn account_sign_in_finish(
    hosting: State<'_, Hosting>,
    code: DeviceCode,
) -> CmdResult<Account> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some(old) = hosting.sign_in.lock().replace(cancel.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    let result = device_wait(&web_base("github.com"), GITHUB_CLIENT_ID, &code, &cancel).await;
    hosting.sign_in.lock().take_if(|c| Arc::ptr_eq(c, &cancel));
    hosting.add("github.com", result?).await
}

#[tauri::command]
pub fn account_sign_in_cancel(hosting: State<'_, Hosting>) {
    if let Some(c) = hosting.sign_in.lock().take() {
        c.store(true, Ordering::Relaxed);
    }
}

/// Forget an account and delete its token.
#[tauri::command]
pub async fn account_remove(hosting: State<'_, Hosting>, id: String) -> CmdResult {
    hosting.tokens.lock().remove(&id);
    let store = hosting.store.clone();
    let key = token_key(&id);
    blocking(move || {
        store
            .delete(&key)
            .map_err(|e| CommandError::Other(e.to_string()))
    })
    .await?;
    hosting.accounts.write().remove(&id);
    hosting.save()
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HostedRemote {
    /// The git remote's name (`origin`).
    pub remote: String,
    pub repo: RemoteRepo,
    pub web_url: String,
    /// GitHub: github.com, or a host with an account (GitHub Enterprise).
    pub github: bool,
    pub account: Option<Account>,
}

/// The repository's remotes that are on a hosting service, `origin` first.
pub(crate) fn hosted_remotes(
    repos: &Repos,
    hosting: &Hosting,
    id: u32,
) -> CmdResult<Vec<HostedRemote>> {
    let urls = repos.get(id)?.repo.lock().remote_urls()?;
    let accounts = hosting.accounts.read();
    let mut out: Vec<HostedRemote> = urls
        .into_iter()
        .filter_map(|(remote, url)| {
            let repo = parse_remote(&url)?;
            let account = accounts.for_host(&repo.host).cloned();
            Some(HostedRemote {
                github: repo.host == "github.com" || account.is_some(),
                web_url: repo.web_url(),
                remote,
                repo,
                account,
            })
        })
        .collect();
    out.sort_by_key(|r| (r.remote != "origin", r.remote != "upstream"));
    Ok(out)
}

#[tauri::command]
pub fn repo_hosted_remotes(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
) -> CmdResult<Vec<HostedRemote>> {
    hosted_remotes(&repos, &hosting, id)
}

/// The hosted repository behind a remote, and a client for it.
pub(crate) async fn remote_client(
    repos: &Repos,
    hosting: &Hosting,
    id: u32,
    remote: &str,
) -> CmdResult<(GitHub, Account, RemoteRepo)> {
    let r = hosted_remotes(repos, hosting, id)?
        .into_iter()
        .find(|r| r.remote == remote)
        .ok_or_else(|| {
            CommandError::Other(format!("The remote {remote} is not a GitHub repository."))
        })?;
    let (client, account) = hosting.client(&r.repo.host).await?;
    Ok((client, account, r.repo))
}

/// Map a hosting error, dropping a rejected token from the cache.
pub(crate) fn hosting_error(hosting: &Hosting, account: &Account, e: HostingError) -> CommandError {
    if matches!(e, HostingError::Auth) {
        hosting.rejected(account);
    }
    e.into()
}

#[cfg(test)]
mod tests {
    use super::clean_host;

    #[test]
    fn cleans_host_names() {
        assert_eq!(clean_host(" GitHub.com ").unwrap(), "github.com");
        assert_eq!(
            clean_host("https://git.corp.example/").unwrap(),
            "git.corp.example"
        );
        assert_eq!(
            clean_host("http://git.corp.example:8443/x").unwrap(),
            "git.corp.example:8443"
        );
        assert!(clean_host("").is_err());
        assert!(clean_host("a b").is_err());
        assert!(clean_host("evil.com@x").is_err());
    }
}
