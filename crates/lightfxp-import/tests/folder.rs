// SPDX-License-Identifier: GPL-3.0-or-later

//! A FlashFXP data folder, made for the purpose with invented data, read
//! and put into a Site Manager.
//!
//! The files here follow what is documented about FlashFXP's formats. No
//! file written by FlashFXP itself has been available so far: that these
//! are faithful in every detail is still to be confirmed with real ones.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "this whole file is test code; a failure should panic"
)]

use std::path::Path;

use lightfxp_config::SiteBook;
use lightfxp_config::choices::{ConnectionType, LoginType};
use lightfxp_import::{ImportError, add_to_book, password, queue, read_folder};

fn write(folder: &Path, name: &str, text: &str) {
    std::fs::write(folder.join(name), text).unwrap();
}

fn installation(folder: &Path) {
    let secret = password::encode("Tr0ub4dor&3", 0x5A);
    let other = password::encode("pa55", 0x01);
    write(
        folder,
        "Sites.dat",
        &format!(
            "[Scene\u{3}glftpd one]\r\nIP=one.example.org\r\nport=1337\r\nuser=tester\r\npass={secret}\r\n\
             Notes=hello\r\nSSL=1\r\n\
             [Scene\u{3}Archive\u{3}old]\r\nIP=old.example.org\r\nport=21\r\nuser=anonymous\r\n\
             [Shell box]\r\nIP=ssh.example.org\r\nport=22\r\nuser=me\r\npass={other}\r\nSSL=0\r\n\
             [Broken]\r\nIP=broken.example.org\r\nuser=me\r\npass=zz\r\n"
        ),
    );
    write(
        folder,
        "quick.DAT",
        "[ftp.example.net]\r\nIP=ftp.example.net\r\nport=21\r\nuser=guest\r\n",
    );
    let line = |fields: &[&str]| fields.join("\u{1}");
    write(
        folder,
        "saved.fqf",
        &[
            line(&[
                "1",
                "1",
                "\u{3}0BADF00DScene\u{3}glftpd one",
                "-",
                "/site/Release",
                "C:\\Down\\Release",
                "0",
            ]),
            line(&[
                "0",
                "0",
                "\u{2}Scene\u{3}glftpd one",
                "\u{2}Shell box",
                "/a.bin",
                "/home/me/a.bin",
                "9",
            ]),
            line(&["3", "0", "\u{2}Shell box", "-", "/x", "", "0"]),
        ]
        .join("\r\n"),
    );
}

#[test]
fn a_folder_is_read_whole_and_nothing_in_it_is_touched() {
    let folder = tempfile::tempdir().unwrap();
    installation(folder.path());
    let before: Vec<(String, Vec<u8>)> = ["Sites.dat", "quick.DAT", "saved.fqf"]
        .iter()
        .map(|name| {
            (
                (*name).to_owned(),
                std::fs::read(folder.path().join(name)).unwrap(),
            )
        })
        .collect();

    let found = read_folder(folder.path()).unwrap();
    let names: Vec<String> = found
        .sites
        .iter()
        .map(lightfxp_import::FoundSite::display_name)
        .collect();
    assert_eq!(
        names,
        [
            "Scene / glftpd one",
            "Scene / Archive / old",
            "Shell box",
            "Broken"
        ]
    );
    assert_eq!(found.sites[0].password.as_deref(), Some("Tr0ub4dor&3"));
    assert_eq!(found.sites[2].password.as_deref(), Some("pa55"));
    assert_eq!(found.sites[3].password, None);
    assert_eq!(found.quick.len(), 1, "the file is found whatever its case");
    assert_eq!(found.quick[0].host, "ftp.example.net");

    // What is not understood is counted, by file, and not dropped in silence.
    let unknown = &found.not_understood["Sites.dat"];
    assert_eq!((unknown["SSL"], unknown["Notes"]), (2, 1));
    assert!(!found.not_understood.contains_key("Quick.dat"));

    // The password that could not be read, and the queue line that is an action.
    assert_eq!(found.notes.len(), 2, "{:?}", found.notes);
    assert!(found.notes[0].starts_with("Sites.dat: Broken: "));
    assert!(found.notes[1].starts_with("saved.fqf: 1 lines"));
    assert!(
        !found.notes.iter().any(|note| note.contains("Tr0ub4dor")),
        "no password ends up in a note"
    );
    assert_eq!(found.queues.len(), 1);
    assert_eq!(found.queues[0].0, "saved.fqf");
    assert_eq!(found.queues[0].1.len(), 2);

    for (name, bytes) in before {
        assert_eq!(
            std::fs::read(folder.path().join(&name)).unwrap(),
            bytes,
            "{name}"
        );
    }
}

