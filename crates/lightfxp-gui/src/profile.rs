// SPDX-License-Identifier: GPL-3.0-or-later

//! What the application remembers between runs: preferences, sites, secrets.
//!
//! The interface edits these in memory and asks for them to be saved; with
//! no data folder (the demonstration, most tests) nothing touches the disk.

use lightfxp_config::vault::KdfParameters;
use lightfxp_config::{Settings, SiteBook, SiteEntry, StorageError, Store, Vault, VaultError};

/// Where the vault stands.
pub enum VaultState {
    /// None has been created yet.
    Absent,
    /// There is one and it has not been unlocked.
    Locked,
    /// Unlocked for this run.
    Open(Vault),
}

/// Preferences, sites and secrets, and where they are kept.
pub struct Profile {
    store: Option<Store>,
    /// The preferences.
    pub settings: Settings,
    /// The Site Manager's contents.
    pub book: SiteBook,
    /// Passwords and keys.
    pub vault: VaultState,
    /// How hard new vaults are to unlock; lowered by tests to stay quick.
    pub kdf: KdfParameters,
}

impl Profile {
    /// A profile that lives only in memory.
    #[must_use]
    pub fn in_memory() -> Self {
        Self {
            store: None,
            settings: Settings::new(),
            book: SiteBook::new(),
            vault: VaultState::Absent,
            kdf: KdfParameters::STANDARD,
        }
    }

    /// Reads the profile kept in a data folder. Missing files give a fresh
    /// profile; a file that cannot be understood is an error and is left alone.
    pub fn load(store: Store) -> Result<Self, StorageError> {
        Ok(Self {
            settings: store.load_settings()?,
            book: store.load_sites()?,
            vault: if store.has_vault() {
                VaultState::Locked
            } else {
                VaultState::Absent
            },
            store: Some(store),
            kdf: KdfParameters::STANDARD,
        })
    }

    /// The data folder, if anything is kept on disk.
    #[must_use]
    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// Writes the preferences.
    pub fn save_settings(&self) -> Result<(), StorageError> {
        self.store
            .as_ref()
            .map_or(Ok(()), |store| store.save_settings(&self.settings))
    }

    /// Writes the sites.
    pub fn save_sites(&self) -> Result<(), StorageError> {
        self.store
            .as_ref()
            .map_or(Ok(()), |store| store.save_sites(&self.book))
    }

    fn save_vault(&self) -> Result<(), StorageError> {
        match (&self.store, &self.vault) {
            (Some(store), VaultState::Open(vault)) => store.save_vault(vault),
            _ => Ok(()),
        }
    }

    /// Whether secrets can be read and stored right now.
    #[must_use]
    pub fn vault_is_open(&self) -> bool {
        matches!(self.vault, VaultState::Open(_))
    }

    /// Creates the vault, protected by a new master password.
    pub fn create_vault(&mut self, password: &str) -> Result<(), StorageError> {
        self.vault = VaultState::Open(Vault::create_with(password, self.kdf)?);
        self.save_vault()
    }

    /// Unlocks the vault with the master password.
    pub fn unlock(&mut self, password: &str) -> Result<(), StorageError> {
        let store = self
            .store
            .as_ref()
            .ok_or(StorageError::Vault(VaultError::Invalid(
                "there is no vault",
            )))?;
        self.vault = VaultState::Open(store.open_vault(password)?);
        Ok(())
    }

    /// Forgets the unlocked secrets until the master password is given again.
    pub fn lock(&mut self) {
        if self.vault_is_open() && self.store.as_ref().is_some_and(Store::has_vault) {
            self.vault = VaultState::Locked;
        }
    }

    /// Protects the open vault with another master password.
    pub fn change_master_password(&mut self, password: &str) -> Result<(), StorageError> {
        if let VaultState::Open(vault) = &mut self.vault {
            vault.change_password(password)?;
        }
        self.save_vault()
    }

    /// The stored password of a site, when the vault is open and has one.
    #[must_use]
    pub fn password_of(&self, site: &SiteEntry) -> Option<String> {
        match &self.vault {
            VaultState::Open(vault) => vault.get(&site.password_key()).map(str::to_owned),
            _ => None,
        }
    }

    /// Stores, or with an empty password forgets, the password of a site.
    /// Does nothing while the vault is not open.
    pub fn set_password(&mut self, site: &SiteEntry, password: &str) -> Result<(), StorageError> {
        let VaultState::Open(vault) = &mut self.vault else {
            return Ok(());
        };
        let key = site.password_key();
        if password.is_empty() {
            vault.remove(&key);
        } else if vault.get(&key) != Some(password) {
            vault.set(&key, password);
        } else {
            return Ok(());
        }
        self.save_vault()
    }

