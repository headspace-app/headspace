//! Accounts on hosting services: the list (`accounts.json`), their tokens (the system's
//! password store), signing in with the browser (GitHub's device flow) or a token, and a
//! client (GitHub, GitLab or Bitbucket) for a repository's remote.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use headspace_config::{Account, Accounts, Paths, Provider};
use headspace_hosting::{
    Client, DeviceCode, GITHUB_CLIENT_ID, HostingError, RemoteRepo, Service, device_start,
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

    /// The user name and token for git over HTTPS to `host` (blocking: may read the password
    /// store). `None` without an account, or when its token can't be read.
    pub(crate) fn credentials(&self, host: &str) -> Option<(String, String)> {
        let account = self.accounts.read().for_server(host).cloned()?;
        let user = service_of(account.provider)
            .git_user()
            .map_or_else(|| account.login.clone(), str::to_owned);
        if let Some(t) = self.tokens.lock().get(&account.id) {
            return Some((user, t.clone()));
        }
        let token = self.store.get(&token_key(&account.id)).ok()??;
        self.tokens.lock().insert(account.id.clone(), token.clone());
        Some((user, token))
    }

    /// Check the token, then remember the account and its token.
    async fn add(
        &self,
        provider: Provider,
        host: &str,
        token: String,
        email: Option<String>,
    ) -> CmdResult<Account> {
        let service = service_of(provider);
        let user = Client::new(service, host, &token, email.as_deref(), None)?
            .user()
            .await?;
        let mut account = Account::new(provider, host, &user.login, user.name);
        account.email = email;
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
    pub(crate) async fn client(&self, host: &str) -> CmdResult<(Client, Account)> {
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
        let client = Client::new(
            service_of(account.provider),
            host,
            &token,
            account.email.as_deref(),
            None,
        )?;
        Ok((client, account))
    }

    /// A 401: the token was revoked or expired. Forget the cached copy so a new sign-in is
    /// picked up.
    pub(crate) fn rejected(&self, account: &Account) {
        self.tokens.lock().remove(&account.id);
    }
}

pub(crate) fn service_of(p: Provider) -> Service {
    match p {
        Provider::Github => Service::Github,
        Provider::Gitlab => Service::Gitlab,
        Provider::Bitbucket => Service::Bitbucket,
    }
}

/// `github.com`, `https://git.example.com:8443/` → the lowercase host, with a port other
/// than 443 (as [`headspace_hosting::parse_remote`] and the credential prompts name it).
fn clean_host(host: &str) -> CmdResult<String> {
    let h = host.trim();
    let h = h
        .strip_prefix("https://")
        .or_else(|| h.strip_prefix("http://"))
        .unwrap_or(h);
    // A server, and the path it's served under if not at the root (corp.example/gitlab).
    let (server, path) = h.split_once('/').unwrap_or((h, ""));
    let server = server.to_lowercase();
    // As remotes and git's prompts name it: the port only when it isn't https's own.
    let server = server
        .strip_suffix(":443")
        .map(str::to_owned)
        .unwrap_or(server);
    let path = path.trim_matches('/');
    if server.is_empty()
        || !server
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c))
        || !path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._~/".contains(c))
        || path.split('/').any(|s| s == "." || s == "..")
    {
        return Err(CommandError::Other(format!("Not a server name: {host}")));
    }
    Ok(if path.is_empty() {
        server
    } else {
        format!("{server}/{path}")
    })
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

/// Sign in with a token: GitHub or GitLab on any host, Bitbucket Cloud with the Atlassian
/// account's email.
#[tauri::command]
pub async fn account_add_token(
    hosting: State<'_, Hosting>,
    provider: Provider,
    host: String,
    token: String,
    email: Option<String>,
) -> CmdResult<Account> {
    let host = match provider {
        Provider::Bitbucket => "bitbucket.org".to_owned(),
        _ => clean_host(&host)?,
    };
    let email = email.map(|e| e.trim().to_owned()).filter(|e| !e.is_empty());
    if provider == Provider::Bitbucket && email.is_none() {
        return Err(CommandError::Other(
            "Bitbucket needs the email of your Atlassian account with the token.".into(),
        ));
    }
    hosting
        .add(provider, &host, token.trim().to_owned(), email)
        .await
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
    hosting
        .add(Provider::Github, "github.com", result?, None)
        .await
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
    /// The hosting service: a well-known host, or one with an account (GitHub Enterprise,
    /// self-managed GitLab). `None`: unknown.
    pub service: Option<Service>,
    pub account: Option<Account>,
}

