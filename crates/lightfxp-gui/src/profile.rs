// SPDX-License-Identifier: GPL-3.0-or-later

//! What the application remembers between runs: preferences, sites, secrets.
//!
//! The interface edits these in memory and asks for them to be saved; with
//! no data folder (the demonstration, most tests) nothing touches the disk.

use lightfxp_config::keeper::{KeeperError, MasterPasswordKeeper};
use lightfxp_config::vault::KdfParameters;
use lightfxp_config::{
    CommandBook, Settings, SiteBook, SiteEntry, StorageError, Store, Vault, VaultError,
};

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
    /// What is remembered from the last run.
    pub remembered: Remembered,
    /// The preferences.
    pub settings: Settings,
    /// The Site Manager's contents.
    pub book: SiteBook,
    /// The custom commands of the Commands menu.
    pub commands: CommandBook,
    /// Passwords and keys.
    pub vault: VaultState,
    /// How hard new vaults are to unlock; lowered by tests to stay quick.
    pub kdf: KdfParameters,
    /// Where the master password can be left so the vault unlocks by itself.
    keeper: Option<Box<dyn MasterPasswordKeeper>>,
}

/// What the application remembers from one run to the next that is not a
/// preference: where the person was. Kept in `remembered.toml`; losing it
/// loses nothing that matters, so a file that cannot be read is an empty one.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Remembered {
    /// The site connected to last: FlashFXP "Remember last used site in
    /// Site Manager".
    pub last_site: String,
    /// The folder of this computer shown last: FlashFXP "Use last working
    /// folder".
    pub local_folder: String,
    /// FlashFXP "Remember edit history": the files of sites edited
    /// lately, newest first, as the site's name and the file's path.
    pub edit_history: Vec<(String, String)>,
    /// FlashFXP "URL Clipboard Monitor: Use previous setting": whether the
    /// monitor was on when it was last turned on or off by hand.
    pub clipboard_monitor: Option<bool>,
    /// FlashFXP "Auto check for update every N days": when the last check
    /// was made, in seconds since 1970.
    pub last_update_check: Option<u64>,
}

impl Remembered {
    /// How many edited files are remembered.
    pub const HISTORY: usize = 30;

    /// Puts a file at the top of the edit history, once.
    pub fn edited(&mut self, site: &str, path: &str) {
        self.edit_history
            .retain(|(known_site, known_path)| known_site != site || known_path != path);
        self.edit_history
            .insert(0, (site.to_owned(), path.to_owned()));
        self.edit_history.truncate(Self::HISTORY);
    }
}

const REMEMBERED_FILE: &str = "remembered.toml";

/// The commands a fresh installation has: the usual ones of glftpd sites.
fn starting_commands() -> CommandBook {
    let mut book = CommandBook::new();
    book.commands = CommandBook::glftpd();
    book
}

impl Profile {
    /// A profile that lives only in memory.
    #[must_use]
    pub fn in_memory() -> Self {
        Self {
            store: None,
            remembered: Remembered::default(),
            settings: Settings::new(),
            book: SiteBook::new(),
            commands: starting_commands(),
            vault: VaultState::Absent,
            kdf: KdfParameters::STANDARD,
            keeper: None,
        }
    }

    /// Gives the profile a place to leave the master password.
    #[must_use]
    pub fn with_keeper(mut self, keeper: Box<dyn MasterPasswordKeeper>) -> Self {
        self.keeper = Some(keeper);
        self
    }

    /// Whether the master password can be left with the system at all.
    #[must_use]
    pub fn has_keeper(&self) -> bool {
        self.keeper.is_some()
    }

    /// Unlocks the vault with the master password left with the system, when
    /// the preferences say to and there is one. A password that no longer
    /// opens the vault is removed. Returns whether the vault is now open.
    pub fn unlock_from_keeper(&mut self) -> bool {
        if !matches!(self.vault, VaultState::Locked) || !self.settings.general.unlock_from_keyring {
            return self.vault_is_open();
        }
        let Some(Ok(Some(password))) = self.keeper.as_ref().map(|keeper| keeper.fetch()) else {
            return false;
        };
        if self.unlock(&password).is_ok() {
            return true;
        }
        if let Some(keeper) = &self.keeper {
            // Best effort: a stale password is useless either way.
            let _ = keeper.forget();
        }
        false
    }

