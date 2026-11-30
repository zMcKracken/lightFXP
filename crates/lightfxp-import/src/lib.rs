// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads what FlashFXP keeps on disk and turns it into LightFXP's own.
//!
//! What is read today is what is documented: the sites of `Sites.dat` and
//! the quick connections of `Quick.dat` (name, group, address, port, user,
//! password), and saved queues (`.fqf`). Everything else found in those
//! files is not guessed at: it is counted and reported, so that nothing is
//! lost silently and so that a report from a real installation says which
//! names are still to be learnt.
//!
//! The files of FlashFXP are never written to. Files are read as untrusted
//! input: sizes are bounded, and nothing in them can make the reader fail
//! in any way other than by saying what is wrong.

pub mod ini;
pub mod password;
pub mod queue;
pub mod sites;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lightfxp_config::{SiteBook, SiteBookError};

pub use queue::{QueueLine, QueueSide};
pub use sites::FoundSite;

/// The largest file read: far more than any real one.
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// Why nothing could be imported.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The folder, or a file in it, could not be read.
    #[error("{}: {source}", path.display())]
    Io {
        /// What was being read.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// The folder holds none of the files FlashFXP keeps.
    #[error("{} holds no FlashFXP data (no Sites.dat, Quick.dat or .fqf file)", .0.display())]
    NothingThere(PathBuf),
}

/// What a FlashFXP data folder was found to hold.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Found {
    /// The sites of the Site Manager.
    pub sites: Vec<FoundSite>,
    /// The quick connections.
    pub quick: Vec<FoundSite>,
    /// Saved queues: file name, and its lines.
    pub queues: Vec<(String, Vec<QueueLine>)>,
    /// Settings that were seen and not understood: how often each name
    /// appeared, by file.
    pub not_understood: BTreeMap<String, BTreeMap<String, usize>>,
    /// What a person should know: files that are encrypted, passwords
    /// that could not be read, lines left out.
    pub notes: Vec<String>,
}

fn read_bounded(path: &Path) -> Result<Vec<u8>, ImportError> {
    use std::io::Read as _;
    let failed = |source| ImportError::Io {
        path: path.to_owned(),
        source,
    };
    let file = std::fs::File::open(path).map_err(failed)?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(failed(std::io::Error::other(
            "the file is too large to be one of FlashFXP's",
        )));
    }
    Ok(bytes)
}

/// The file of a folder with this name, whatever the case of its letters:
/// the files were made on Windows.
fn find(folder: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.is_file()
                && path
                    .file_name()
                    .is_some_and(|found| found.to_string_lossy().eq_ignore_ascii_case(name))
        })
}

/// Reads a FlashFXP data folder. Nothing is written anywhere.
pub fn read_folder(folder: &Path) -> Result<Found, ImportError> {
    let mut found = Found::default();
    let mut anything = false;
    for (name, quick) in [("Sites.dat", false), ("Quick.dat", true)] {
        let Some(path) = find(folder, name) else {
            continue;
        };
        anything = true;
        let bytes = read_bounded(&path)?;
        if !ini::looks_like_ini(&bytes) {
            found.notes.push(format!(
                "{name} is not readable: it is protected by FlashFXP's application password. \
                 In FlashFXP remove the password (Sites > Security) and import again."
            ));
            continue;
        }
        let read = sites::read(&ini::parse(&bytes));
        if !read.not_understood.is_empty() {
            found
                .not_understood
                .insert(name.to_owned(), read.not_understood);
        }
        found
            .notes
            .extend(read.notes.into_iter().map(|note| format!("{name}: {note}")));
        if quick {
            found.quick = read.sites;
        } else {
            found.sites = read.sites;
        }
    }
    let mut queue_files: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(|source| ImportError::Io {
            path: folder.to_owned(),
            source,
        })?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("fqf"))
        })
        .collect();
    queue_files.sort();
    for path in queue_files {
        anything = true;
        let name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        let (lines, left_out) = queue::parse(&read_bounded(&path)?);
        if left_out > 0 {
            found.notes.push(format!(
                "{name}: {left_out} lines were not understood and are left out"
            ));
        }
        found.queues.push((name, lines));
    }
    if anything {
        Ok(found)
    } else {
        Err(ImportError::NothingThere(folder.to_owned()))
    }
}

/// What putting the sites found into the Site Manager came to.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Added {
    /// The sites added: identifier and name.
    pub sites: Vec<(String, String)>,
    /// Passwords to put in the vault: the name of the secret, and the password.
    pub passwords: Vec<(String, String)>,
    /// Sites left out, and why: usually a site of that name is there already.
    pub left_out: Vec<(String, String)>,
}

/// Adds the sites found to the Site Manager, making their groups. A site
/// whose name is taken in its group is left out and reported: nothing that
/// is already there is ever replaced.
pub fn add_to_book(sites: &[FoundSite], book: &mut SiteBook) -> Added {
    let mut added = Added::default();
    for site in sites {
        let entry = site.to_entry();
        // Every group on the way down, outermost first.
        for depth in 1..=entry.group.len() {
            match book.add_group(entry.group.get(..depth).unwrap_or(&[])) {
                Ok(()) | Err(SiteBookError::Duplicate(_)) => {}
                Err(error) => {
                    added
                        .left_out
                        .push((site.display_name(), error.to_string()));
                }
            }
        }
        let password_key = entry.password_key();
        let name = entry.name.clone();
        match book.add_site(entry) {
            Ok(id) => {
                if let Some(password) = &site.password
                    && !password.is_empty()
                {
                    added.passwords.push((password_key, password.clone()));
                }
                added.sites.push((id, name));
            }
            Err(error) => added
                .left_out
                .push((site.display_name(), error.to_string())),
        }
    }
    added
}
