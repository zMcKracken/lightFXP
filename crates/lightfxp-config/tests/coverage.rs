// SPDX-License-Identifier: GPL-3.0-or-later

//! Every option FlashFXP has must have a home here, and every setting here
//! must say which FlashFXP option it is, or admit to being new.
//!
//! The inventory of FlashFXP's options is `logs/04`; `coverage.tsv` says, row
//! by row, which settings hold each one. The checks go both ways, so adding
//! an option to the inventory without a setting fails, and so does adding a
//! setting without saying where it comes from.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::collections::{BTreeMap, BTreeSet};

use lightfxp_config::{Bookmark, Settings, SiteEntry};

const INVENTORY: &str = include_str!("../../../logs/04-inventario-opzioni-flashfxp.md");
const REGISTRY: &str = include_str!("coverage.tsv");

/// Settings that FlashFXP does not have, each with the reason it exists.
const EXTENSIONS: &[(&str, &str)] = &[
    (
        "interface.theme",
        "dark and light themes replace FlashFXP's toolbar skins (D4)",
    ),
    (
        "file_browser.show_hidden_remote",
        "hidden files of a site shown or not from the pane's menu, as for the local pane",
    ),
    (
        "site.pret",
        "FlashFXP sends PRET on its own; DrFTPD needs a way to force it (lab finding)",
    ),
    (
        "site.allow_clear_site_to_site",
        "explicit consent before falling back to unencrypted FXP (C3)",
    ),
    (
        "site.kill_ghost_logins",
        "glftpd's `!user` login, asked for by glftpd users",
    ),
    (
        "entry.id",
        "what the vault and the statistics file a site under",
    ),
    (
        "general.unlock_from_keyring",
        "the vault and its master password replace FlashFXP's application password (D10)",
    ),
];

/// The sections of the inventory whose tables list one option per row.
fn is_option_table(section: &str) -> bool {
    section.starts_with("1.")
        || matches!(
            section,
            "2.1" | "2.2" | "2.3" | "2.4" | "2.5" | "2.6" | "4.7" | "4.9"
        )
}

/// `(section, label)` of every option row in the inventory.
fn inventory_rows() -> BTreeSet<(String, String)> {
    let mut rows = BTreeSet::new();
    let mut section = None;
    for line in INVENTORY.lines() {
        if let Some(heading) = line.strip_prefix("### ") {
            section = heading.split_whitespace().next().map(str::to_owned);
        } else if line.starts_with("## ") {
            section = None;
        } else if let (Some(section), Some(row)) = (&section, line.strip_prefix("| "))
            && is_option_table(section)
        {
            let label = row.split('|').next().unwrap().trim();
            // Header rows and the rule under them are not options.
            let is_header = matches!(label, "Label" | "Field") || label.chars().all(|c| c == '-');
            if !is_header {
                rows.insert((section.clone(), label.to_owned()));
            }
        }
    }
    rows
}

struct Row {
    section: String,
    label: String,
    keys: Vec<String>,
    reason: Option<String>,
}

fn registry() -> Vec<Row> {
    REGISTRY
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(
                fields.len(),
                3,
                "three tab-separated fields expected: {line:?}"
            );
            let target = fields[2].trim();
            let (keys, reason) = match target.strip_prefix('!') {
                Some(reason) => (Vec::new(), Some(reason.to_owned())),
                None => (target.split_whitespace().map(str::to_owned).collect(), None),
            };
            assert!(reason.is_some() || !keys.is_empty(), "no target: {line:?}");
            Row {
                section: fields[0].to_owned(),
                label: fields[1].to_owned(),
                keys,
                reason,
            }
        })
        .collect()
}

/// Every setting that exists, as the registry names it.
fn known_keys() -> BTreeSet<String> {
    let mut keys: BTreeSet<String> = Settings::keys().into_iter().collect();
    keys.extend(SiteEntry::KEYS.iter().map(|key| format!("entry.{key}")));
    keys.extend(Bookmark::KEYS.iter().map(|key| format!("bookmark.{key}")));
    // The site's own overrides are the `site.*` settings again.
    keys.remove("entry.options");
    keys
}

