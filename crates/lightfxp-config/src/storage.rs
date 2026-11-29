// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the files live and how they are read and written.
//!
//! | File            | Contents                                   |
//! |-----------------|--------------------------------------------|
//! | `settings.toml` | the preferences                            |
//! | `sites.toml`    | the Site Manager: sites, groups, bookmarks |
//! | `commands.toml` | the custom commands                        |
//! | `vault.bin`     | passwords and keys, encrypted              |
//!
//! Three places are tried in order, the way FlashFXP has its `-datafolder`
//! switch, its portable edition and its per-user folder:
//!
//! 1. the folder named by `--data-folder` or the `LIGHTFXP_HOME` variable;
//! 2. a `data` folder beside the program, when a file called
//!    `portable.txt` is beside the program too;
//! 3. the per-user configuration folder of the operating system.
//!
//! A file is replaced by writing a new one beside it and renaming it over
//! the old one, so a crash or a full disk never leaves half a file. The
//! version it replaces is kept as `<name>.bak`. A file that cannot be
//! understood is never overwritten silently: reading it is an error, and the
//! person decides.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::commands::{COMMANDS_SCHEMA_VERSION, CommandBook};
use crate::settings::{SCHEMA_VERSION, Settings};
use crate::sites::{SITES_SCHEMA_VERSION, SiteBook};
use crate::vault::{Vault, VaultError};

/// The variable that names the data folder.
pub const HOME_VARIABLE: &str = "LIGHTFXP_HOME";
/// The file beside the program that makes the installation portable.
pub const PORTABLE_MARKER: &str = "portable.txt";

const SETTINGS_FILE: &str = "settings.toml";
const SITES_FILE: &str = "sites.toml";
const COMMANDS_FILE: &str = "commands.toml";
const VAULT_FILE: &str = "vault.bin";

/// Why a file could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// The operating system refused.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file or folder involved.
        path: PathBuf,
        /// What went wrong.
        source: io::Error,
    },
    /// The file is not what it should be. It is left untouched.
    #[error("{} cannot be understood: {message}", path.display())]
    Malformed {
        /// The file.
        path: PathBuf,
        /// What the parser said.
        message: String,
    },
    /// The file was written by a newer version of the application.
    #[error("{} was written by a newer version (layout {found}, this version reads up to {known})", path.display())]
    Newer {
        /// The file.
        path: PathBuf,
        /// The layout version in the file.
        found: u32,
        /// The newest layout version this build understands.
        known: u32,
    },
    /// There is no per-user folder on this system and none was given.
    #[error("no folder to keep the settings in: set {HOME_VARIABLE}")]
    NoHome,
    /// The vault refused.
    #[error(transparent)]
    Vault(#[from] VaultError),
}

/// How the data folder was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Named on the command line or in the environment.
    Explicit,
    /// Beside the program: a portable installation.
    Portable,
    /// The per-user folder of the operating system.
    User,
}

/// The data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    folder: PathBuf,
    origin: Origin,
}

