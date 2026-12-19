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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// `github:<host>:<login>`; also names the token in the password store.
    pub id: String,
    pub provider: Provider,
    /// `github.com`, or a GitHub Enterprise host.
    pub host: String,
    pub login: String,
    pub name: Option<String>,
}

impl Account {
    pub fn new(provider: Provider, host: &str, login: &str, name: Option<String>) -> Self {
        let host = host.trim().to_lowercase();
        Self {
            id: format!("github:{host}:{login}"),
            provider,
            host,
            login: login.to_owned(),
            name,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    pub accounts: Vec<Account>,
}

impl Accounts {
    /// Missing or unreadable: no accounts (they can sign in again).
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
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
        assert_eq!(a.accounts.len(), 2);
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