    /// Removes everything the vault holds about a site.
    pub fn forget_secrets(&mut self, site: &SiteEntry) -> Result<(), StorageError> {
        let VaultState::Open(vault) = &mut self.vault else {
            return Ok(());
        };
        if vault.remove_prefix(&site.secret_prefix()) > 0 {
            return self.save_vault();
        }
        Ok(())
    }

    /// Gives a copy of a site the secrets of the original.
    pub fn copy_secrets(&mut self, from: &SiteEntry, to: &SiteEntry) -> Result<(), StorageError> {
        let VaultState::Open(vault) = &mut self.vault else {
            return Ok(());
        };
        vault.copy_prefix(&from.secret_prefix(), &to.secret_prefix());
        self.save_vault()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUICK: KdfParameters = KdfParameters {
        memory_kib: 8192,
        passes: 1,
        lanes: 1,
    };

    fn on_disk() -> (tempfile::TempDir, Profile) {
        let folder = tempfile::tempdir().unwrap();
        let mut profile = Profile::load(Store::at(folder.path())).unwrap();
        profile.kdf = QUICK;
        (folder, profile)
    }

    #[test]
    fn a_fresh_folder_is_an_empty_profile_without_a_vault() {
        let (_folder, profile) = on_disk();
        assert!(profile.book.sites.is_empty());
        assert!(matches!(profile.vault, VaultState::Absent));
        assert!(!profile.vault_is_open());
    }

    #[test]
    fn passwords_survive_a_restart_only_behind_the_master_password() {
        let (folder, mut profile) = on_disk();
        let site = SiteEntry::named("site");
        profile.book.add_site(site.clone()).unwrap();
        profile.save_sites().unwrap();

        // Without a vault a password is not kept anywhere.
        profile.set_password(&site, "hunter2").unwrap();
        assert_eq!(profile.password_of(&site), None);

        profile.create_vault("master").unwrap();
        profile.set_password(&site, "hunter2").unwrap();
        assert_eq!(profile.password_of(&site).as_deref(), Some("hunter2"));

        let mut again = Profile::load(Store::at(folder.path())).unwrap();
        assert_eq!(again.book.sites.len(), 1);
        assert!(matches!(again.vault, VaultState::Locked));
        assert_eq!(again.password_of(&site), None, "locked");
        assert!(again.unlock("wrong").is_err());
        assert!(
            matches!(again.vault, VaultState::Locked),
            "a wrong password changes nothing"
        );
        again.unlock("master").unwrap();
        assert_eq!(again.password_of(&site).as_deref(), Some("hunter2"));

        again.lock();
        assert_eq!(again.password_of(&site), None);
    }

    #[test]
    fn an_empty_password_forgets_the_stored_one() {
        let (_folder, mut profile) = on_disk();
        let site = SiteEntry::named("site");
        profile.create_vault("master").unwrap();
        profile.set_password(&site, "hunter2").unwrap();
        profile.set_password(&site, "").unwrap();
        assert_eq!(profile.password_of(&site), None);
    }

    #[test]
    fn secrets_follow_a_site_when_it_is_copied_and_go_when_it_is_deleted() {
        let (_folder, mut profile) = on_disk();
        profile.create_vault("master").unwrap();
        let (original, copy) = (SiteEntry::named("a"), SiteEntry::named("b"));
        profile.set_password(&original, "hunter2").unwrap();
        profile.copy_secrets(&original, &copy).unwrap();
        assert_eq!(profile.password_of(&copy).as_deref(), Some("hunter2"));
        profile.forget_secrets(&original).unwrap();
        assert_eq!(profile.password_of(&original), None);
        assert_eq!(profile.password_of(&copy).as_deref(), Some("hunter2"));
    }

    #[test]
    fn changing_the_master_password() {
        let (folder, mut profile) = on_disk();
        let site = SiteEntry::named("site");
        profile.create_vault("old").unwrap();
        profile.set_password(&site, "hunter2").unwrap();
        profile.change_master_password("new").unwrap();

        let mut again = Profile::load(Store::at(folder.path())).unwrap();
        assert!(again.unlock("old").is_err());
        again.unlock("new").unwrap();
        assert_eq!(again.password_of(&site).as_deref(), Some("hunter2"));
    }

    #[test]
    fn in_memory_nothing_is_written_and_the_vault_still_works() {
        let mut profile = Profile::in_memory();
        profile.kdf = QUICK;
        profile.save_settings().unwrap();
        profile.save_sites().unwrap();
        let site = SiteEntry::named("site");
        profile.create_vault("master").unwrap();
        profile.set_password(&site, "hunter2").unwrap();
        assert_eq!(profile.password_of(&site).as_deref(), Some("hunter2"));
        profile.lock();
        assert!(
            profile.vault_is_open(),
            "with nothing on disk there is nothing to unlock from"
        );
        assert!(profile.store().is_none());
    }
}