/// A repository on a server that serves it under a path (an account for
/// `corp.example/gitlab`, a remote `https://corp.example/gitlab/group/app`): the path is part
/// of the host, not the owner. An ssh remote has no such path: the account for the server
/// is taken as it is.
fn on_account_path(repo: &mut RemoteRepo, accounts: &Accounts) {
    if accounts.for_host(&repo.host).is_some() {
        return;
    }
    let under = |a: &&Account| {
        a.host.split_once('/').and_then(|(server, path)| {
            (server == repo.host).then(|| repo.owner.strip_prefix(path)?.strip_prefix('/'))?
        })
    };
    if let Some((a, owner)) = accounts
        .accounts
        .iter()
        .find_map(|a| under(&a).map(|o| (a, o.to_owned())))
    {
        repo.host = a.host.clone();
        repo.owner = owner;
    } else if let Some(a) = accounts.for_server(&repo.host) {
        repo.host = a.host.clone();
    }
}

/// The repository's remotes that are on a hosting service, `origin` first.
pub(crate) async fn hosted_remotes(
    repos: &Repos,
    hosting: &Hosting,
    id: u32,
) -> CmdResult<Vec<HostedRemote>> {
    let s = repos.get(id)?;
    let urls = blocking(move || Ok(s.repo.lock().remote_urls()?)).await?;
    let accounts = hosting.accounts.read();
    let mut out: Vec<HostedRemote> = urls
        .into_iter()
        .filter_map(|(remote, url)| {
            let mut repo = parse_remote(&url)?;
            on_account_path(&mut repo, &accounts);
            let account = accounts.for_host(&repo.host).cloned();
            Some(HostedRemote {
                service: Service::for_host(&repo.host)
                    .or_else(|| account.as_ref().map(|a| service_of(a.provider))),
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
pub async fn repo_hosted_remotes(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
) -> CmdResult<Vec<HostedRemote>> {
    hosted_remotes(&repos, &hosting, id).await
}

/// The hosted repository behind a remote, and a client for it.
pub(crate) async fn remote_client(
    repos: &Repos,
    hosting: &Hosting,
    id: u32,
    remote: &str,
) -> CmdResult<(Client, Account, RemoteRepo)> {
    let r = hosted_remotes(repos, hosting, id)
        .await?
        .into_iter()
        .find(|r| r.remote == remote)
        .ok_or_else(|| {
            CommandError::Other(format!(
                "The remote {remote} is not on GitHub, GitLab or Bitbucket."
            ))
        })?;
    let (client, account) = hosting.client(&r.repo.host).await?;
    Ok((client, account, r.repo))
}

/// Map a hosting error, dropping a rejected token from the cache.
pub(crate) fn hosting_error(hosting: &Hosting, account: &Account, e: HostingError) -> CommandError {
    if matches!(e, HostingError::Auth(_)) {
        hosting.rejected(account);
    }
    e.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_under_a_path() {
        let accounts = Accounts {
            accounts: vec![Account::new(
                Provider::Gitlab,
                "corp.example/gitlab",
                "me",
                None,
            )],
        };
        let mut https = parse_remote("https://corp.example/gitlab/group/sub/app.git").unwrap();
        on_account_path(&mut https, &accounts);
        assert_eq!(
            (https.host.as_str(), https.owner.as_str()),
            ("corp.example/gitlab", "group/sub")
        );
        assert_eq!(https.web_url(), "https://corp.example/gitlab/group/sub/app");
        let mut ssh = parse_remote("git@corp.example:group/app.git").unwrap();
        on_account_path(&mut ssh, &accounts);
        assert_eq!(
            (ssh.host.as_str(), ssh.owner.as_str()),
            ("corp.example/gitlab", "group")
        );
        let mut other = parse_remote("https://github.com/o/r").unwrap();
        on_account_path(&mut other, &accounts);
        assert_eq!(other.host, "github.com");
    }

    #[test]
    fn cleans_host_names() {
        assert_eq!(clean_host(" GitHub.com ").unwrap(), "github.com");
        assert_eq!(
            clean_host("https://git.corp.example/").unwrap(),
            "git.corp.example"
        );
        assert_eq!(
            clean_host("http://git.corp.example:8443").unwrap(),
            "git.corp.example:8443"
        );
        // Served under a path.
        assert_eq!(
            clean_host("https://Corp.example:443/gitlab/").unwrap(),
            "corp.example/gitlab"
        );
        assert!(clean_host("corp.example/../x").is_err());
        assert!(clean_host("").is_err());
        assert!(clean_host("a b").is_err());
        assert!(clean_host("evil.com@x").is_err());
    }
}
