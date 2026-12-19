//! Account tokens. They live in the system's password store (the macOS Keychain, Windows
//! Credential Manager or the Secret Service on Linux), never in Headspace's own files.

use std::collections::HashMap;

use parking_lot::Mutex;

/// The store's "service" name; entries show up under it in Keychain Access and the like.
pub const SERVICE: &str = "Headspace";

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct SecretError(String);

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError>;
    /// Removing a missing entry is not an error.
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}

/// Key for an account's API token.
pub fn token_key(account_id: &str) -> String {
    format!("token:{account_id}")
}

/// The system's password store.
#[derive(Default)]
pub struct SystemStore;

fn store_error(e: keyring::Error) -> SecretError {
    SecretError(format!("the system password store failed: {e}"))
}

impl SystemStore {
    fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(SERVICE, key).map_err(store_error)
    }
}

impl SecretStore for SystemStore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        match Self::entry(key)?.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(store_error(e)),
        }
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        Self::entry(key)?.set_password(secret).map_err(store_error)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match Self::entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(store_error(e)),
        }
    }
}

/// In memory only (tests, and when no password store is available).
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        Ok(self.0.lock().get(key).cloned())
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        self.0.lock().insert(key.to_owned(), secret.to_owned());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.0.lock().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trip() {
        let s = MemoryStore::default();
        let k = token_key("github:github.com:me");
        assert_eq!(k, "token:github:github.com:me");
        assert_eq!(s.get(&k).unwrap(), None);
        s.set(&k, "t0ken").unwrap();
        assert_eq!(s.get(&k).unwrap().as_deref(), Some("t0ken"));
        s.delete(&k).unwrap();
        s.delete(&k).unwrap();
        assert_eq!(s.get(&k).unwrap(), None);
    }
}