#[test]
fn the_sites_go_into_the_site_manager_with_their_groups_and_passwords_apart() {
    let folder = tempfile::tempdir().unwrap();
    installation(folder.path());
    let found = read_folder(folder.path()).unwrap();
    let mut book = SiteBook::new();

    let added = add_to_book(&found.sites, &mut book);
    assert_eq!(added.sites.len(), 4);
    assert!(added.left_out.is_empty(), "{:?}", added.left_out);
    assert!(book.has_group(&["Scene".to_owned()]));
    assert!(book.has_group(&["Scene".to_owned(), "Archive".to_owned()]));

    let one = book
        .sites
        .iter()
        .find(|site| site.name == "glftpd one")
        .unwrap();
    assert_eq!(one.group, ["Scene"]);
    assert_eq!(one.endpoints(), [("one.example.org".to_owned(), 1337)]);
    assert_eq!(
        (one.user.as_str(), one.login),
        ("tester", LoginType::Normal)
    );
    let shell = book
        .sites
        .iter()
        .find(|site| site.name == "Shell box")
        .unwrap();
    assert_eq!(shell.connection, ConnectionType::Sftp);
    let old = book.sites.iter().find(|site| site.name == "old").unwrap();
    assert_eq!(old.login, LoginType::Anonymous);

    // Passwords are handed over apart, under the names the vault uses, and
    // are nowhere in what is written to the sites file.
    assert_eq!(
        added.passwords,
        [
            (one.password_key(), "Tr0ub4dor&3".to_owned()),
            (shell.password_key(), "pa55".to_owned()),
        ]
    );
    let written = toml::to_string(&book).unwrap();
    assert!(!written.contains("Tr0ub4dor") && !written.contains("pa55"));

    // The queue finds the sites just imported, by group and name.
    let (items, unresolved) = queue::to_items(&found.queues[0].1, &book);
    assert_eq!(items.len(), 2);
    assert!(unresolved.is_empty(), "{unresolved:?}");
    let text = toml::to_string(&items[1]).unwrap();
    assert!(text.contains(&one.id) && text.contains(&shell.id), "{text}");

    // Importing again replaces nothing: every site is already there.
    let again = add_to_book(&found.sites, &mut book);
    assert!(again.sites.is_empty() && again.passwords.is_empty());
    assert_eq!(again.left_out.len(), 4);
    assert_eq!(book.sites.len(), 4);
}

#[test]
fn files_under_the_application_password_are_recognised_and_explained() {
    let folder = tempfile::tempdir().unwrap();
    let scrambled: Vec<u8> = (0..5000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13).to_le_bytes()[0])
        .collect();
    std::fs::write(folder.path().join("Sites.dat"), &scrambled).unwrap();
    let found = read_folder(folder.path()).unwrap();
    assert!(found.sites.is_empty());
    assert_eq!(found.notes.len(), 1);
    assert!(
        found.notes[0].contains("application password")
            && found.notes[0].contains("Sites > Security"),
        "{:?}",
        found.notes
    );
}

#[test]
fn a_folder_that_is_not_flashfxps_and_a_folder_that_is_not_there() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("readme.txt"), b"nothing here").unwrap();
    assert!(matches!(
        read_folder(folder.path()),
        Err(ImportError::NothingThere(_))
    ));
    assert!(matches!(
        read_folder(&folder.path().join("missing")),
        Err(ImportError::Io { .. })
    ));
    // An empty sites file is a FlashFXP that has no sites yet.
    std::fs::write(folder.path().join("Sites.dat"), b"").unwrap();
    let found = read_folder(folder.path()).unwrap();
    assert!(found.sites.is_empty() && found.notes.is_empty());
}