    /// Leaves the master password with the system, or takes it back, and
    /// records the choice in the preferences. With no keeper, or one that
    /// fails, the preference ends up off and the reason is returned.
    pub fn remember_master_password(&mut self, password: Option<&str>) -> Result<(), KeeperError> {
        let outcome = match (&self.keeper, password) {
            (Some(keeper), Some(password)) => keeper.keep(password),
            (Some(keeper), None) => keeper.forget(),
            (None, Some(_)) => Err(KeeperError::Unavailable(
                "this build has no access to it".to_owned(),
            )),
            (None, None) => Ok(()),
        };
        let wanted = password.is_some() && outcome.is_ok();
        if self.settings.general.unlock_from_keyring != wanted {
            self.settings.general.unlock_from_keyring = wanted;
            // The preference is a convenience; failing to save it loses nothing.
            let _ = self.save_settings();
        }
        outcome
    }

    /// Reads the profile kept in a data folder. Missing files give a fresh
    /// profile; a file that cannot be understood is an error and is left alone.
    pub fn load(store: Store) -> Result<Self, StorageError> {
        // An installation that never kept commands starts with the set
        // for glftpd; one that emptied its list keeps it empty.
        let commands = if store.folder().join("commands.toml").exists() {
            store.load_commands()?
        } else {
            starting_commands()
        };
        let remembered = std::fs::read_to_string(store.folder().join(REMEMBERED_FILE))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        Ok(Self {
            remembered,
            settings: store.load_settings()?,
            book: store.load_sites()?,
            commands,
            vault: if store.has_vault() {
                VaultState::Locked
            } else {
                VaultState::Absent
            },
            store: Some(store),
            kdf: KdfParameters::STANDARD,
            keeper: None,
        })
    }

    /// The data folder, if anything is kept on disk.
    #[must_use]
    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// Writes what is remembered from this run. Not being able to is not
    /// worth a word: the next run starts where a first run would.
    pub fn save_remembered(&self) {
        if let (Some(store), Ok(text)) = (&self.store, toml::to_string(&self.remembered)) {
            let _ = std::fs::write(store.folder().join(REMEMBERED_FILE), text);
        }
    }

    /// Writes the preferences.
    pub fn save_settings(&self) -> Result<(), StorageError> {
        self.store
            .as_ref()
            .map_or(Ok(()), |store| store.save_settings(&self.settings))
    }

