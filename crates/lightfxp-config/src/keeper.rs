// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeping the master password where the operating system keeps secrets, so
//! the vault unlocks without asking: Keychain on macOS, Credential Manager
//! on Windows, the Secret Service (GNOME Keyring, the KDE wallet) elsewhere.
//!
//! This is a convenience someone opts into. What it changes: anything that
//! runs as the same user while the system's store is unlocked can read the
//! master password. The vault file itself is no weaker for it.

use std::path::Path;
use std::sync::Mutex;

/// Why the master password could not be kept or fetched.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeeperError {
    /// There is no credential store to talk to on this system or session.
    #[error("the system has no credential store available: {0}")]
    Unavailable(String),
    /// The store refused.
    #[error("the system's credential store failed: {0}")]
    Failed(String),
}

/// Somewhere the master password of one vault can be left.
pub trait MasterPasswordKeeper: Send {
    /// The password left here, if any.
    fn fetch(&self) -> Result<Option<String>, KeeperError>;
    /// Leaves the password here, replacing any other.
    fn keep(&self, password: &str) -> Result<(), KeeperError>;
    /// Removes the password. Not an error if there was none.
    fn forget(&self) -> Result<(), KeeperError>;
}

/// The name a vault's master password goes under: one per data folder, so
/// that a portable installation and the per-user one do not share it.
#[must_use]
pub fn account_for(data_folder: &Path) -> String {
    let folder = std::fs::canonicalize(data_folder).unwrap_or_else(|_| data_folder.to_path_buf());
    format!("vault:{}", folder.display())
}

/// A keeper that lives in memory, for tests and for systems without a store.
#[derive(Debug, Default)]
pub struct MemoryKeeper {
    password: Mutex<Option<String>>,
    /// When set, every operation fails with this message.
    pub broken: Option<String>,
}

impl MemoryKeeper {
    /// A keeper whose every operation fails with this message, as on a
    /// system without a credential store.
    #[must_use]
    pub fn broken(message: &str) -> Self {
        Self {
            broken: Some(message.to_owned()),
            ..Self::default()
        }
    }

    fn check(&self) -> Result<std::sync::MutexGuard<'_, Option<String>>, KeeperError> {
        if let Some(message) = &self.broken {
            return Err(KeeperError::Unavailable(message.clone()));
        }
        self.password
            .lock()
            .map_err(|_| KeeperError::Failed("the keeper was poisoned".to_owned()))
    }
}

impl MasterPasswordKeeper for MemoryKeeper {
    fn fetch(&self) -> Result<Option<String>, KeeperError> {
        Ok(self.check()?.clone())
    }

    fn keep(&self, password: &str) -> Result<(), KeeperError> {
        *self.check()? = Some(password.to_owned());
        Ok(())
    }

    fn forget(&self) -> Result<(), KeeperError> {
        *self.check()? = None;
        Ok(())
    }
}

/// The operating system's credential store.
#[cfg(feature = "system-keyring")]
#[derive(Debug, Clone)]
pub struct SystemKeeper {
    account: String,
}

#[cfg(feature = "system-keyring")]
impl SystemKeeper {
    /// What the entries are filed under in the system's store.
    pub const SERVICE: &'static str = "LightFXP";

    /// The keeper for the vault of a data folder.
    #[must_use]
    pub fn for_folder(data_folder: &Path) -> Self {
        Self {
            account: account_for(data_folder),
        }
    }

    /// A keeper under a given account name.
    #[must_use]
    pub fn named(account: &str) -> Self {
        Self {
            account: account.to_owned(),
        }
    }

    fn entry(&self) -> Result<keyring::Entry, KeeperError> {
        keyring::Entry::new(Self::SERVICE, &self.account).map_err(|error| translate(&error))
    }
}

#[cfg(feature = "system-keyring")]
fn translate(error: &keyring::Error) -> KeeperError {
    match error {
        keyring::Error::NoDefaultStore | keyring::Error::NoStorageAccess(_) => {
            KeeperError::Unavailable(error.to_string())
        }
        other => KeeperError::Failed(other.to_string()),
    }
}

#[cfg(feature = "system-keyring")]
impl MasterPasswordKeeper for SystemKeeper {
    fn fetch(&self) -> Result<Option<String>, KeeperError> {
        match self.entry()?.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(translate(&error)),
        }
    }

    fn keep(&self, password: &str) -> Result<(), KeeperError> {
        self.entry()?
            .set_password(password)
            .map_err(|error| translate(&error))
    }

    fn forget(&self) -> Result<(), KeeperError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(translate(&error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_keeper_keeps_fetches_and_forgets() {
        let keeper = MemoryKeeper::default();
        assert_eq!(keeper.fetch().unwrap(), None);
        keeper.forget().unwrap();
        keeper.keep("one").unwrap();
        keeper.keep("two").unwrap();
        assert_eq!(keeper.fetch().unwrap().as_deref(), Some("two"));
        keeper.forget().unwrap();
        assert_eq!(keeper.fetch().unwrap(), None);
    }

    #[test]
    fn a_broken_keeper_says_so_every_time() {
        let keeper = MemoryKeeper {
            broken: Some("no session bus".to_owned()),
            ..MemoryKeeper::default()
        };
        let expected = KeeperError::Unavailable("no session bus".to_owned());
        assert_eq!(keeper.fetch().unwrap_err(), expected);
        assert_eq!(keeper.keep("x").unwrap_err(), expected);
        assert_eq!(keeper.forget().unwrap_err(), expected);
    }

    #[test]
    fn each_data_folder_has_its_own_account() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let (a, b) = (account_for(first.path()), account_for(second.path()));
        assert_ne!(a, b);
        assert!(a.starts_with("vault:/") || a.starts_with("vault:\\") || a.contains(':'));
        // The same folder reached another way is the same account.
        let roundabout = first.path().join("sub").join("..");
        std::fs::create_dir(first.path().join("sub")).unwrap();
        assert_eq!(account_for(&roundabout), a);
        // A folder that does not exist yet still gets a stable name.
        let missing = first.path().join("not-yet");
        assert_eq!(account_for(&missing), account_for(&missing));
    }

    /// Talks to the real credential store of this session, under a name of
    /// its own that it removes afterwards. Run by hand:
    /// `cargo test -p lightfxp-config --features system-keyring -- --ignored system_store`
    #[cfg(feature = "system-keyring")]
    #[test]
    #[ignore = "uses the credential store of the desktop session"]
    fn the_system_store_keeps_fetches_and_forgets() {
        let keeper = SystemKeeper::named(&format!("self-test:{}", std::process::id()));
        assert_eq!(keeper.fetch().unwrap(), None);
        keeper.keep("not-a-real-password").unwrap();
        assert_eq!(
            keeper.fetch().unwrap().as_deref(),
            Some("not-a-real-password")
        );
        keeper.keep("replaced").unwrap();
        assert_eq!(keeper.fetch().unwrap().as_deref(), Some("replaced"));
        keeper.forget().unwrap();
        assert_eq!(keeper.fetch().unwrap(), None);
        keeper.forget().unwrap();
    }
}
