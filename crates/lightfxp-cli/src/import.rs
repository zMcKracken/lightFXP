// SPDX-License-Identifier: GPL-3.0-or-later

//! `lightfxp import flashfxp`: brings over the sites, the quick connections
//! and the saved queues of a FlashFXP data folder.

use std::fmt::Write as _;
use std::path::Path;

use lightfxp_config::Store;
use lightfxp_engine::queue::{Position, Queue};
use lightfxp_import::{Found, add_to_book, queue, read_folder};

use crate::queue::MASTER_PASSWORD_VARIABLE;

/// What `import flashfxp` was asked.
pub(crate) struct Options<'a> {
    /// The FlashFXP data folder, or a copy of it.
    pub(crate) from: &'a Path,
    /// LightFXP's data folder.
    pub(crate) data_folder: Option<&'a Path>,
    /// Only say what would be imported.
    pub(crate) dry_run: bool,
}

/// What was found, for a person to read. No password is ever in it.
fn describe(found: &Found) -> String {
    let mut text = String::new();
    let with_password = found
        .sites
        .iter()
        .filter(|site| {
            site.password
                .as_deref()
                .is_some_and(|password| !password.is_empty())
        })
        .count();
    let _ = writeln!(
        text,
        "Found {} sites ({with_password} with a password), {} quick connections, {} queues.",
        found.sites.len(),
        found.quick.len(),
        found.queues.len()
    );
    for site in &found.sites {
        let port = site
            .port
            .map_or_else(String::new, |port| format!(":{port}"));
        let _ = writeln!(
            text,
            "  site   {}  ({}{port})",
            site.display_name(),
            site.host
        );
    }
    for (name, lines) in &found.queues {
        let _ = writeln!(text, "  queue  {name}  ({} transfers)", lines.len());
    }
    for (file, names) in &found.not_understood {
        let list: Vec<String> = names
            .iter()
            .map(|(name, count)| format!("{name} ({count})"))
            .collect();
        let _ = writeln!(
            text,
            "{file}: these settings are not understood yet and were not imported: {}",
            list.join(", ")
        );
    }
    for note in &found.notes {
        let _ = writeln!(text, "note: {note}");
    }
    text
}

/// Imports a FlashFXP data folder. FlashFXP's own files are only read.
pub(crate) fn run(options: &Options<'_>) -> Result<(), String> {
    let found = read_folder(options.from).map_err(|error| error.to_string())?;
    print!("{}", describe(&found));
    if options.dry_run {
        println!("Nothing was written (--dry-run).");
        return Ok(());
    }

    let failed = |what: &str, error: lightfxp_config::StorageError| format!("{what}: {error}");
    let store =
        Store::discover(options.data_folder).map_err(|error| failed("data folder", error))?;
    let settings = store
        .load_settings()
        .map_err(|error| failed("preferences", error))?;
    let mut book = store.load_sites().map_err(|error| failed("sites", error))?;

    let added = add_to_book(&found.sites, &mut book);
    for site in &found.quick {
        let limit = settings.general.quick_connect_history as usize;
        book.remember_quick_connect(site.to_entry(), limit);
    }
    store
        .save_sites(&book)
        .map_err(|error| failed("sites", error))?;
    println!(
        "Imported {} sites and {} quick connections.",
        added.sites.len(),
        found.quick.len()
    );
    for (name, why) in &added.left_out {
        println!("  left out  {name}: {why}");
    }

    // Passwords go to the vault and nowhere else.
    if !added.passwords.is_empty() {
        match std::env::var(MASTER_PASSWORD_VARIABLE) {
            Ok(master) if store.has_vault() => {
                let mut vault = store
                    .open_vault(&master)
                    .map_err(|error| failed("vault", error))?;
                for (name, password) in &added.passwords {
                    vault.set(name, password);
                }
                store
                    .save_vault(&vault)
                    .map_err(|error| failed("vault", error))?;
                println!("{} passwords are now in the vault.", added.passwords.len());
            }
            _ => println!(
                "{} passwords were NOT imported: there is no unlocked vault to keep them in. \
                 Create the vault in LightFXP, set {MASTER_PASSWORD_VARIABLE} and import again, \
                 or type the passwords when connecting.",
                added.passwords.len()
            ),
        }
    }

    // Each saved queue becomes a queue file of LightFXP.
    for (name, lines) in &found.queues {
        let (items, unresolved) = queue::to_items(lines, &book);
        let mut converted = Queue::new();
        converted.add(items, Position::Bottom);
        let text = converted.to_toml(None).map_err(|error| error.to_string())?;
        let folder = store.queues_folder();
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        let stem = Path::new(name).file_stem().map_or_else(
            || "imported".into(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let path = folder.join(format!("{stem}.queue.toml"));
        std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
        println!("Queue {name} saved as {}", path.display());
        if !unresolved.is_empty() {
            println!(
                "  it names sites that were not imported: {}",
                unresolved.join(", ")
            );
        }
    }
    println!(
        "FlashFXP keeps passwords in a form anyone can read: once everything is here, \
         delete the copy of its files."
    );
    Ok(())
}