    /// Writes the custom commands.
    pub fn save_commands(&self) -> Result<(), StorageError> {
        self.store
            .as_ref()
            .map_or(Ok(()), |store| store.save_commands(&self.commands))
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

    /// Protects the open vault with another master password. A copy left
    /// with the system follows.
    pub fn change_master_password(&mut self, password: &str) -> Result<(), StorageError> {
        if let VaultState::Open(vault) = &mut self.vault {
            vault.change_password(password)?;
        }
        self.save_vault()?;
        if self.settings.general.unlock_from_keyring {
            // If the system refuses, the next start simply asks again.
            let _ = self.remember_master_password(Some(password));
        }
        Ok(())
    }

    /// A secret by its name in the vault, when the vault is open and has it.
    #[must_use]
    pub fn secret(&self, name: &str) -> Option<String> {
        match &self.vault {
            VaultState::Open(vault) => vault.get(name).map(str::to_owned),
            _ => None,
        }
    }

    /// The names of the private keys in the vault, in order: what the key
    /// manager lists and what a site's "Private key" names.
    #[must_use]
    pub fn key_names(&self) -> Vec<String> {
        match &self.vault {
            VaultState::Open(vault) => {
                let mut names: Vec<String> = vault
                    .names()
                    .filter_map(|name| name.strip_prefix("key/"))
                    .map(str::to_owned)
                    .collect();
                names.sort();
                names
            }
            _ => Vec::new(),
        }
    }

    /// Stores a secret under a name, or with an empty value forgets it.
    /// Does nothing while the vault is not open.
    pub fn set_secret(&mut self, name: &str, value: &str) -> Result<(), StorageError> {
        let VaultState::Open(vault) = &mut self.vault else {
            return Ok(());
        };
        if value.is_empty() {
            vault.remove(name);
        } else {
            vault.set(name, value);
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
    use lightfxp_config::keeper::MemoryKeeper;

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

    fn kept() -> (std::sync::Arc<MemoryKeeper>, Box<dyn MasterPasswordKeeper>) {
        let keeper = std::sync::Arc::new(MemoryKeeper::default());
        (keeper.clone(), Box::new(Shared(keeper)))
    }

    /// Lets a test look into the keeper it handed to a profile.
    struct Shared(std::sync::Arc<MemoryKeeper>);

    impl MasterPasswordKeeper for Shared {
        fn fetch(&self) -> Result<Option<String>, KeeperError> {
            self.0.fetch()
        }
        fn keep(&self, password: &str) -> Result<(), KeeperError> {
            self.0.keep(password)
        }
        fn forget(&self) -> Result<(), KeeperError> {
            self.0.forget()
        }
    }

    #[test]
    fn the_vault_unlocks_by_itself_only_when_asked_to() {
        let (folder, mut profile) = on_disk();
        let (keeper, boxed) = kept();
        profile = profile.with_keeper(boxed);
        let site = SiteEntry::named("site");
        profile.create_vault("master").unwrap();
        profile.set_password(&site, "hunter2").unwrap();
        assert_eq!(
            keeper.fetch().unwrap(),
            None,
            "nothing is left anywhere unasked"
        );
        assert!(!profile.settings.general.unlock_from_keyring);

        profile.remember_master_password(Some("master")).unwrap();
        assert!(profile.settings.general.unlock_from_keyring);
        assert_eq!(keeper.fetch().unwrap().as_deref(), Some("master"));

        // A new run, with the same keeper: no question asked.
        let reopen = |keeper: &std::sync::Arc<MemoryKeeper>| {
            Profile::load(Store::at(folder.path()))
                .unwrap()
                .with_keeper(Box::new(Shared(keeper.clone())))
        };
        let mut again = reopen(&keeper);
        assert!(
            again.settings.general.unlock_from_keyring,
            "the choice was saved"
        );
        assert!(again.unlock_from_keeper());
        assert_eq!(again.password_of(&site).as_deref(), Some("hunter2"));

        // Changing the master password updates the copy.
        again.change_master_password("newer").unwrap();
        assert_eq!(keeper.fetch().unwrap().as_deref(), Some("newer"));
        assert!(reopen(&keeper).unlock_from_keeper());

        // Taking it back: the copy goes, and the next run asks.
        again.remember_master_password(None).unwrap();
        assert_eq!(keeper.fetch().unwrap(), None);
        let mut asked = reopen(&keeper);
        assert!(!asked.settings.general.unlock_from_keyring);
        assert!(!asked.unlock_from_keeper());
        assert!(matches!(asked.vault, VaultState::Locked));
    }

    #[test]
    fn a_kept_password_is_not_used_when_the_preference_is_off() {
        let (folder, mut profile) = on_disk();
        profile.create_vault("master").unwrap();
        let (keeper, boxed) = kept();
        keeper.keep("master").unwrap();
        let mut again = Profile::load(Store::at(folder.path()))
            .unwrap()
            .with_keeper(boxed);
        assert!(!again.unlock_from_keeper());
        assert!(matches!(again.vault, VaultState::Locked));
    }

    #[test]
    fn a_kept_password_that_no_longer_works_is_removed() {
        let (folder, mut profile) = on_disk();
        let (keeper, boxed) = kept();
        profile = profile.with_keeper(boxed);
        profile.create_vault("master").unwrap();
        profile.remember_master_password(Some("master")).unwrap();
        keeper.keep("stale").unwrap();

        let mut again = Profile::load(Store::at(folder.path()))
            .unwrap()
            .with_keeper(Box::new(Shared(keeper.clone())));
        assert!(!again.unlock_from_keeper());
        assert!(matches!(again.vault, VaultState::Locked));
        assert_eq!(keeper.fetch().unwrap(), None);
    }

    #[test]
    fn a_system_without_a_credential_store_is_reported_and_changes_nothing() {
        let (_folder, mut profile) = on_disk();
        profile.create_vault("master").unwrap();
        assert!(!profile.has_keeper());
        assert!(profile.remember_master_password(Some("master")).is_err());
        assert!(!profile.settings.general.unlock_from_keyring);
        profile.remember_master_password(None).unwrap();

        let broken = MemoryKeeper::broken("no session bus");
        let mut profile = profile.with_keeper(Box::new(broken));
        assert!(profile.has_keeper());
        let error = profile
            .remember_master_password(Some("master"))
            .unwrap_err();
        assert!(error.to_string().contains("no session bus"));
        assert!(
            !profile.settings.general.unlock_from_keyring,
            "the preference stays off"
        );
        assert!(!profile.unlock_from_keeper() || profile.vault_is_open());
    }
}
