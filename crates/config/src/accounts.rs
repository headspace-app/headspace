//! Signed-in accounts (`accounts.json`): who and where, never the token (that is in the
//! system's password store, see headspace-secrets).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ConfigError;
use crate::atomic::write_atomic;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    Github,
    Gitlab,
    Bitbucket,
}

impl Provider {
    fn key(self) -> &'static str {
        match self {
            Provider::Github => "github",
            Provider::Gitlab => "gitlab",
            Provider::Bitbucket => "bitbucket",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// `<provider>:<host>:<login>`; also names the token in the password store.
    pub id: String,
    pub provider: Provider,
    /// `github.com`, `gitlab.com`, `bitbucket.org`, or a GitHub Enterprise or self-managed
    /// GitLab host.
    pub host: String,
    pub login: String,
    pub name: Option<String>,
    /// Bitbucket: the Atlassian account's email, which its API wants with the token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

impl Account {
    pub fn new(provider: Provider, host: &str, login: &str, name: Option<String>) -> Self {
        let host = host.trim().to_lowercase();
        Self {
            id: format!("{}:{host}:{login}", provider.key()),
            provider,
            host,
            login: login.to_owned(),
            name,
            email: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    pub accounts: Vec<Account>,
}

impl Accounts {
    /// Missing: no accounts. Damaged: the previous version, keeping a copy of the damaged
    /// file.
    pub fn load(path: &Path) -> Self {
        crate::atomic::read_json(path).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let text = serde_json::to_string_pretty(self)?;
        write_atomic(path, text.as_bytes()).map_err(|source| ConfigError::Write {
            path: path.to_owned(),
            source,
        })
    }

    /// Add or replace (same id).
    pub fn upsert(&mut self, account: Account) {
        match self.accounts.iter_mut().find(|a| a.id == account.id) {
            Some(a) => *a = account,
            None => self.accounts.push(account),
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<Account> {
        let i = self.accounts.iter().position(|a| a.id == id)?;
        Some(self.accounts.remove(i))
    }

    /// The first account for a host.
    pub fn for_host(&self, host: &str) -> Option<&Account> {
        self.accounts
            .iter()
            .find(|a| a.host.eq_ignore_ascii_case(host))
    }

    /// The account for git over HTTPS to `server` (no path): one for the server itself, or
    /// for a path on it (`corp.example/gitlab`).
    pub fn for_server(&self, server: &str) -> Option<&Account> {
        self.for_host(server).or_else(|| {
            self.accounts.iter().find(|a| {
                a.host
                    .split_once('/')
                    .is_some_and(|(s, _)| s.eq_ignore_ascii_case(server))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("accounts.json");
        assert_eq!(Accounts::load(&path), Accounts::default());
        let mut a = Accounts::default();
        a.upsert(Account::new(Provider::Github, "GitHub.com", "ann", None));
        a.upsert(Account::new(
            Provider::Github,
            "github.com",
            "ann",
            Some("Ann".into()),
        ));
        a.upsert(Account::new(
            Provider::Github,
            "git.example.com",
            "bob",
            None,
        ));
        let mut bb = Account::new(Provider::Bitbucket, "bitbucket.org", "cy", None);
        bb.email = Some("cy@example.com".into());
        a.upsert(bb);
        assert_eq!(a.accounts[2].id, "bitbucket:bitbucket.org:cy");
        assert_eq!(a.accounts.len(), 3);
        assert_eq!(a.accounts[0].id, "github:github.com:ann");
        assert_eq!(a.accounts[0].name.as_deref(), Some("Ann"));
        a.save(&path).unwrap();
        let loaded = Accounts::load(&path);
        assert_eq!(loaded, a);
        assert_eq!(loaded.for_host("GIT.example.com").unwrap().login, "bob");
        let mut b = loaded;
        assert!(b.remove("github:github.com:ann").is_some());
        assert!(b.remove("nope").is_none());
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(Accounts::load(&path), Accounts::default());
    }
}