impl Store {
    /// A store in a given folder.
    #[must_use]
    pub fn at(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            origin: Origin::Explicit,
        }
    }

    /// Finds the data folder: the explicit one if any, else the portable
    /// one, else the per-user one.
    pub fn discover(explicit: Option<&Path>) -> Result<Self, StorageError> {
        let from_environment = std::env::var_os(HOME_VARIABLE)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let program_folder = std::env::current_exe()
            .ok()
            .and_then(|program| program.parent().map(Path::to_path_buf));
        Self::choose(
            explicit,
            from_environment.as_deref(),
            program_folder.as_deref(),
            user_folder().as_deref(),
        )
    }

    /// The decision behind [`Self::discover`], with its inputs spelled out.
    fn choose(
        explicit: Option<&Path>,
        from_environment: Option<&Path>,
        program_folder: Option<&Path>,
        user_folder: Option<&Path>,
    ) -> Result<Self, StorageError> {
        if let Some(folder) = explicit.or(from_environment) {
            return Ok(Self {
                folder: folder.to_path_buf(),
                origin: Origin::Explicit,
            });
        }
        if let Some(folder) = program_folder
            && folder.join(PORTABLE_MARKER).is_file()
        {
            return Ok(Self {
                folder: folder.join("data"),
                origin: Origin::Portable,
            });
        }
        let folder = user_folder.ok_or(StorageError::NoHome)?;
        Ok(Self {
            folder: folder.to_path_buf(),
            origin: Origin::User,
        })
    }

    /// The data folder.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// How the data folder was chosen.
    #[must_use]
    pub const fn origin(&self) -> Origin {
        self.origin
    }

    /// The folder for saved queues.
    #[must_use]
    pub fn queues_folder(&self) -> PathBuf {
        self.folder.join("queues")
    }

    /// The folder for log files, unless the preferences name another.
    #[must_use]
    pub fn logs_folder(&self) -> PathBuf {
        self.folder.join("logs")
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    // ---- Settings --------------------------------------------------------

    /// Reads the preferences. A missing file gives those of a fresh
    /// installation.
    pub fn load_settings(&self) -> Result<Settings, StorageError> {
        let path = self.path(SETTINGS_FILE);
        let Some(text) = read_text(&path)? else {
            return Ok(Settings::new());
        };
        check_schema(&path, &text, SCHEMA_VERSION)?;
        let mut settings: Settings =
            toml::from_str(&text).map_err(|error| malformed(&path, &error))?;
        settings.schema = SCHEMA_VERSION;
        Ok(settings)
    }

    /// Writes the preferences.
    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        let path = self.path(SETTINGS_FILE);
        let text = toml::to_string(settings).map_err(|error| malformed(&path, &error))?;
        write_atomically(&path, text.as_bytes(), false)
    }

    // ---- Sites -----------------------------------------------------------

    /// Reads the site book. A missing file gives an empty one.
    pub fn load_sites(&self) -> Result<SiteBook, StorageError> {
        let path = self.path(SITES_FILE);
        let Some(text) = read_text(&path)? else {
            return Ok(SiteBook::new());
        };
        check_schema(&path, &text, SITES_SCHEMA_VERSION)?;
        let mut book = SiteBook::from_toml(&text).map_err(|error| malformed(&path, &error))?;
        book.schema = SITES_SCHEMA_VERSION;
        Ok(book)
    }

    /// Writes the site book.
    pub fn save_sites(&self, book: &SiteBook) -> Result<(), StorageError> {
        let path = self.path(SITES_FILE);
        let text = book.to_toml().map_err(|error| malformed(&path, &error))?;
        write_atomically(&path, text.as_bytes(), false)
    }

    // ---- Commands --------------------------------------------------------

    /// Reads the custom commands. A missing file gives none.
    pub fn load_commands(&self) -> Result<CommandBook, StorageError> {
        let path = self.path(COMMANDS_FILE);
        let Some(text) = read_text(&path)? else {
            return Ok(CommandBook::new());
        };
        check_schema(&path, &text, COMMANDS_SCHEMA_VERSION)?;
        let mut book: CommandBook =
            toml::from_str(&text).map_err(|error| malformed(&path, &error))?;
        book.schema = COMMANDS_SCHEMA_VERSION;
        Ok(book)
    }

    /// Writes the custom commands.
    pub fn save_commands(&self, book: &CommandBook) -> Result<(), StorageError> {
        let path = self.path(COMMANDS_FILE);
        let text = toml::to_string(book).map_err(|error| malformed(&path, &error))?;
        write_atomically(&path, text.as_bytes(), false)
    }

    // ---- Vault -----------------------------------------------------------

    /// Whether a vault has been created.
    #[must_use]
    pub fn has_vault(&self) -> bool {
        self.path(VAULT_FILE).is_file()
    }

    /// Unlocks the vault with the master password.
    pub fn open_vault(&self, password: &str) -> Result<Vault, StorageError> {
        let path = self.path(VAULT_FILE);
        let bytes = fs::read(&path).map_err(|source| StorageError::Io { path, source })?;
        Ok(Vault::open(&bytes, password)?)
    }

    /// Writes the vault. On Unix only the owner can read the file.
    pub fn save_vault(&self, vault: &Vault) -> Result<(), StorageError> {
        write_atomically(&self.path(VAULT_FILE), &vault.seal()?, true)
    }
}

/// The per-user configuration folder.
fn user_folder() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "LightFXP", "LightFXP")
        .map(|folders| folders.config_dir().to_path_buf())
}

fn malformed(path: &Path, error: &dyn std::fmt::Display) -> StorageError {
    StorageError::Malformed {
        path: path.to_path_buf(),
        message: error.to_string(),
    }
}