#[test]
fn the_inventory_is_read() {
    let rows = inventory_rows();
    assert!(
        rows.len() >= 225,
        "only {} option rows found: has the inventory changed shape?",
        rows.len()
    );
    assert!(rows.contains(&("1.1".to_owned(), "Anonymous FTP E-mail Address".to_owned())));
    assert!(rows.contains(&("2.5".to_owned(), "Secure file listing".to_owned())));
    assert!(rows.contains(&("4.9".to_owned(), "On transfer error".to_owned())));
}

#[test]
fn every_option_in_the_inventory_has_a_home() {
    let registered: BTreeSet<(String, String)> = registry()
        .into_iter()
        .map(|row| (row.section, row.label))
        .collect();
    let missing: Vec<_> = inventory_rows()
        .into_iter()
        .filter(|row| !registered.contains(row))
        .collect();
    assert!(
        missing.is_empty(),
        "options of the inventory with no line in coverage.tsv: {missing:#?}"
    );
}

#[test]
fn the_registry_names_only_options_that_are_in_the_inventory() {
    let inventory = inventory_rows();
    let stale: Vec<_> = registry()
        .into_iter()
        .filter(|row| !row.section.ends_with('*'))
        .map(|row| (row.section, row.label))
        .filter(|row| !inventory.contains(row))
        .collect();
    assert!(
        stale.is_empty(),
        "lines of coverage.tsv that match nothing in the inventory: {stale:#?}"
    );
}

#[test]
fn the_registry_names_only_settings_that_exist() {
    let known = known_keys();
    let unknown: Vec<_> = registry()
        .into_iter()
        .flat_map(|row| {
            row.keys
                .into_iter()
                .map(move |key| (row.label.clone(), key))
        })
        .filter(|(_, key)| !known.contains(key))
        .collect();
    assert!(
        unknown.is_empty(),
        "coverage.tsv names settings that do not exist: {unknown:#?}"
    );
}

#[test]
fn every_setting_comes_from_flashfxp_or_says_why_it_is_new() {
    let claimed: BTreeSet<String> = registry().into_iter().flat_map(|row| row.keys).collect();
    let extensions: BTreeMap<&str, &str> = EXTENSIONS.iter().copied().collect();
    let known = known_keys();

    let orphans: Vec<_> = known
        .iter()
        .filter(|key| !claimed.contains(*key) && !extensions.contains_key(key.as_str()))
        .collect();
    assert!(
        orphans.is_empty(),
        "settings that neither mirror a FlashFXP option nor are listed as new: {orphans:#?}"
    );

    for (key, reason) in EXTENSIONS {
        assert!(
            known.contains(*key),
            "{key} is listed as new but does not exist"
        );
        assert!(
            !claimed.contains(*key),
            "{key} is listed as new and also as a FlashFXP option"
        );
        assert!(reason.len() > 20, "{key} needs a real reason");
    }
}

#[test]
fn options_left_out_give_a_known_reason() {
    let mut left_out = BTreeMap::new();
    for row in registry() {
        if let Some(reason) = row.reason {
            assert!(
                matches!(
                    reason.as_str(),
                    "vault" | "action" | "windows" | "redesign" | "removed"
                ),
                "{}: unknown reason {reason:?}",
                row.label
            );
            left_out.insert(row.label, reason);
        }
    }
    // Leaving an option out is a decision; a new one must be made on purpose.
    let expected = BTreeMap::from(
        [
            ("Advanced > Internet Explorer Plugin", "windows"),
            // Taken out on 2026-11-30 (D26): nothing in LightFXP could
            // make these do anything.
            ("FtpNatTrick", "removed"),
            ("High color toolbars", "redesign"),
            ("Include \"Edit and Upload\" in edit history", "removed"),
            ("Key Manager", "action"),
            ("Local Browser: Generic shell icons", "windows"),
            ("Local Browser: Overlay icons", "windows"),
            ("Password", "vault"),
            ("Protocol version (SFTP)", "removed"),
            ("Server Certificate: View", "action"),
            ("Strict character encoding", "removed"),
            ("Use Compression", "removed"),
        ]
        .map(|(label, reason)| (label.to_owned(), reason.to_owned())),
    );
    assert_eq!(left_out, expected);
}