/// The text of a file, or `None` when there is no such file.
fn read_text(path: &Path) -> Result<Option<String>, StorageError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            Err(malformed(path, &"it is not UTF-8 text"))
        }
        Err(source) => Err(StorageError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Refuses a file whose layout is newer than this build understands, before
/// anything else about it is interpreted. Older layouts are read as they
/// are: every key has a default, so a file from an older version only lacks
/// the newer keys.
fn check_schema(path: &Path, text: &str, known: u32) -> Result<(), StorageError> {
    #[derive(serde::Deserialize)]
    struct Probe {
        #[serde(default)]
        schema: u32,
    }
    let probe: Probe = toml::from_str(text).map_err(|error| malformed(path, &error))?;
    if probe.schema > known {
        return Err(StorageError::Newer {
            path: path.to_path_buf(),
            found: probe.schema,
            known,
        });
    }
    Ok(())
}

/// Replaces `path` with `contents` without ever leaving half a file: writes
/// a temporary file in the same folder, flushes it to disk, keeps the
/// previous version as `.bak`, and renames the new one into place.
fn write_atomically(path: &Path, contents: &[u8], private: bool) -> Result<(), StorageError> {
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| StorageError::Io { path, source }
    };
    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(folder).map_err(io_error(folder))?;

    let mut name = path.file_name().unwrap_or_default().to_os_string();
    let mut temporary_name = name.clone();
    temporary_name.push(format!(".{}.tmp", std::process::id()));
    let temporary = folder.join(temporary_name);

    let written = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        #[cfg(not(unix))]
        let _ = private;
        let mut file = options.open(&temporary)?;
        file.write_all(contents)?;
        file.sync_all()
    })();
    if let Err(source) = written {
        let _ = fs::remove_file(&temporary);
        return Err(StorageError::Io {
            path: temporary,
            source,
        });
    }

    if path.is_file() {
        name.push(".bak");
        // The backup is a convenience; failing to make one must not stop the save.
        let _ = fs::copy(path, folder.join(name));
    }
    fs::rename(&temporary, path).map_err(|source| {
        let _ = fs::remove_file(&temporary);
        StorageError::Io {
            path: path.to_path_buf(),
            source,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choices::FileAction;
    use crate::sites::SiteEntry;
    use crate::vault::KdfParameters;

    fn store() -> (tempfile::TempDir, Store) {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::at(folder.path().join("nested").join("data"));
        (folder, store)
    }

    #[test]
    fn a_fresh_folder_gives_the_defaults_and_writes_nothing() {
        let (_folder, store) = store();
        assert_eq!(store.load_settings().unwrap(), Settings::new());
        assert_eq!(store.load_sites().unwrap(), SiteBook::new());
        assert!(!store.has_vault());
        assert!(
            !store.folder().exists(),
            "reading does not create the folder"
        );
    }

    #[test]
    fn settings_round_trip() {
        let (_folder, store) = store();
        let mut settings = Settings::new();
        settings.actions.double_click_remote = FileAction::Transfer;
        settings.site.retry_count = 42;
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().unwrap(), settings);
    }

    #[test]
    fn sites_round_trip() {
        let (_folder, store) = store();
        let mut book = SiteBook::new();
        let mut site = SiteEntry::named("lab");
        site.addresses = vec!["10.213.77.11:1337".to_owned()];
        site.group = vec!["Lab".to_owned()];
        book.add_site(site).unwrap();
        store.save_sites(&book).unwrap();
        assert_eq!(store.load_sites().unwrap(), book);
    }

    #[test]
    fn commands_round_trip() {
        let (_folder, store) = store();
        assert_eq!(store.load_commands().unwrap(), CommandBook::new());
        let mut book = CommandBook::new();
        book.commands = CommandBook::glftpd();
        store.save_commands(&book).unwrap();
        assert_eq!(store.load_commands().unwrap(), book);

        fs::write(store.path(COMMANDS_FILE), "schema = 999\n").unwrap();
        assert!(matches!(
            store.load_commands().unwrap_err(),
            StorageError::Newer { .. }
        ));
        fs::write(store.path(COMMANDS_FILE), "commands = 3\n").unwrap();
        assert!(matches!(
            store.load_commands().unwrap_err(),
            StorageError::Malformed { .. }
        ));
    }

    #[test]
    fn the_vault_round_trips_and_is_private() {
        let (_folder, store) = store();
        let quick = KdfParameters {
            memory_kib: 8192,
            passes: 1,
            lanes: 1,
        };
        let mut vault = Vault::create_with("master", quick).unwrap();
        vault.set("site/abc/password", "hunter2");
        store.save_vault(&vault).unwrap();
        assert!(store.has_vault());
        assert_eq!(
            store.open_vault("master").unwrap().get("site/abc/password"),
            Some("hunter2")
        );
        assert!(matches!(
            store.open_vault("wrong").unwrap_err(),
            StorageError::Vault(VaultError::WrongPasswordOrAltered)
        ));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(store.path(VAULT_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "nobody else can read the vault: {mode:o}");
        }
    }

    #[test]
    fn opening_a_vault_that_does_not_exist_is_an_error() {
        let (_folder, store) = store();
        assert!(matches!(
            store.open_vault("x").unwrap_err(),
            StorageError::Io { .. }
        ));
    }

    #[test]
    fn saving_keeps_the_previous_version_and_leaves_no_temporary_file() {
        let (_folder, store) = store();
        let mut settings = Settings::new();
        store.save_settings(&settings).unwrap();
        assert!(
            !store.path("settings.toml.bak").exists(),
            "nothing to back up the first time"
        );
        let first = fs::read_to_string(store.path(SETTINGS_FILE)).unwrap();

        settings.site.retry_count = 77;
        store.save_settings(&settings).unwrap();
        assert_eq!(
            fs::read_to_string(store.path("settings.toml.bak")).unwrap(),
            first
        );
        assert_eq!(store.load_settings().unwrap().site.retry_count, 77);

        let names: Vec<String> = fs::read_dir(store.folder())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert!(names.iter().all(|name| !name.contains(".tmp")), "{names:?}");
    }

    #[test]
    fn a_file_that_cannot_be_understood_is_reported_and_left_alone() {
        let (_folder, store) = store();
        fs::create_dir_all(store.folder()).unwrap();
        for (file, contents) in [
            (SETTINGS_FILE, "this is = not [valid toml"),
            (SETTINGS_FILE, "[site]\nretry_count = \"many\"\n"),
            (SITES_FILE, "[[sites]]\nname = 3\n"),
        ] {
            fs::write(store.path(file), contents).unwrap();
            let error = if file == SETTINGS_FILE {
                store.load_settings().map(|_| ()).unwrap_err()
            } else {
                store.load_sites().map(|_| ()).unwrap_err()
            };
            assert!(matches!(error, StorageError::Malformed { .. }), "{error}");
            assert!(error.to_string().contains(file), "{error}");
            assert_eq!(
                fs::read_to_string(store.path(file)).unwrap(),
                contents,
                "untouched"
            );
            fs::remove_file(store.path(file)).unwrap();
        }

        fs::write(store.path(SETTINGS_FILE), [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(
            store.load_settings().unwrap_err(),
            StorageError::Malformed { .. }
        ));
    }

    #[test]
    fn a_file_from_a_newer_version_is_refused() {
        let (_folder, store) = store();
        fs::create_dir_all(store.folder()).unwrap();
        fs::write(store.path(SETTINGS_FILE), "schema = 999\n").unwrap();
        fs::write(store.path(SITES_FILE), "schema = 999\n").unwrap();
        for error in [
            store.load_settings().map(|_| ()).unwrap_err(),
            store.load_sites().map(|_| ()).unwrap_err(),
        ] {
            assert!(
                matches!(error, StorageError::Newer { found: 999, .. }),
                "{error}"
            );
        }
    }

    #[test]
    fn a_file_without_a_layout_version_or_with_unknown_keys_is_read() {
        let (_folder, store) = store();
        fs::create_dir_all(store.folder()).unwrap();
        fs::write(
            store.path(SETTINGS_FILE),
            "[site]\nretry_count = 3\nfrom_the_future = true\n[unknown]\nx = 1\n",
        )
        .unwrap();
        let settings = store.load_settings().unwrap();
        assert_eq!(settings.site.retry_count, 3);
        assert_eq!(
            settings.schema, SCHEMA_VERSION,
            "brought up to date in memory"
        );
    }

    #[test]
    fn choosing_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let (explicit, environment, user) = (
            Path::new("/explicit"),
            Path::new("/environment"),
            Path::new("/user"),
        );
        let program = folder.path();

        let chosen = |explicit, environment, program, user| {
            Store::choose(explicit, environment, program, user)
        };

        // Without the marker the program's folder plays no part.
        let store = chosen(None, None, Some(program), Some(user)).unwrap();
        assert_eq!((store.folder(), store.origin()), (user, Origin::User));

        fs::write(program.join(PORTABLE_MARKER), "").unwrap();
        let store = chosen(None, None, Some(program), Some(user)).unwrap();
        assert_eq!(
            (store.folder(), store.origin()),
            (program.join("data").as_path(), Origin::Portable)
        );

        // The environment beats portable; the command line beats both.
        let store = chosen(None, Some(environment), Some(program), Some(user)).unwrap();
        assert_eq!(
            (store.folder(), store.origin()),
            (environment, Origin::Explicit)
        );
        let store = chosen(Some(explicit), Some(environment), Some(program), Some(user)).unwrap();
        assert_eq!(
            (store.folder(), store.origin()),
            (explicit, Origin::Explicit)
        );

        assert!(matches!(
            chosen(None, None, None, None).unwrap_err(),
            StorageError::NoHome
        ));
    }

    #[test]
    fn subfolders() {
        let store = Store::at("/data");
        assert_eq!(store.queues_folder(), Path::new("/data/queues"));
        assert_eq!(store.logs_folder(), Path::new("/data/logs"));
    }
}
